//! What is on screen. It equals the engine state except while an animation runs (the engine has
//! already made all of an action's moves; the display replays them one by one).

use xmsol_core::layout::LayoutParams;
use xmsol_core::{Board, Card};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DCell {
    pub cards: Vec<Card>,
    pub hidden: Vec<bool>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Display {
    pub cells: Vec<DCell>,
}

impl Display {
    pub fn from_board(b: &Board) -> Display {
        Display {
            cells: b
                .cells()
                .iter()
                .map(|c| DCell {
                    cards: c.cards.clone(),
                    hidden: c.hidden.clone(),
                })
                .collect(),
        }
    }

    pub fn matches(&self, b: &Board) -> bool {
        *self == Display::from_board(b)
    }

    /// `getColumnCoord` for the displayed cards: top-left pixel of card `ind` of `cell`.
    pub fn column_coord(
        &self,
        p: &LayoutParams,
        board: &Board,
        cell: usize,
        ind: usize,
    ) -> (i32, i32) {
        let c = board.cell(cell);
        let sp = p.spacing(c);
        let d = &self.cells[cell];
        let mut x = p.scale_x(c.def.x);
        let mut y = p.scale_y(c.def.y);
        let start = (d.cards.len() as i32 - c.def.max_show).max(0) as usize;
        for i in start..ind {
            if d.hidden.get(i).copied().unwrap_or(false) {
                x += sp.hdx;
                y += sp.hdy;
            } else {
                x += sp.dx;
                y += sp.dy;
            }
        }
        (x, y)
    }
}
