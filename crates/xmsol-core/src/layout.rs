//! Board geometry: where piles and cards are drawn, and hit testing.
//!
//! Port of the coordinate math of xmsol.cpp (`scaleX`, `scaleY`,
//! `calcCardW`, `getDxDy`, `getColumnCoord`, `getColumnStart`, `hitTest`),
//! as pure functions of a [`Board`] and a [`LayoutParams`].
//!
//! # Coordinate system
//!
//! Rules files place piles in *virtual* coordinates `0..=1000` on both axes
//! (`Cell::def.x`, `Cell::def.y`): the position of the pile's top-left corner
//! as a fraction of the free space. A virtual coordinate maps to a pixel
//! position of the card's top-left corner inside the client area
//! (`scale_x`, `scale_y`):
//!
//! ```text
//! px = (width  - card_w - 2*border_w) * x / 1000 + border_w
//! py = (height - card_h - 2*border_h - panels) * y / 1000 + border_h + toolbar
//! ```
//!
//! where `panels` is the height of the visible tool bar plus status bar.
//! With `flip_x`/`flip_y` the virtual coordinate is mirrored first
//! (`1000 - x`) and the card spacing directions are reversed. Pixel origin is
//! the top-left of the client area, y grows downwards. Card `ind` of a pile
//! is drawn at the pile origin plus the sum of the per-card steps of the
//! cards below it: `(dx, dy)` for face-up and `(hdx, hdy)` for face-down
//! cards. Only the top `max_show` cards are laid out (`column_start`).
//!
//! # Filling the window (not in the original)
//!
//! The original sizes cards with [`LayoutParams::card_size_for_window`], which reserves room for
//! the longest fans and so leaves much of a large window empty. [`fit_card_size`] instead picks
//! the largest card at which the piles, as they are plus a few cards, still fit without running into
//! each other or off the board; with [`LayoutParams::fit_fans`] a fan that grows past the edge of
//! the board is squeezed to fit. Both are off unless the caller asks for them, so the original's
//! layout stays available bit for bit.

use crate::board::{Board, Cell};
use crate::rules::legacy::c::*;

/// Parameters of the layout (window size, card size, user options).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LayoutParams {
    /// Client area width in pixels.
    pub width: i32,
    /// Client area height in pixels.
    pub height: i32,
    /// Card width in pixels (`cardW`).
    pub card_w: i32,
    /// Card height in pixels (`cardH`).
    pub card_h: i32,
    /// Horizontal border (`borderW`).
    pub border_w: i32,
    /// Vertical border (`borderH`).
    pub border_h: i32,
    /// Mirror horizontally (`flipx`).
    pub flip_x: bool,
    /// Mirror vertically (`flipy`).
    pub flip_y: bool,
    /// Horizontal step of face-up cards in a pile growing sideways (`sequenceDx`).
    pub sequence_dx: i32,
    /// Vertical step of face-up cards (`sequenceDy`).
    pub sequence_dy: i32,
    /// Horizontal step of face-down cards (`seqHiddenDx`).
    pub seq_hidden_dx: i32,
    /// Vertical step of face-down cards (`seqHiddenDy`).
    pub seq_hidden_dy: i32,
    /// Height of the tool bar at the top, 0 if hidden (`toolH` if visible).
    pub toolbar_h: i32,
    /// Height of the status bar at the bottom, 0 if hidden (`statusH` if visible).
    pub statusbar_h: i32,
    /// Squeeze a fan that would run past the edge of the board (not in the original).
    pub fit_fans: bool,
    /// Extra pixels below `height` that fans may grow into: the piles are placed in the top
    /// `height` pixels of a taller board (not in the original; see [`fit_layout`]).
    pub fan_room: i32,
}

impl Default for LayoutParams {
    /// The defaults of a fresh install with the 800x570 default window.
    fn default() -> Self {
        LayoutParams {
            width: 792,
            height: 518,
            card_w: 71,
            card_h: 96,
            border_w: 15,
            border_h: 10,
            flip_x: false,
            flip_y: false,
            sequence_dx: 18,
            sequence_dy: 20,
            seq_hidden_dx: 6,
            seq_hidden_dy: 7,
            toolbar_h: 50,
            statusbar_h: 18,
            fit_fans: false,
            fan_room: 0,
        }
    }
}

/// Card steps within a pile (`getDxDy`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CardSpacing {
    /// Step in x between face-up cards.
    pub dx: i32,
    /// Step in y between face-up cards.
    pub dy: i32,
    /// Step in x for a face-down card.
    pub hdx: i32,
    /// Step in y for a face-down card.
    pub hdy: i32,
}

/// Result of [`hit_test`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hit {
    /// The pile under the point.
    pub cell: usize,
    /// The card index in the pile (0 for an empty pile).
    pub ind: usize,
    /// Offset from the point to the card's top-left corner (the
    /// `dragDx/dragDy` of the original; only meaningful when not dragging).
    pub offset: (i32, i32),
}

impl LayoutParams {
    /// `scaleX`: virtual x (0..=1000) to the pixel x of a card's left edge.
    pub fn scale_x(&self, x: i32) -> i32 {
        let x = if self.flip_x { 1000 - x } else { x };
        (self.width - self.card_w - self.border_w * 2) * x / 1000 + self.border_w
    }

    /// `scaleY`: virtual y (0..=1000) to the pixel y of a card's top edge.
    pub fn scale_y(&self, y: i32) -> i32 {
        let y = if self.flip_y { 1000 - y } else { y };
        let panels = self.statusbar_h + self.toolbar_h;
        (self.height - self.card_h - self.border_h * 2 - panels) * y / 1000
            + self.border_h
            + self.toolbar_h
    }

    /// `calcCardW`: card size for a window of `width` x `height` pixels, for
    /// card images of `bmp_w` x `bmp_h` (aspect ratio is preserved). Without
    /// images (0 size) the fixed 71x96 is used.
    pub fn card_size_for_window(width: i32, height: i32, bmp_w: i32, bmp_h: i32) -> (i32, i32) {
        if bmp_h == 0 || bmp_w == 0 {
            return (71, 96);
        }
        let w = 71 * width / 792;
        let h = 96 * height / 518;
        let h1 = w * bmp_h / bmp_w;
        let w1 = h * bmp_w / bmp_h;
        if w > w1 { (w1, h) } else { (w, h1) }
    }

    /// The same parameters with a `card_w` x `card_h` card and the borders that belong to it
    /// (the original's 15 x 10 for a 71 x 96 card, scaled; at least 2).
    pub fn with_card(self, card_w: i32, card_h: i32) -> LayoutParams {
        LayoutParams {
            card_w,
            card_h,
            border_w: (15 * card_w / 71).max(2),
            border_h: (10 * card_h / 96).max(2),
            ..self
        }
    }

    /// Pixel range of the board the cards may use, `[left, top, right, bottom]`.
    fn board_limits(&self) -> [i32; 4] {
        [
            self.border_w,
            self.toolbar_h + self.border_h,
            self.width - self.border_w,
            self.height - self.statusbar_h - self.border_h + self.fan_room,
        ]
    }

    /// Corner rounding diameter `cornersW` for `corners` percent.
    pub fn corner_diameter(&self, corners: i32) -> i32 {
        (self.card_w + self.card_h) * corners / 200
    }

    /// `getDxDy`: direction and spacing of cards in a pile. With [`fit_fans`](Self::fit_fans) a
    /// fan that would run past the edge of the board is squeezed to fit.
    pub fn spacing(&self, c: &Cell) -> CardSpacing {
        let sp = self.base_spacing(c);
        if !self.fit_fans {
            return sp;
        }
        // steps between the laid-out cards
        let (mut nh, mut nu) = (0i64, 0i64);
        for i in column_start(c)..c.len() - 1 {
            if c.is_hidden(i) { nh += 1 } else { nu += 1 }
        }
        let [l, t, r, b] = self.board_limits();
        let (x0, y0) = (self.scale_x(c.def.x), self.scale_y(c.def.y));
        let (dx, hdx) = squeeze(
            sp.dx,
            sp.hdx,
            nu,
            nh,
            x0 - l,
            r - self.card_w - x0,
            self.card_w,
        );
        let (dy, hdy) = squeeze(
            sp.dy,
            sp.hdy,
            nu,
            nh,
            y0 - t,
            b - self.card_h - y0,
            self.card_h,
        );
        CardSpacing { dx, dy, hdx, hdy }
    }

    /// The original's `getDxDy`, without squeezing.
    fn base_spacing(&self, c: &Cell) -> CardSpacing {
        let (mut dx, mut dy, mut hdx, mut hdy);
        match c.def.dir {
            DIR_DOWN => {
                dx = 0;
                hdx = 0;
                dy = self.sequence_dy.max(1);
                hdy = self.seq_hidden_dy.max(1);
            }
            DIR_RIGHT => {
                dy = 0;
                hdy = 0;
                dx = self.sequence_dx.max(1);
                hdx = self.seq_hidden_dx.max(1);
            }
            DIR_UP => {
                dx = 0;
                hdx = 0;
                dy = -self.sequence_dy.max(1);
                hdy = -self.seq_hidden_dy.max(1);
            }
            DIR_LEFT => {
                dy = 0;
                hdy = 0;
                dx = -self.sequence_dx.max(1);
                hdx = -self.seq_hidden_dx.max(1);
            }
            _ => return CardSpacing::default(),
        }
        if self.flip_x {
            dx = -dx;
            hdx = -hdx;
        }
        if self.flip_y {
            dy = -dy;
            hdy = -hdy;
        }
        let d = c.def.spacing;
        dx = dx * d * self.card_w / 7100;
        dy = dy * d * self.card_h / 9600;
        hdx = hdx * d * self.card_w / 7100;
        hdy = hdy * d * self.card_h / 9600;
        CardSpacing { dx, dy, hdx, hdy }
    }
}

/// Squeezes one axis of a fan: `step` per face-up and `hstep` per face-down card, `nu` and `nh`
/// steps of each, with `back` pixels of room behind the pile's origin and `ahead` in front of
/// its first card. Face-up steps keep at least a sixth of a card so the corners stay readable.
fn squeeze(
    step: i32,
    hstep: i32,
    nu: i64,
    nh: i64,
    back: i32,
    ahead: i32,
    card: i32,
) -> (i32, i32) {
    let total = nu * step as i64 + nh * hstep as i64;
    let room = if total >= 0 { ahead } else { back } as i64;
    if total == 0 || total.abs() <= room.max(0) {
        return (step, hstep);
    }
    let room = room.max(0);
    let scale = |v: i32, min: i32| -> i32 {
        if v == 0 {
            return 0;
        }
        let s = (v as i64 * room / total.abs()) as i32;
        let s = s.abs().max(min.min(v.abs()));
        s * v.signum()
    };
    let min_up = (card / 6).max(1);
    let up = scale(step, min_up);
    // whatever the face-up cards keep, the face-down ones share what is left
    let left = room - nu * up.abs() as i64;
    let hidden = if nh > 0 && hstep != 0 {
        let h = (left / nh).clamp(1, hstep.abs() as i64) as i32;
        h * hstep.signum()
    } else {
        hstep
    };
    (up, hidden)
}

/// Extra face-up cards assumed on top of each fanned pile when sizing cards.
const DESIGN_EXTRA: i32 = 3;
/// Smallest gap kept between piles that were apart in the original layout, in card sizes.
const MIN_GAP: f64 = 0.08;

/// The box `[left, top, right, bottom]` a pile covers when it holds its cards plus
/// `extra` face-up cards; unsqueezed, or with `squeezed` as tight as [`squeeze`] can make it.
fn design_box(p: &LayoutParams, c: &Cell, extra: i32, squeezed: bool) -> [i32; 4] {
    let (x0, y0) = (p.scale_x(c.def.x), p.scale_y(c.def.y));
    let (mut x, mut y) = (x0, y0);
    if c.def.dir != DIR_NO {
        let mut sp = p.base_spacing(c);
        if squeezed {
            let tight = |v: i32, min: i32| min.min(v.abs()) * v.signum();
            sp = CardSpacing {
                dx: tight(sp.dx, (p.card_w / 6).max(1)),
                dy: tight(sp.dy, (p.card_h / 6).max(1)),
                hdx: tight(sp.hdx, 1),
                hdy: tight(sp.hdy, 1),
            };
        }
        let len = c.len();
        let n = (len.max(1) + extra).min(c.def.max_show.max(1));
        let first = column_start(c);
        for k in 0..n - 1 {
            if first + k < len && c.is_hidden(first + k) {
                x += sp.hdx;
                y += sp.hdy;
            } else {
                x += sp.dx;
                y += sp.dy;
            }
        }
    }
    [
        x0.min(x),
        y0.min(y),
        x0.max(x) + p.card_w,
        y0.max(y) + p.card_h,
    ]
}

/// True if the piles of `board` fit at `p` as well as they fit in the original's default layout
/// `r`: piles that were apart stay apart (by at least [`MIN_GAP`]) and piles stay on the board
/// (a pile that stuck out there must fit once its cards are fully squeezed, as
/// [`LayoutParams::fit_fans`] will draw it). Piles are measured with
/// [`DESIGN_EXTRA`] cards on top of what they hold; a pair that touches that way in `r` is held
/// apart by their present cards alone.
fn layout_fits(board: &Board, p: &LayoutParams, r: &LayoutParams) -> bool {
    let cells = board.cells();
    let boxes = |q: &LayoutParams, extra| -> Vec<[i32; 4]> {
        cells
            .iter()
            .map(|c| design_box(q, c, extra, false))
            .collect()
    };
    let (bp, br) = (boxes(p, DESIGN_EXTRA), boxes(r, DESIGN_EXTRA));
    let (dp, dr) = (boxes(p, 0), boxes(r, 0));
    let sp: Vec<_> = cells.iter().map(|c| design_box(p, c, 0, true)).collect();
    let (pw, ph) = (p.card_w as f64, p.card_h as f64);
    let (rw, rh) = (r.card_w as f64, r.card_h as f64);
    let (lp, lr) = (p.board_limits(), r.board_limits());
    // slack to each board edge (left, top, right, bottom) of a box
    let slack = |b: [i32; 4], l: [i32; 4]| [b[0] - l[0], b[1] - l[1], l[2] - b[2], l[3] - b[3]];
    for i in 0..cells.len() {
        let (a, ra) = (bp[i], br[i]);
        let (now, was, tight) = (slack(a, lp), slack(ra, lr), slack(sp[i], lp));
        // on the board as it was in the original; one that stuck out must fit when squeezed
        if (0..4).any(|e| {
            if was[e] >= 0 {
                now[e] < 0
            } else {
                tight[e] < 0
            }
        }) {
            return false;
        }
        for j in i + 1..cells.len() {
            let (b, rb) = (bp[j], br[j]);
            let sep = |u: [i32; 4], v: [i32; 4]| {
                (
                    (v[0] - u[2]).max(u[0] - v[2]),
                    (v[1] - u[3]).max(u[1] - v[3]),
                )
            };
            let (mut rx, mut ry) = sep(ra, rb);
            let (mut x, mut y) = sep(a, b);
            if rx < 0 && ry < 0 {
                // touching with the extra cards: keep at least the present cards apart
                (rx, ry) = sep(dr[i], dr[j]);
                (x, y) = sep(dp[i], dp[j]);
                if rx < 0 && ry < 0 {
                    continue; // they overlapped in the original too
                }
            }
            let need = |was: i32, rdim: f64, dim: f64| (was as f64 / rdim).min(MIN_GAP) * dim;
            let apart_x = rx >= 0 && x as f64 >= need(rx, rw, pw);
            let apart_y = ry >= 0 && y as f64 >= need(ry, rh, ph);
            if !apart_x && !apart_y {
                return false;
            }
        }
    }
    true
}

/// Card size that fills the board: the largest card of aspect `bmp_w` : `bmp_h` at which the
/// piles of `board` fit in the area of `p` (see the module notes); never smaller than
/// [`LayoutParams::card_size_for_window`]. `p` gives the area, the mirroring and the spacing
/// settings; its card size is ignored.
pub fn fit_card_size(board: &Board, p: &LayoutParams, bmp_w: i32, bmp_h: i32) -> (i32, i32) {
    let base = LayoutParams::card_size_for_window(p.width, p.height, bmp_w, bmp_h);
    if bmp_w <= 0 || bmp_h <= 0 || board.cells().is_empty() {
        return base;
    }
    let r = LayoutParams::default();
    let at = |h: i32| {
        let w = ((h as i64 * bmp_w as i64 + bmp_h as i64 / 2) / bmp_h as i64) as i32;
        p.with_card(w.max(1), h)
    };
    let fits = |h: i32| layout_fits(board, &at(h), &r);
    let (mut lo, mut hi) = (base.1.max(1), p.height.max(1));
    if !fits(lo) {
        return base;
    }
    while lo < hi {
        let mid = lo + (hi - lo + 1) / 2;
        if fits(mid) { lo = mid } else { hi = mid - 1 }
    }
    let q = at(lo);
    if q.card_h > base.1 {
        (q.card_w, q.card_h)
    } else {
        base
    }
}

/// Layout that fills the area of `p`: cards from [`fit_card_size`], and when the card size is
/// limited by the width, the piles packed into the top of the board (as tight as the original
/// layout allows) with the rest left for the fans ([`LayoutParams::fan_room`]).
pub fn fit_layout(board: &Board, p: &LayoutParams, bmp_w: i32, bmp_h: i32) -> LayoutParams {
    let (cw, ch) = fit_card_size(board, p, bmp_w, bmp_h);
    let q = p.with_card(cw, ch);
    if board.cells().is_empty() || !layout_fits(board, &q, &LayoutParams::default()) {
        return q;
    }
    let at = |h: i32| LayoutParams {
        height: h,
        fan_room: p.height - h,
        ..q
    };
    let fits = |h: i32| {
        layout_fits(
            board,
            &LayoutParams {
                fan_room: 0,
                ..at(h)
            },
            &LayoutParams::default(),
        )
    };
    let (mut lo, mut hi) = (ch.min(p.height), p.height);
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        if fits(mid) { hi = mid } else { lo = mid + 1 }
    }
    at(lo)
}

/// `getColumnStart`: index of the first card that is laid out (older cards
/// beyond `max_show` are not shown).
pub fn column_start(c: &Cell) -> i32 {
    0.max(c.len() - c.def.max_show)
}

/// `getColumnCoord`: top-left pixel position of card `ind` of pile `cell`.
/// `ind` may equal the pile size (the position where the next card lands).
pub fn column_coord(p: &LayoutParams, board: &Board, cell: usize, ind: i32) -> (i32, i32) {
    let c = board.cell(cell);
    let sp = p.spacing(c);
    let mut x = p.scale_x(c.def.x);
    let mut y = p.scale_y(c.def.y);
    for i in column_start(c)..ind {
        if c.is_hidden(i) {
            x += sp.hdx;
            y += sp.hdy;
        } else {
            x += sp.dx;
            y += sp.dy;
        }
    }
    (x, y)
}

/// `hitTest`: which pile/card is under the pixel `(mx, my)`?
///
/// `dragging` is `Some((drag_dx, drag_dy))` while a card is being dragged:
/// then the point tested is the centre of the dragged card (the mouse
/// position plus the grab offset plus half a card), as the original does.
/// Later piles / cards win over earlier ones (they are drawn on top).
pub fn hit_test(
    p: &LayoutParams,
    board: &Board,
    mx: i32,
    my: i32,
    dragging: Option<(i32, i32)>,
) -> Option<Hit> {
    let (mut mx, mut my) = (mx, my);
    if let Some((ddx, ddy)) = dragging {
        mx += ddx + p.card_w / 2;
        my += ddy + p.card_h / 2;
    }
    let inside = |x: i32, y: i32| mx >= x && mx < x + p.card_w && my >= y && my < y + p.card_h;
    let mut result: Option<Hit> = None;
    // empty piles
    for (i, c) in board.cells().iter().enumerate() {
        if c.is_empty() {
            let x = p.scale_x(c.def.x);
            let y = p.scale_y(c.def.y);
            if inside(x, y) {
                result = Some(Hit {
                    cell: i,
                    ind: 0,
                    offset: (x - mx, y - my),
                });
            }
        }
    }
    // cards
    for (i, c) in board.cells().iter().enumerate() {
        let mut x = p.scale_x(c.def.x);
        let mut y = p.scale_y(c.def.y);
        let sp = p.spacing(c);
        for j in column_start(c)..c.len() {
            if inside(x, y) {
                result = Some(Hit {
                    cell: i,
                    ind: j as usize,
                    offset: (x - mx, y - my),
                });
            }
            if c.is_hidden(j) {
                x += sp.hdx;
                y += sp.hdy;
            } else {
                x += sp.dx;
                y += sp.dy;
            }
        }
    }
    result
}

/// The rank an empty pile is restricted to, as the UI draws it
/// (`paintBoard`): `1..=13` for a rank, `RANK_NO` (14) for "nothing may be
/// placed", `0` for no restriction. The random / same-base / "all kings
/// first" rules are resolved against the current board.
pub fn empty_cell_rank(board: &Board, cell: usize) -> i32 {
    let c = board.cell(cell);
    let mut j = (c.def.in_rule & RANK_MASK) >> RANK_ROT;
    if j == RANK_RANDOM {
        j = board.random_rank();
    }
    if j == RANK_RANDOMPLUS1 {
        j = board.random_rank() % 13 + 1;
    }
    if j == RANK_SAMEBASE {
        j = board.base_rank();
    }
    if j == RANK_KING4 {
        j = board.king4();
    }
    j
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::card::Card;
    use crate::rules::legacy::LegacyCell;

    fn fan(n: usize, hidden: usize, y: i32) -> Cell {
        let mut c = Cell::new(LegacyCell {
            x: 500,
            y,
            dir: DIR_DOWN,
            spacing: 100,
            max_show: 255,
            ..LegacyCell::default()
        });
        c.cards = vec![Card(1); n];
        c.hidden = (0..n).map(|i| i < hidden).collect();
        c
    }

    fn params(fit: bool) -> LayoutParams {
        LayoutParams {
            width: 1000,
            height: 600,
            toolbar_h: 0,
            statusbar_h: 0,
            fit_fans: fit,
            ..LayoutParams::default()
        }
        .with_card(80, 120)
    }

    fn last_bottom(p: &LayoutParams, c: &Cell) -> i32 {
        let sp = p.spacing(c);
        let mut y = p.scale_y(c.def.y);
        for i in 0..c.len() - 1 {
            y += if c.is_hidden(i) { sp.hdy } else { sp.dy };
        }
        y + p.card_h
    }

    #[test]
    fn short_fans_are_not_squeezed() {
        let c = fan(5, 2, 300);
        assert_eq!(params(true).spacing(&c), params(false).spacing(&c));
    }

    #[test]
    fn long_fans_are_squeezed_onto_the_board() {
        let p = params(true);
        let bottom = p.board_limits()[3];
        for (n, hidden, y) in [(19, 6, 300), (30, 0, 500), (40, 10, 0), (13, 0, 1000)] {
            let c = fan(n, hidden, y);
            assert!(
                last_bottom(&params(false), &c) > bottom,
                "test needs an overflowing fan"
            );
            let sp = p.spacing(&c);
            let fits = last_bottom(&p, &c) <= bottom;
            let at_min = sp.dy == p.card_h / 6;
            assert!(fits || at_min, "{n} cards at y={y}: {sp:?}");
            assert!(sp.dy >= p.card_h / 6 && sp.hdy >= 1, "{sp:?}");
            assert!(sp.dy <= params(false).spacing(&c).dy);
        }
    }

    #[test]
    fn fans_upwards_are_squeezed_too() {
        let p = params(true);
        let mut c = fan(30, 0, 1000);
        c.def.dir = DIR_UP;
        let sp = p.spacing(&c);
        assert!(sp.dy < 0);
        let top = p.scale_y(1000) + sp.dy * 29;
        assert!(
            top >= p.board_limits()[1] || sp.dy == -p.card_h / 6,
            "{top} {sp:?}"
        );
        let mut short = fan(12, 0, 1000);
        short.def.dir = DIR_UP;
        let sp = p.spacing(&short);
        let top = p.scale_y(1000) + sp.dy * 11;
        assert!(top >= p.board_limits()[1], "{top} {sp:?}");
    }
}
