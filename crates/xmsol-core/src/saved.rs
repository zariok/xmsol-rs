//! Saved games: the undo history as `TsavedMoveRec` records and the replay
//! of such records (`TplayerFile::savePosition` / `readPosition` of save.cpp,
//! without the file handling).

use crate::board::Board;
use crate::board::UndoRec;
use crate::rules::GameDef;
use crate::score::GameStatRec;

/// `TsavedMoveRec`: one saved move. `move_rel` is 0 for the first record and
/// otherwise the difference of the group numbers to the previous record
/// (non-zero starts a new undo group).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SavedMove {
    /// Source cell.
    pub src: u8,
    /// Destination cell.
    pub dest: u8,
    /// Card index (or `MOVE_*` code).
    pub ind: u8,
    /// Group difference to the previous record.
    pub move_rel: u8,
}

/// A saved game position.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SavedPosition {
    /// Statistics record (seed = game number, counters, moves reached).
    pub stat: GameStatRec,
    /// Live undo records (also the redo tail, but no stale leftovers).
    pub moves: Vec<SavedMove>,
}

impl Board {
    /// `savePosition`: export the undo history.
    pub fn save_position(&self) -> SavedPosition {
        // Only the live history: records up to `undo_pos`, plus the redo tail
        // (up to `redo_pos`) when there is one. Records beyond that are stale
        // leftovers of overwritten moves and would not replay faithfully.
        let live = if self.redo_pos > self.undo_pos {
            self.redo_pos
        } else {
            self.undo_pos
        }
        .min(self.undo_rec.len());
        let moves = self.undo_rec[..live]
            .iter()
            .enumerate()
            .map(|(i, r)| SavedMove {
                src: r.src as u8,
                dest: r.dest as u8,
                ind: r.ind as u8,
                move_rel: if i > 0 {
                    r.group.wrapping_sub(self.undo_rec[i - 1].group) as u8
                } else {
                    0
                },
            })
            .collect();
        SavedPosition {
            stat: self.stat_record(),
            moves,
        }
    }

    /// Only the move records (`savePosition`'s `TsavedMoveRec` array).
    pub fn export_saved_moves(&self) -> Vec<SavedMove> {
        self.save_position().moves
    }

    /// `readPosition`: deal the game of `pos.stat.seed` and replay the
    /// records with redo until the saved move count is reached.
    ///
    /// The counters of the record are stored first and the replay then adds
    /// its own `scoreUnhide`/`scoreUndo` increments on top, as the original
    /// does.
    pub fn load_position(&mut self, def: &GameDef, pos: &SavedPosition) {
        let g = &pos.stat;
        self.set_seed(g.seed);
        self.new_game(def);
        self.finished = g.won != 0;
        self.score_wrong_move = g.wrong_move as i32;
        self.score_redeal = g.redeal as i32;
        self.score_undo = g.undo as i32;
        self.score_unhide = g.unhide as i32;
        self.done_cards = g.done as i32;
        self.playtime = g.time as i32;
        let mut m = 0;
        for s in &pos.moves {
            if s.move_rel != 0 {
                m += 1;
            }
            self.undo_rec.push(UndoRec {
                src: s.src as i32,
                dest: s.dest as i32,
                ind: s.ind as i32,
                dest_ind: 0,
                group: m,
                unhide: false,
            });
        }
        self.undo_pos = 0;
        self.redo_pos = self.undo_rec.len();
        self.notdraw += 1;
        while self.moves < g.moves as i32 && self.redo1() {}
        self.notdraw -= 1;
        self.calc_done();
    }
}
