//! Mouse gestures -> engine calls, exactly as `lbuttondown` / `lbuttonup` / `lbuttondblclk` /
//! `rbuttondown` / `mbuttondown` of the original (see `tools/golden-dump/ACTIONS.md`). Positions
//! are board pixels in the coordinate system of [`LayoutParams`].

use xmsol_core::Board;
use xmsol_core::actions::{R_FINISHED, R_UNHID};
use xmsol_core::layout::{LayoutParams, hit_test};
use xmsol_core::rules::legacy::c::{CELL_STOCK, ONHID_BLOCKED};

/// A drag in progress (the engine state is not touched until the button is released).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Drag {
    pub src: usize,
    /// Index of the first dragged card.
    pub ind: usize,
    pub count: usize,
    /// Offset from the pointer to the top-left corner of the first dragged card
    /// (`dragDx/dragDy`).
    pub offset: (i32, i32),
}

/// What pressing the left button did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press {
    /// Nothing under the pointer, the game is over or nothing can be dragged.
    Ignored,
    /// A stock was clicked or a face-down card turned up (engine result code).
    Acted(i32),
    /// Cards are picked up.
    Drag(Drag),
}

/// `lbuttondown`.
pub fn left_press(board: &mut Board, p: &LayoutParams, mx: i32, my: i32) -> Press {
    if board.is_finished() {
        return Press::Ignored;
    }
    let Some(hit) = hit_test(p, board, mx, my, None) else {
        return Press::Ignored;
    };
    let (cell, ind) = (hit.cell as i32, hit.ind as i32);
    let c = board.cell(hit.cell);
    if c.kind() == CELL_STOCK {
        return Press::Acted(board.click(cell, ind));
    }
    if c.is_hidden(ind) && ind == c.len() - 1 && c.def.onhid != ONHID_BLOCKED {
        // `Tboard::unhide`: the engine turns the card up (and autoplays) itself.
        let r = board.click(cell, ind);
        if r == R_UNHID {
            return Press::Acted(r);
        }
    }
    let count = board.cell(hit.cell).len() - ind;
    if board.test_drag(cell, ind, count) == 0 {
        Press::Drag(Drag {
            src: hit.cell,
            ind: hit.ind,
            count: count as usize,
            offset: hit.offset,
        })
    } else {
        Press::Ignored
    }
}

/// The pile the dragged cards are over (the card centre decides, as in the original).
pub fn drop_target(
    board: &Board,
    p: &LayoutParams,
    drag: &Drag,
    mx: i32,
    my: i32,
) -> Option<usize> {
    hit_test(p, board, mx, my, Some(drag.offset)).map(|h| h.cell)
}

/// Would dropping on `dest` move the cards (`testMove`)? The mouse cursor and the drop
/// highlights use this.
pub fn can_drop(board: &Board, drag: &Drag, dest: usize) -> bool {
    dest != drag.src && board.test_move(dest as i32, drag.src as i32, drag.ind as i32, 0) != 0
}

/// `lbuttonup` while dragging: returns the number of cards moved (0 = illegal drop).
pub fn left_release(board: &mut Board, p: &LayoutParams, drag: &Drag, mx: i32, my: i32) -> i32 {
    let dest = drop_target(board, p, drag, mx, my).map_or(-1, |d| d as i32);
    board.drag(drag.src as i32, drag.ind as i32, dest)
}

/// `lbuttondblclk`. The first click of the pair went through [`left_press`] already.
pub fn double_click(board: &mut Board, p: &LayoutParams, mx: i32, my: i32) -> i32 {
    if board.is_finished() {
        return R_FINISHED;
    }
    match hit_test(p, board, mx, my, None) {
        Some(hit) => {
            let c = board.cell(hit.cell);
            if c.kind() == CELL_STOCK {
                // `dblclkMove` of a stock is one more stock click (if it still has cards)
                if c.is_empty() {
                    0
                } else {
                    board.click(hit.cell as i32, hit.ind as i32)
                }
            } else {
                board.double_click(hit.cell as i32, hit.ind as i32)
            }
        }
        None => {
            board.auto_play(false);
            0
        }
    }
}

/// `rbuttondown`.
pub fn right_click(board: &mut Board, p: &LayoutParams, mx: i32, my: i32) -> i32 {
    if board.is_finished() {
        return R_FINISHED;
    }
    match hit_test(p, board, mx, my, None) {
        Some(hit) => board.right_click(hit.cell as i32, hit.ind as i32),
        None => 0,
    }
}

/// `mbuttondown`: the face-up card to show on top of everything while the button is held.
pub fn middle_press(board: &Board, p: &LayoutParams, mx: i32, my: i32) -> Option<(usize, usize)> {
    let hit = hit_test(p, board, mx, my, None)?;
    let c = board.cell(hit.cell);
    ((hit.ind as i32) < c.len() && !c.is_hidden(hit.ind as i32)).then_some((hit.cell, hit.ind))
}
