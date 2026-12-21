//! Scoring, "done" percentage and game-finish detection (`calcScore`,
//! `calcDone`, `cellFinished`, `finishFoundation`, ...), plus the statistics
//! record helper (`TgameStatRec::init`).

use crate::board::{Board, FinishKind};
use crate::rules::legacy::c::*;
use crate::rules_test::{seq_test, suit_test};

/// The score constants of the original (`SCORE_*` globals, the defaults are
/// those of a fresh install).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScoreParams {
    /// `SCORE_UNDO`: penalty per undo that discards a redo history.
    pub undo: i32,
    /// `SCORE_WRONG_MOVE`: penalty per failed right click.
    pub wrong_move: i32,
    /// `SCORE_REDEAL`: penalty per redeal.
    pub redeal: i32,
    /// `SCORE_UNHIDE`: bonus per card turned up.
    pub unhide: i32,
    /// `SCORE_FOUNDATION`: bonus per card on a foundation.
    pub foundation: i32,
    /// `SCORE_BONUS`: win bonus for a 52 card game.
    pub bonus: i32,
    /// `SCORE_TIME`: win bonus penalty per second.
    pub time: i32,
}

impl Default for ScoreParams {
    fn default() -> Self {
        ScoreParams {
            undo: 100,
            wrong_move: 20,
            redeal: 20,
            unhide: 10,
            foundation: 100,
            bonus: 5000,
            time: 4,
        }
    }
}

/// `calcScore`: the game score from the counters.
#[allow(clippy::too_many_arguments)]
pub fn calc_score(
    p: &ScoreParams,
    unhide: i32,
    done: i32,
    redeal: i32,
    undo: i32,
    wrong: i32,
    time: i32,
    won: bool,
    cards: i32,
) -> i32 {
    let mut result = unhide
        .wrapping_mul(p.unhide)
        .wrapping_add(done.wrapping_mul(p.foundation))
        .wrapping_sub(redeal.wrapping_mul(p.redeal))
        .wrapping_sub(undo.wrapping_mul(p.undo))
        .wrapping_sub(wrong.wrapping_mul(p.wrong_move));
    if won {
        result = result.wrapping_add(
            0.max((cards.wrapping_mul(p.bonus) / 52).wrapping_sub(time.wrapping_mul(p.time))),
        );
    }
    if cards != 0 {
        result = result.wrapping_mul(52) / cards;
    }
    result
}

/// The fields of `TgameStatRec` that come from the board (the date and the
/// game-name id are filled in by whoever stores the record).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct GameStatRec {
    /// Game number (`seed` field of the record).
    pub seed: u32,
    /// Play time in seconds, saturated to 16 bits.
    pub time: u16,
    /// Moves, saturated to 16 bits.
    pub moves: u16,
    /// 1 if the game was won.
    pub won: u8,
    /// `scoreWrongMove` (wraps like the original's `(BYTE)min(i, 255)`).
    pub wrong_move: u8,
    /// `scoreRedeal`
    pub redeal: u8,
    /// `scoreUndo`
    pub undo: u8,
    /// `scoreUnhide`
    pub unhide: u8,
    /// `doneCards`
    pub done: u8,
}

fn to_byte(i: i32) -> u8 {
    i.min(255) as u8
}

fn to_word(i: i32) -> u16 {
    i.min(65535) as u16
}

impl Board {
    /// `TgameStatRec::init`: the statistics record of this board.
    pub fn stat_record(&self) -> GameStatRec {
        GameStatRec {
            seed: self.number,
            time: to_word(self.playtime),
            moves: to_word(self.moves),
            won: self.finished as u8,
            wrong_move: to_byte(self.score_wrong_move),
            redeal: to_byte(self.score_redeal),
            undo: to_byte(self.score_undo),
            unhide: to_byte(self.score_unhide),
            done: to_byte(self.done_cards),
        }
    }

    /// `cellFinished`: does the pile hold a complete sequence?
    pub(crate) fn cell_finished(&self, ci: usize) -> bool {
        let c = &self.cells[ci];
        let rule = c.def.in_rule;
        let seq = (rule & SEQ_MASK) >> SEQ_ROT;
        let mut n = self.rules().n_rank();
        if seq == SEQ_NO {
            n = 1;
        }
        if seq == SEQ_RANK || seq == SEQ_UPDOWNRANK {
            n = 4;
        }
        n = n.min(c.def.max_count);
        if n != c.len() {
            return false;
        }
        let mut seq_rule = rule;
        if seq == SEQ_UPDOWN {
            seq_rule = SEQ_UP << SEQ_ROT;
        }
        if seq == SEQ_UPDOWNRANK {
            seq_rule = SEQ_RANK << SEQ_ROT;
        }
        let mut suit_rule = rule;
        if (rule & SUIT_MASK) == 0 && (c.def.out_rule & SUIT_MASK) == (SUIT_SAME << SUIT_ROT) {
            suit_rule = SUIT_SAME << SUIT_ROT;
        }
        for j in 1..n {
            let c1 = c.card(j - 1);
            let c2 = c.card(j);
            if !seq_test(seq_rule, c1, c2, None) {
                return false;
            }
            if !suit_test(suit_rule, c1, c2) {
                return false;
            }
        }
        let rule = c.def.prev_rule;
        // C++ quirk: `c->prevInd` is tested for non-zero, so -1 (no previous
        // cell) reads cells[-1]. We skip the check in that case.
        if rule != 0 && c.prev_ind != 0 && c.prev_ind > 0 {
            let p = &self.cells[c.prev_ind as usize];
            if p.len() != 1 {
                return false;
            }
            let c1 = p.card(0);
            let c2 = c.card(0);
            if !seq_test(rule, c1, c2, None) || !suit_test(rule, c1, c2) {
                return false;
            }
        }
        true
    }

    /// `calcDone`: recompute the done counters and the score.
    pub fn calc_done(&mut self) {
        if self.game.is_none() {
            return;
        }
        let mut t = 0;
        let mut f = 0;
        let mut n = 0;
        self.score_redeal = 0;
        for c in &self.cells {
            if c.def.kind == CELL_FOUNDATION && (c.def.in_rule & SEQ_MASK) != (SEQ_RANK << SEQ_ROT)
            {
                f += c.len();
                n += 1;
            }
            t += c.len();
            self.score_redeal += c.def.redeal_count;
        }
        if n == 0 {
            // there is no foundation
            for i in 0..self.cells.len() {
                if self.cell_finished(i) {
                    f += self.cells[i].len();
                }
            }
        }
        self.done_percent = if t == 0 { -1 } else { f * 100 / t };
        self.done_cards = f;
        let i = calc_score(
            &self.options.score,
            self.score_unhide,
            self.done_cards,
            self.score_redeal,
            self.score_undo,
            self.score_wrong_move,
            self.playtime,
            self.finished,
            self.total_cards(),
        );
        if self.score != i && (!self.finished || self.score < i) {
            self.score = i;
        }
    }

    /// Run the game's finish test (`checkFinish`).
    pub(crate) fn check_finish(&self) -> bool {
        let Some(g) = &self.game else { return false };
        match g.finish {
            FinishKind::Foundation => self
                .cells
                .iter()
                .all(|c| c.is_empty() || c.def.kind == CELL_FOUNDATION),
            FinishKind::FullFoundation => self
                .cells
                .iter()
                .all(|c| c.def.kind != CELL_FOUNDATION || c.len() == c.def.max_count),
            FinishKind::Fan => {
                (0..self.cells.len()).all(|i| self.cells[i].is_empty() || self.cell_finished(i))
            }
        }
    }
}
