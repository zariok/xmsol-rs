//! Undo and redo (`undo1`, `redo1`, `undoAll`, `redoAll`).

use crate::board::Board;
use crate::events::{AnimKind, Event};
use crate::rules::legacy::c::CELL_STOCK;

impl Board {
    /// `undo1`: undo one group of moves. Random numbers consumed by shuffles
    /// are given back (`randUndo`).
    pub(crate) fn undo1(&mut self) -> bool {
        if self.undo_pos == 0 {
            return false;
        }
        if self.redo_pos == 0 {
            self.redo_pos = self.undo_pos;
        }
        self.undoing += 1;
        let g;
        loop {
            self.undo_pos -= 1;
            let r = self.undo_rec[self.undo_pos];
            let group = r.group;
            self.anim_move1(r.src, r.dest, r.dest_ind, AnimKind::Undo);
            if r.unhide {
                let s = r.src as usize;
                let i = (r.ind - 1) as usize;
                self.cells[s].hidden[i] = true;
                self.emit(Event::Hidden { cell: s, ind: i });
                if self.cells[s].def.kind != CELL_STOCK {
                    self.score_unhide -= 1;
                }
            }
            if !(self.undo_pos > 0 && self.undo_rec[self.undo_pos - 1].group == group) {
                g = group;
                break;
            }
        }
        self.moves = g;
        self.undoing -= 1;
        true
    }

    /// `redo1`: redo one group of moves.
    pub(crate) fn redo1(&mut self) -> bool {
        if self.redo_pos == 0 || self.redo_pos == self.undo_pos {
            return false;
        }
        let g;
        let start = self.undo_pos;
        loop {
            let before = self.undo_pos;
            let r = self.undo_rec[self.undo_pos];
            let group = r.group;
            self.anim_move1(r.dest, r.src, r.ind, AnimKind::Undo);
            if self.undo_pos == before {
                // The record is a no-op on this board (stale history, e.g. from
                // an old save file): the replay cannot advance. Drop the unusable
                // tail so redo terminates and `can_redo` is false.
                self.redo_pos = self.undo_pos;
                if self.undo_pos == start {
                    return false;
                }
                g = group;
                break;
            }
            if !(self.undo_pos < self.redo_pos && self.undo_rec[self.undo_pos].group == group) {
                g = group;
                break;
            }
        }
        self.moves = g + 1;
        true
    }

    /// `Tboard::undo` (menu command). Returns 1 if the state changed.
    pub fn undo(&mut self) -> i32 {
        let before = self.fingerprint();
        if self.undo1() {
            self.calc_done();
        }
        (before != self.fingerprint()) as i32
    }

    /// `Tboard::redo`. Returns 1 if the state changed.
    pub fn redo(&mut self) -> i32 {
        let before = self.fingerprint();
        if self.redo1() {
            self.calc_done();
        }
        (before != self.fingerprint()) as i32
    }

    /// `Tboard::undoAll`. Returns 1 if the state changed.
    pub fn undo_all(&mut self) -> i32 {
        let before = self.fingerprint();
        self.notdraw += 1;
        while self.undo1() {}
        self.notdraw -= 1;
        self.calc_done();
        (before != self.fingerprint()) as i32
    }

    /// `Tboard::redoAll`. Returns 1 if the state changed.
    pub fn redo_all(&mut self) -> i32 {
        let before = self.fingerprint();
        self.notdraw += 1;
        while self.redo1() {}
        self.notdraw -= 1;
        self.calc_done();
        (before != self.fingerprint()) as i32
    }
}
