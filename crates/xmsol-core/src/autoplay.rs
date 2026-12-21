//! Automatic play to the foundations and the `fill` attribute (`autoPlay`).

use crate::board::Board;
use crate::events::{AnimKind, Event};
use crate::moves::is_same_base;
use crate::rules::legacy::c::*;

/// Upper bound on autoplay/fill passes for one action.
const MAX_AUTOPLAY_PASSES: usize = 1000;

impl Board {
    /// `autoBase`: a cell with `autoplay="base"` may only be emptied by
    /// autoplay when no other card can be placed on its single card.
    pub(crate) fn auto_base(&self, ti: usize) -> bool {
        let t = &self.cells[ti];
        if t.len() == 1 {
            let rule = (t.def.in_rule & SEQ_MASK) >> SEQ_ROT;
            let r = t.card(0).rank();
            for (i, c) in self.cells.iter().enumerate() {
                if c.def.kind == CELL_FOUNDATION || i == ti {
                    continue;
                }
                for k in 0..c.len() {
                    if k == 0 && (c.def.in_rule & RANK_MASK) == (RANK_NO << RANK_ROT) {
                        continue;
                    }
                    let r1 = c.card(k).rank();
                    match rule {
                        SEQ_RANK if r == r1 => return false,
                        SEQ_UP if r == r1 - 1 => return false,
                        SEQ_DOWN if r == r1 + 1 => return false,
                        _ => {}
                    }
                }
            }
        }
        true
    }

    /// `autoPlay(once)`: move cards to the foundations while possible, run
    /// the `fill` attribute, then test for the end of the game. `once` is the
    /// "fast forward" command (forces autoplay on).
    pub fn auto_play(&mut self, once: bool) {
        if self.game.is_none() || self.finished {
            return;
        }
        // disable autoplay if undo was used to move a card back from a foundation
        let mut disabled = false;
        if self.undo_pos > 0 {
            let u = self.undo_rec[self.undo_pos - 1];
            if self.cells[u.src as usize].def.kind == CELL_FOUNDATION
                && self.cells[u.dest as usize].def.kind != CELL_FOUNDATION
            {
                disabled = true;
            }
        }
        let saved_global = self.options.global_autoplay;
        if once {
            self.options.global_autoplay = true;
        }
        let game_autoplay = self.rules().autoplay != 0;
        let n = self.cells.len();
        // Termination guard: rules written by users can make autoplay and the
        // `fill` attribute undo each other forever (e.g. `fill` on a
        // foundation). A real game needs far fewer passes than this.
        let mut passes = 0usize;
        loop {
            passes += 1;
            if passes > MAX_AUTOPLAY_PASSES {
                break;
            }
            let mut moved = false;
            'lf: for i in 0..n {
                if self.cells[i].def.kind == CELL_FOUNDATION
                    && game_autoplay
                    && self.options.global_autoplay
                    && !disabled
                {
                    for j in 0..n {
                        let ok = {
                            let t = &self.cells[j];
                            let c = &self.cells[i];
                            (t.def.kind != CELL_FOUNDATION
                                || (c.def.in_rule & SEQ_MASK) == SEQ_RANK << SEQ_ROT)
                                && t.def.autoplay != AUTO_NO
                                && (t.def.autoplay != AUTO_BASE || self.auto_base(j))
                                && (!c.is_empty()
                                    || ((!is_same_base(c) || self.base_rank() != 0)
                                        && (c.def.in_rule & RANK_MASK) != 0))
                        };
                        if ok {
                            // try to move group if possible
                            let mut k = 0;
                            while k < self.cells[j].len() {
                                if self.anim_move(i as i32, j as i32, k, AnimKind::Autoplay) != 0 {
                                    self.calc_done();
                                    moved = true;
                                    break 'lf;
                                }
                                k += 1;
                            }
                        }
                    }
                }
            }
            // "fill" attribute (it can't be disabled in options)
            for i in 0..n {
                let fill = self.cells[i].def.fill;
                if fill != 0 {
                    let dest_type = self.choose_dest(i);
                    let mut moved1 = false;
                    let mut j = 0;
                    while j < n && !self.cells[i].is_empty() {
                        let f = 0.max(self.cells[i].len() - fill);
                        let t = &self.cells[j];
                        if t.is_empty()
                            && (dest_type & (1 << t.def.kind)) != 0
                            && (t.def.kind != CELL_FOUNDATION
                                || (crate::rules_test::color_test(
                                    t.def.in_rule,
                                    self.cells[i].card(f),
                                ) && self.rank_test(t.def.in_rule, self.cells[i].card(f))))
                        {
                            if !moved1 {
                                // moves counter will not be incremented
                                if self.moves > 0 {
                                    self.moves -= 1;
                                }
                                moved1 = true;
                            }
                            self.anim_move1(j as i32, i as i32, f, AnimKind::Stock);
                        }
                        j += 1;
                    }
                    if moved1 {
                        moved = true;
                        self.moves += 1;
                    }
                }
            }
            if !moved {
                break;
            }
        }
        self.options.global_autoplay = saved_global;
        let was = self.finished;
        self.finished = self.check_finish();
        self.calc_done();
        if self.finished && !was {
            self.emit(Event::Won);
        }
    }
}
