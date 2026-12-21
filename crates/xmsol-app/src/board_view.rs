//! Board geometry and painting.

use egui::{Painter, Pos2, Rect, vec2};
use xmsol_core::Board;
use xmsol_core::layout::{LayoutParams, empty_cell_rank, fit_layout};
use xmsol_core::rules::legacy::c::*;
use xmsol_store::Settings;

use crate::action_map::Drag;
use crate::anim::{Flight, Flip, Pulse};
use crate::display::Display;
use crate::theme::{CardFace, CardPainter, CellKind, HighlightKind, Suit};

/// Maps between egui points and the engine's integer pixel layout. The layout is computed in
/// physical pixels so that it matches the original at 100% scaling.
#[derive(Clone, Copy, Debug)]
pub struct Geometry {
    pub params: LayoutParams,
    pub ppp: f32,
    pub rect: Rect,
}

impl Geometry {
    /// Layout for `board` in `rect`: cards as large as the piles allow
    /// ([`xmsol_core::layout::fit_card_size`]), with long fans squeezed to stay on the board.
    pub fn new(rect: Rect, ppp: f32, aspect: f32, s: &Settings, board: &Board) -> Geometry {
        let w = ((rect.width() * ppp).round() as i32).max(1);
        let h = ((rect.height() * ppp).round() as i32).max(1);
        let area = LayoutParams {
            width: w,
            height: h,
            flip_x: s.mirror_x,
            flip_y: s.mirror_y,
            sequence_dx: s.spacing.dx,
            sequence_dy: s.spacing.dy,
            seq_hidden_dx: s.spacing.hidden_dx,
            seq_hidden_dy: s.spacing.hidden_dy,
            toolbar_h: 0,
            statusbar_h: 0,
            fit_fans: true,
            ..LayoutParams::default()
        };
        let mut params = fit_layout(board, &area, (aspect * 1000.0).round() as i32, 1000);
        if params.card_w < 8 || params.card_h < 8 {
            params = params.with_card(params.card_w.max(8), params.card_h.max(8));
        }
        Geometry { params, ppp, rect }
    }

    /// Board pixel -> screen point.
    pub fn pos(&self, (x, y): (i32, i32)) -> Pos2 {
        self.rect.min + vec2(x as f32 / self.ppp, y as f32 / self.ppp)
    }

    /// Screen point -> board pixel.
    pub fn px(&self, p: Pos2) -> (i32, i32) {
        let v = (p - self.rect.min) * self.ppp;
        (v.x.round() as i32, v.y.round() as i32)
    }

    pub fn card_size(&self) -> egui::Vec2 {
        vec2(
            self.params.card_w as f32 / self.ppp,
            self.params.card_h as f32 / self.ppp,
        )
    }

    pub fn card_rect(&self, px: (i32, i32)) -> Rect {
        Rect::from_min_size(self.pos(px), self.card_size())
    }
}

/// Things drawn on top of the piles.
#[derive(Default)]
pub struct Overlay<'a> {
    /// Cards held by the mouse and the board pixel of the first one.
    pub drag: Option<(Drag, (i32, i32))>,
    pub flight: Option<Flight<'a>>,
    pub flip: Option<Flip>,
    /// Cards autoplay is about to move.
    pub pulse: Option<Pulse>,
    /// Shown fully on top (middle button).
    pub reveal: Option<(usize, usize)>,
    /// Piles that would accept the dragged cards.
    pub drop_targets: Vec<usize>,
    pub hover_drop: Option<usize>,
    /// Piles to point out (the section of the Rules window under the mouse).
    pub outline: Vec<usize>,
}

/// What the empty pile `i` looks like (`paintBoard`: redeal button, rank cell, blocked cell, free cell).
pub fn cell_kind(board: &Board, i: usize) -> CellKind {
    let c = board.cell(i);
    if c.kind() == CELL_STOCK && c.def.redeal_count < c.def.redeal {
        return CellKind::Redeal;
    }
    let j = empty_cell_rank(board, i);
    if (1..=13).contains(&j) {
        return CellKind::Rank(j as u8);
    }
    if j == RANK_NO
        && (c.def.same_rule == 0 || (c.def.same_rule & RANK_MASK) >> RANK_ROT == RANK_NO)
    {
        return CellKind::Blocked;
    }
    if c.kind() == CELL_FOUNDATION {
        let clr = (c.def.in_rule & CLR_MASK) >> CLR_ROT;
        if (CLR_HEART..=CLR_SPADE).contains(&clr) {
            return CellKind::Suit(Suit::from_index((clr - CLR_HEART) as u8));
        }
    }
    CellKind::Empty
}

fn paint_card(
    cp: &CardPainter,
    painter: &Painter,
    rect: Rect,
    card: xmsol_core::Card,
    hidden: bool,
) {
    cp.paint_shadow(painter, rect);
    match (hidden, CardFace::from_byte(card.0)) {
        (false, Some(f)) => cp.paint_face(painter, rect, f),
        _ => cp.paint_back(painter, rect),
    }
}

fn squash(rect: Rect, f: f32) -> Rect {
    Rect::from_center_size(
        rect.center(),
        vec2((rect.width() * f).max(1.0), rect.height()),
    )
}

pub fn paint_board(
    painter: &Painter,
    cp: &CardPainter,
    geo: &Geometry,
    board: &Board,
    disp: &Display,
    ov: &Overlay<'_>,
) {
    let p = &geo.params;
    cp.paint_background(painter, geo.rect);
    let n_cells = board.cells().len().min(disp.cells.len());
    let hidden_by_drag = |i: usize| match &ov.drag {
        Some((d, _)) if d.src == i => d.count,
        _ => 0,
    };

    // empty piles
    for i in (0..n_cells).rev() {
        let shown = disp.cells[i].cards.len().saturating_sub(hidden_by_drag(i));
        if shown == 0 {
            let c = board.cell(i);
            let r = geo.card_rect((p.scale_x(c.def.x), p.scale_y(c.def.y)));
            cp.paint_cell(painter, r, cell_kind(board, i));
        }
    }

    // piles: the original paints the last pile first and excludes what it covered, so a later
    // pile is on top of an earlier one (as is a pile's top card)
    #[allow(clippy::needless_range_loop)]
    for i in 0..n_cells {
        let c = board.cell(i);
        let d = &disp.cells[i];
        let total = d.cards.len();
        let n = total.saturating_sub(hidden_by_drag(i));
        if n == 0 {
            continue;
        }
        let sp = p.spacing(c);
        let start = (total as i32 - c.def.max_show).max(0) as usize;
        let first = if c.def.dir == DIR_NO {
            n - 1
        } else {
            start.min(n - 1)
        };
        let (mut x, mut y) = (p.scale_x(c.def.x), p.scale_y(c.def.y));
        for j in start..n {
            if j >= first {
                let rect = geo.card_rect((x, y));
                let hidden = d.hidden[j];
                match ov.flip {
                    Some(f) if f.cell == i && f.ind == j => {
                        // hidden still holds the old side
                        let show_face = if f.to_face { f.t >= 0.5 } else { f.t < 0.5 };
                        let w = (2.0 * f.t - 1.0).abs();
                        paint_card(cp, painter, squash(rect, w), d.cards[j], !show_face);
                    }
                    _ => paint_card(cp, painter, rect, d.cards[j], hidden),
                }
            }
            if d.hidden[j] {
                x += sp.hdx;
                y += sp.hdy;
            } else {
                x += sp.dx;
                y += sp.dy;
            }
        }
    }

    // valid drop targets
    for &i in &ov.drop_targets {
        if i >= n_cells {
            continue;
        }
        let c = board.cell(i);
        let d = &disp.cells[i];
        let shown = d.cards.len().saturating_sub(hidden_by_drag(i));
        let ind = shown.saturating_sub(1);
        let at = if shown == 0 {
            (p.scale_x(c.def.x), p.scale_y(c.def.y))
        } else {
            disp.column_coord(p, board, i, ind)
        };
        let kind = if ov.hover_drop == Some(i) {
            HighlightKind::Selected
        } else {
            HighlightKind::DropTarget
        };
        cp.paint_highlight(painter, geo.card_rect(at), kind);
    }

    // piles the Rules window points at: the whole pile, or its place when empty
    for &i in &ov.outline {
        if i >= n_cells {
            continue;
        }
        let c = board.cell(i);
        let n = disp.cells[i].cards.len();
        let mut r = geo.card_rect((p.scale_x(c.def.x), p.scale_y(c.def.y)));
        if n > 0 {
            r = geo
                .card_rect(disp.column_coord(p, board, i, 0))
                .union(geo.card_rect(disp.column_coord(p, board, i, n - 1)));
        }
        cp.paint_highlight(painter, r.expand(2.0), HighlightKind::Hint);
    }

    // autoplay highlight
    if let Some(pl) = ov.pulse
        && pl.cell < n_cells
        && pl.count > 0
        && pl.ind + pl.count <= disp.cells[pl.cell].cards.len()
    {
        let first = geo.card_rect(disp.column_coord(p, board, pl.cell, pl.ind));
        let last = geo.card_rect(disp.column_coord(p, board, pl.cell, pl.ind + pl.count - 1));
        let seed = (pl.cell as u32) << 8 | pl.ind as u32;
        cp.paint_pulse(painter, first.union(last), pl.t, seed);
    }

    // middle button: the card on top of the others
    if let Some((cell, ind)) = ov.reveal
        && cell < n_cells
        && ind < disp.cells[cell].cards.len()
    {
        let at = disp.column_coord(p, board, cell, ind);
        paint_card(
            cp,
            painter,
            geo.card_rect(at),
            disp.cells[cell].cards[ind],
            false,
        );
    }

    // cards in flight
    if let Some(f) = &ov.flight {
        let from = disp.column_coord(p, board, f.src, f.src_ind);
        let to = disp.column_coord(p, board, f.dest, disp.cells[f.dest].cards.len());
        let sp = p.spacing(board.cell(f.src));
        let x = from.0 as f32 + (to.0 - from.0) as f32 * f.t;
        let y = from.1 as f32 + (to.1 - from.1) as f32 * f.t;
        for (k, (card, hidden)) in f.cards.iter().enumerate() {
            let at = (
                (x + (k as i32 * sp.dx) as f32).round() as i32,
                (y + (k as i32 * sp.dy) as f32).round() as i32,
            );
            paint_card(cp, painter, geo.card_rect(at), *card, *hidden);
        }
    }

    // cards held by the mouse
    if let Some((d, at)) = &ov.drag {
        let sp = p.spacing(board.cell(d.src));
        for k in 0..d.count {
            let pos = (at.0 + k as i32 * sp.dx, at.1 + k as i32 * sp.dy);
            let idx = d.ind + k;
            if let Some(&card) = disp.cells[d.src].cards.get(idx) {
                paint_card(cp, painter, geo.card_rect(pos), card, false);
            }
        }
    }
}
