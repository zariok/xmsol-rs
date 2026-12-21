//! User actions: the engine calls each UI gesture makes, in the order the
//! original UI makes them (`lbuttondown`/`lbuttonup`/`lbuttondblclk`/
//! `rbuttondown` of xmsol.cpp). Hit testing is not done here: the caller
//! passes the pile and card index (see [`crate::layout`] for hit testing).
//!
//! Result codes are those of the golden traces, see `tools/golden-dump/ACTIONS.md`.

use crate::board::{Board, MOVE_UNHIDE, StateVector};
use crate::card::Card;
use crate::events::AnimKind;
use crate::rules::legacy::c::*;

/// The game is finished: the action was ignored.
pub const R_FINISHED: i32 = -1;
/// A drag could not start (nothing movable under the mouse).
pub const R_NO_DRAG: i32 = -2;
/// A face-down top card was turned up.
pub const R_UNHID: i32 = -3;

/// Comparable snapshot of everything an action can change.
pub(crate) type Fingerprint = (Vec<(Vec<Card>, Vec<bool>)>, StateVector);

impl Board {
    /// Snapshot used to answer "did this action change anything?".
    pub(crate) fn fingerprint(&self) -> Fingerprint {
        (
            self.cells
                .iter()
                .map(|c| (c.cards.clone(), c.hidden.clone()))
                .collect(),
            self.state_vector(),
        )
    }

    /// `Tboard::unhide`: a click on a face-down top card turns it up (games
    /// like Blind Patience). Counts as a move and triggers autoplay.
    pub(crate) fn unhide(&mut self, cell: i32, ind: i32) -> bool {
        let c = &self.cells[cell as usize];
        if c.is_hidden(ind)
            && ind == c.len() - 1
            && c.def.onhid != ONHID_BLOCKED
            && self.move_cards(cell, cell, MOVE_UNHIDE) != 0
        {
            self.auto_play(false);
            return true;
        }
        false
    }

    /// `Tboard::testDrag`: 0 if the pile `cell` from card `ind` can be dragged
    /// somewhere, 1 if there is nothing to drag, 2 if no destination accepts it.
    pub fn test_drag(&self, cell: i32, ind: i32, count: i32) -> i32 {
        if count == 0 {
            return 1;
        }
        for i in 0..self.cells.len() as i32 {
            if self.test_move(i, cell, ind, 1) != 0 {
                return 0;
            }
        }
        2
    }

    fn valid_cell(&self, cell: i32) -> bool {
        cell >= 0 && (cell as usize) < self.cells.len()
    }

    /// Press on card `ind` of pile `src` and release over pile `dest`
    /// (`-1` = over nothing). For a stock this is a stock click.
    ///
    /// Returns [`R_FINISHED`], [`R_NO_DRAG`], [`R_UNHID`], the stock click
    /// result, or the number of cards moved (0 = illegal drop).
    pub fn drag(&mut self, src: i32, ind: i32, dest: i32) -> i32 {
        if self.finished {
            return R_FINISHED;
        }
        if !self.valid_cell(src) {
            return R_NO_DRAG;
        }
        if self.cells[src as usize].def.kind == CELL_STOCK {
            let r = self.stock_click(src);
            self.auto_play(false);
            return r;
        }
        if self.unhide(src, ind) {
            return R_UNHID;
        }
        // A negative index is never a card (and `len - ind` could overflow).
        if ind < 0 {
            return R_NO_DRAG;
        }
        let drag_count = self.cells[src as usize].len() - ind;
        if self.test_drag(src, ind, drag_count) != 0 {
            return R_NO_DRAG;
        }
        if self.test_move(dest, src, ind, 0) != 0 {
            self.animate(dest, src, ind, AnimKind::Drop);
        }
        let n = self.move_cards(dest, src, ind);
        if n != 0 {
            self.auto_play(false);
        }
        n
    }

    /// Press and release on the same pile (stock click, unhide, or nothing).
    pub fn click(&mut self, cell: i32, ind: i32) -> i32 {
        self.drag(cell, ind, cell)
    }

    /// Double click: [`R_FINISHED`], or 1 if anything changed, else 0. A
    /// double click on a stock deals twice (the first click already deals).
    pub fn double_click(&mut self, cell: i32, ind: i32) -> i32 {
        if self.finished {
            return R_FINISHED;
        }
        if !self.valid_cell(cell) {
            return 0;
        }
        let before = self.fingerprint();
        self.drag(cell, ind, cell);
        if !self.finished {
            self.dblclk_move(cell);
            self.auto_play(false);
        }
        (before != self.fingerprint()) as i32
    }

    /// Right click: [`R_FINISHED`], [`R_UNHID`], 1 if the card (or stock
    /// click) did something, else 0 (counted as a wrong move).
    pub fn right_click(&mut self, cell: i32, ind: i32) -> i32 {
        if self.finished {
            return R_FINISHED;
        }
        if !self.valid_cell(cell) {
            return 0;
        }
        if self.unhide(cell, ind) {
            return R_UNHID;
        }
        if self.rightclk_move(cell, ind) != 0 {
            self.auto_play(false);
            1
        } else {
            self.calc_done();
            0
        }
    }

    /// The "Fast forward" command: autoplay even if it is switched off.
    /// Returns 1 if anything changed.
    pub fn fast_forward(&mut self) -> i32 {
        let before = self.fingerprint();
        self.auto_play(true);
        (before != self.fingerprint()) as i32
    }
}
