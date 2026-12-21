//! Code-drawn cards: crisp at any size, no image files.

use std::f32::consts::PI;

use egui::epaint::{CornerRadius, Shape, Stroke, StrokeKind, TextShape};
use egui::{Align2, Color32, FontId, Painter, Pos2, Rect, Vec2, pos2, vec2};

use super::card::{CardFace, CellKind, Suit, rank_label};
use super::items::{BackPattern, VectorBack, VectorStyle};

fn cr(r: f32) -> CornerRadius {
    CornerRadius::from(r.max(0.0).round().min(250.0) as u8)
}

/// Draw one suit symbol centred at `c`, fitting a square of side `size`.
/// `flipped` rotates it 180 degrees (lower half pips).
pub fn draw_suit(p: &Painter, c: Pos2, size: f32, suit: Suit, color: Color32, flipped: bool) {
    let sgn = if flipped { -1.0 } else { 1.0 };
    // Unit coordinates: x, y in -0.5..0.5, y down.
    let pt = |x: f32, y: f32| pos2(c.x + sgn * x * size, c.y + sgn * y * size);
    let circle = |x: f32, y: f32, r: f32| {
        p.circle_filled(pt(x, y), r * size, color);
    };
    let poly = |pts: &[(f32, f32)]| {
        p.add(Shape::convex_polygon(
            pts.iter().map(|&(x, y)| pt(x, y)).collect(),
            color,
            Stroke::NONE,
        ));
    };
    match suit {
        Suit::Diamond => poly(&[(0.0, -0.5), (0.36, 0.0), (0.0, 0.5), (-0.36, 0.0)]),
        Suit::Heart => {
            circle(-0.235, -0.2, 0.265);
            circle(0.235, -0.2, 0.265);
            poly(&[(-0.495, -0.12), (0.495, -0.12), (0.0, 0.5)]);
            poly(&[(-0.3, -0.3), (0.3, -0.3), (0.0, 0.1)]);
        }
        Suit::Spade => {
            circle(-0.235, 0.12, 0.265);
            circle(0.235, 0.12, 0.265);
            poly(&[(-0.495, 0.04), (0.495, 0.04), (0.0, -0.5)]);
            poly(&[(-0.3, 0.22), (0.3, 0.22), (0.0, -0.1)]);
            poly(&[(0.0, 0.05), (-0.17, 0.5), (0.17, 0.5)]);
        }
        Suit::Club => {
            circle(0.0, -0.25, 0.235);
            circle(-0.26, 0.1, 0.235);
            circle(0.26, 0.1, 0.235);
            circle(0.0, 0.0, 0.2);
            poly(&[(0.0, 0.0), (-0.17, 0.5), (0.17, 0.5)]);
        }
    }
}

fn text_rotated(p: &Painter, anchor: Pos2, text: &str, size: f32, color: Color32) {
    let galley = p.layout_no_wrap(text.to_owned(), FontId::proportional(size), color);
    p.add(TextShape::new(anchor, galley, color).with_angle(PI));
}

// Pip positions on a 3-column grid. (column 0..=2, row fraction 0..=1)
fn pips_for(rank: u8) -> &'static [(u8, f32)] {
    const T: f32 = 1.0 / 3.0;
    match rank {
        1 => &[(1, 0.5)],
        2 => &[(1, 0.0), (1, 1.0)],
        3 => &[(1, 0.0), (1, 0.5), (1, 1.0)],
        4 => &[(0, 0.0), (2, 0.0), (0, 1.0), (2, 1.0)],
        5 => &[(0, 0.0), (2, 0.0), (1, 0.5), (0, 1.0), (2, 1.0)],
        6 => &[(0, 0.0), (2, 0.0), (0, 0.5), (2, 0.5), (0, 1.0), (2, 1.0)],
        7 => &[
            (0, 0.0),
            (2, 0.0),
            (1, 0.25),
            (0, 0.5),
            (2, 0.5),
            (0, 1.0),
            (2, 1.0),
        ],
        8 => &[
            (0, 0.0),
            (2, 0.0),
            (1, 0.25),
            (0, 0.5),
            (2, 0.5),
            (1, 0.75),
            (0, 1.0),
            (2, 1.0),
        ],
        9 => &[
            (0, 0.0),
            (2, 0.0),
            (0, T),
            (2, T),
            (1, 0.5),
            (0, 2.0 * T),
            (2, 2.0 * T),
            (0, 1.0),
            (2, 1.0),
        ],
        10 => &[
            (0, 0.0),
            (2, 0.0),
            (1, 1.0 / 6.0),
            (0, T),
            (2, T),
            (0, 2.0 * T),
            (2, 2.0 * T),
            (1, 5.0 / 6.0),
            (0, 1.0),
            (2, 1.0),
        ],
        _ => &[],
    }
}

/// Ink bounds of `text` at font `size`, relative to where its galley is placed.
type Measure<'a> = dyn Fn(&str, f32) -> Rect + 'a;

fn measure_with(p: &Painter) -> impl Fn(&str, f32) -> Rect + '_ {
    |text: &str, size: f32| {
        p.layout_no_wrap(text.to_owned(), FontId::proportional(size), Color32::WHITE)
            .mesh_bounds
    }
}

/// A court card's framed panel and its big letter.
struct Court {
    panel: Rect,
    stroke: f32,
    radius: f32,
    letter_pos: Pos2,
    letter_size: f32,
    letter_ink: Rect,
}

/// Where everything on a card face goes, worked out from the glyphs' real ink so that no two
/// parts touch (`face_parts_never_overlap` checks every rank at many sizes).
struct FaceLayout {
    /// Upright corner rank: galley position, font size and ink box.
    rank_pos: Pos2,
    fsize: f32,
    rank_ink: Rect,
    /// Upright corner suit: centre and size.
    suit_c: Pos2,
    ssize: f32,
    /// Suit symbols in the body: centre, size, turned.
    pips: Vec<(Pos2, f32, bool)>,
    court: Option<Court>,
}

fn turn_in(rect: Rect, q: Pos2) -> Pos2 {
    pos2(rect.min.x + rect.max.x - q.x, rect.min.y + rect.max.y - q.y)
}

fn turn_rect(rect: Rect, r: Rect) -> Rect {
    Rect::from_two_pos(turn_in(rect, r.min), turn_in(rect, r.max))
}

fn suit_box(c: Pos2, size: f32) -> Rect {
    Rect::from_center_size(c, Vec2::splat(size))
}

/// True when no two boxes come within `gap` of each other.
fn apart(boxes: &[Rect], gap: f32) -> bool {
    boxes.iter().enumerate().all(|(i, a)| {
        boxes[i + 1..]
            .iter()
            .all(|b| !a.expand(gap * 0.5).intersects(b.expand(gap * 0.5)))
    })
}

fn face_layout(rect: Rect, rank: u8, measure: &Measure) -> FaceLayout {
    let (w, h) = (rect.width(), rect.height());

    // Corner index: rank and suit side by side, so both stay visible in the narrow strip
    // left by the next card of a fan. The ink's top-left sits at a fixed margin.
    let full = (h * 0.15).min(w * 0.21).max(6.0);
    let label = rank_label(rank);
    let fsize = if label.len() > 1 { full * 0.88 } else { full };
    let ink = measure(label, fsize);
    let (mx, my) = (rect.min.x + w * 0.07, rect.min.y + h * 0.035);
    let rank_pos = pos2(mx - ink.min.x, my - ink.min.y);
    let rank_ink = ink.translate(rank_pos.to_vec2());
    let ssize = fsize * 0.78;
    let suit_c = pos2(
        rank_ink.max.x + (ssize * 0.15).max(1.5) + ssize * 0.5,
        rank_ink.center().y,
    );
    // The body starts below the tallest index any rank has, so all ranks line up.
    let k = measure("K", full);
    let index_bottom = (my + k.height().max(full * 0.78))
        .max(rank_ink.max.y)
        .max(suit_c.y + ssize * 0.5);
    let gap = (h * 0.03).max(1.5);
    let inset = index_bottom + gap - rect.min.y;
    let body = Rect::from_min_max(
        pos2(rect.min.x + w * 0.1, rect.min.y + inset),
        pos2(rect.max.x - w * 0.1, rect.max.y - inset),
    );

    let mut pips = Vec::new();
    let mut court = None;
    match rank {
        1 => {
            let size = (w * 0.46).min(body.width()).min(body.height());
            pips.push((rect.center(), size, false));
        }
        2..=10 => {
            let mut psize = if rank >= 9 { w * 0.17 } else { w * 0.2 };
            for _ in 0..40 {
                let half = (w * 0.24).min((body.width() - psize) * 0.5).max(0.0);
                let (top, bottom) = (body.min.y + psize * 0.5, body.max.y - psize * 0.5);
                pips = pips_for(rank)
                    .iter()
                    .map(|&(col, row)| {
                        let x = rect.center().x + half * (col as f32 - 1.0);
                        (pos2(x, top + (bottom - top) * row), psize, row > 0.5)
                    })
                    .collect();
                let boxes: Vec<Rect> = pips.iter().map(|&(c, s, _)| suit_box(c, s)).collect();
                if bottom >= top && apart(&boxes, (psize * 0.12).max(1.0)) {
                    break;
                }
                psize *= 0.93;
            }
        }
        _ => {
            // Court card: framed panel, a suit in two corners, the big letter between them.
            let panel = Rect::from_min_max(
                pos2(rect.min.x + w * 0.22, body.min.y),
                pos2(rect.max.x - w * 0.22, body.max.y),
            );
            let stroke = (w * 0.015).max(1.0);
            let ss = (w * 0.15)
                .min(panel.width() * 0.3)
                .min(panel.height() * 0.25);
            let pad = stroke + ss * 0.3;
            let c = panel.min + Vec2::splat(pad + ss * 0.5);
            pips.push((c, ss, false));
            pips.push((turn_in(rect, c), ss, true));
            // The letter's ink fits between the two suits and inside the frame.
            let room = Rect::from_min_max(
                pos2(panel.min.x + pad, c.y + ss * 0.5 + ss * 0.25),
                pos2(panel.max.x - pad, panel.max.y - pad - ss - ss * 0.25),
            );
            let unit = measure(label, 100.0);
            let mut size = (100.0
                * (room.height() / unit.height()).min(room.width() / unit.width()))
            .min(h * 0.36)
            .max(1.0);
            let (mut letter_pos, mut letter_ink) = (panel.center(), Rect::NOTHING);
            for _ in 0..20 {
                let ink = measure(label, size);
                letter_pos = panel.center() - ink.center().to_vec2();
                letter_ink = ink.translate(letter_pos.to_vec2());
                if room.contains_rect(letter_ink) {
                    break;
                }
                size *= 0.95;
            }
            court = Some(Court {
                panel,
                stroke,
                radius: w * 0.06,
                letter_pos,
                letter_size: size,
                letter_ink,
            });
        }
    }
    FaceLayout {
        rank_pos,
        fsize,
        rank_ink,
        suit_c,
        ssize,
        pips,
        court,
    }
}

impl FaceLayout {
    /// The corner indices (upright and turned): rank ink and suit boxes.
    fn index_boxes(&self, rect: Rect) -> [Rect; 4] {
        let suit = suit_box(self.suit_c, self.ssize);
        [
            self.rank_ink,
            suit,
            turn_rect(rect, self.rank_ink),
            turn_rect(rect, suit),
        ]
    }
}

pub fn draw_face(p: &Painter, rect: Rect, card: CardFace, s: &VectorStyle, radius: f32) {
    let r = cr(radius);
    p.rect_filled(rect, r, s.face);
    let ink = s.suit_color(card.suit);
    let lay = face_layout(rect, card.rank, &measure_with(p));
    let label = rank_label(card.rank);

    // Corner indices (top-left upright, bottom-right turned around the card centre).
    let galley = p.layout_no_wrap(label.to_owned(), FontId::proportional(lay.fsize), ink);
    p.galley(lay.rank_pos, galley, ink);
    draw_suit(p, lay.suit_c, lay.ssize, card.suit, ink, false);
    text_rotated(p, turn_in(rect, lay.rank_pos), label, lay.fsize, ink);
    draw_suit(
        p,
        turn_in(rect, lay.suit_c),
        lay.ssize,
        card.suit,
        ink,
        true,
    );

    if let Some(c) = &lay.court {
        p.rect_filled(c.panel, cr(c.radius), s.court);
        p.rect_stroke(
            c.panel,
            cr(c.radius),
            Stroke::new(c.stroke, ink),
            StrokeKind::Inside,
        );
        let galley = p.layout_no_wrap(label.to_owned(), FontId::proportional(c.letter_size), ink);
        p.galley(c.letter_pos, galley, ink);
    }
    for &(c, size, turned) in &lay.pips {
        draw_suit(p, c, size, card.suit, ink, turned);
    }

    p.rect_stroke(rect, r, Stroke::new(1.0, s.border), StrokeKind::Inside);
}

pub fn draw_back(p: &Painter, rect: Rect, b: &VectorBack, radius: f32) {
    let w = rect.width();
    let r = cr(radius);
    p.rect_filled(rect, r, b.color);
    let inset = (w * 0.07).max(2.0);
    let inner = rect.shrink(inset);
    let stroke = Stroke::new((w * 0.02).max(1.0), b.pattern_color);
    // Card edge in a lighter outline so it reads on any table.
    p.rect_stroke(
        rect,
        r,
        Stroke::new(1.0, Color32::from_rgba_unmultiplied(0, 0, 0, 90)),
        StrokeKind::Inside,
    );
    p.rect_stroke(inner, cr(radius * 0.5), stroke, StrokeKind::Inside);

    let clip = p.with_clip_rect(inner.shrink(stroke.width));
    let step = (w * 0.14).max(4.0);
    let (x0, y0, x1, y1) = (inner.min.x, inner.min.y, inner.max.x, inner.max.y);
    let span = (x1 - x0) + (y1 - y0);
    let thin = Stroke::new((w * 0.012).max(0.75), b.pattern_color.gamma_multiply(0.8));
    match b.pattern {
        BackPattern::Solid => {}
        BackPattern::Lattice | BackPattern::Stripes => {
            let mut d = -(y1 - y0);
            while d < span {
                clip.line_segment([pos2(x0 + d, y1), pos2(x0 + d + (y1 - y0), y0)], thin);
                d += step;
            }
            if b.pattern == BackPattern::Lattice {
                let mut d = 0.0;
                while d < span {
                    clip.line_segment([pos2(x0 + d, y1), pos2(x0 + d - (y1 - y0), y0)], thin);
                    d += step;
                }
            }
        }
    }
    // Central emblem.
    let c = rect.center();
    let e = w * 0.2;
    let diamond = vec![
        pos2(c.x, c.y - e * 1.2),
        pos2(c.x + e, c.y),
        pos2(c.x, c.y + e * 1.2),
        pos2(c.x - e, c.y),
    ];
    p.add(Shape::convex_polygon(diamond, b.color, stroke));
}

pub fn draw_cell(p: &Painter, rect: Rect, kind: CellKind, color: Color32, radius: f32) {
    let r = cr(radius);
    let w = rect.width();
    p.rect_filled(rect, r, color.gamma_multiply(0.12));
    p.rect_stroke(
        rect.shrink(0.5),
        r,
        Stroke::new((w * 0.025).max(1.0), color),
        StrokeKind::Inside,
    );
    let c = rect.center();
    let faint = color.gamma_multiply(0.8);
    match kind {
        CellKind::Empty => {}
        CellKind::Rank(n) => {
            p.text(
                c,
                Align2::CENTER_CENTER,
                rank_label(n),
                FontId::proportional(w * 0.4),
                faint,
            );
        }
        CellKind::Suit(s) => draw_suit(p, c, w * 0.42, s, faint, false),
        // One filled outline each, so a translucent colour has no darker overlaps.
        CellKind::Blocked => {
            let (outline, tris) = cross_shape(c, w * 0.22 * 2f32.sqrt(), (w * 0.02).max(0.75));
            fill_shape(p, &outline, &tris, faint);
        }
        CellKind::Redeal => {
            let (outline, tris) = redeal_shape(c, w * 0.2, (w * 0.03).max(0.9));
            fill_shape(p, &outline, &tris, faint);
        }
    }
}

/// Fill a (possibly concave) shape in one mesh: `tris` index `outline` and cover it without
/// overlapping, and a one-pixel fringe fading out round the outline smooths the edge. Unlike
/// stacking strokes and polygons, a translucent colour stays even everywhere.
fn fill_shape(p: &Painter, outline: &[Pos2], tris: &[[u32; 3]], color: Color32) {
    let n = outline.len();
    if n < 3 {
        return;
    }
    let feather = 1.0 / p.ctx().pixels_per_point();
    // outward side from the winding
    let area: f32 = (0..n)
        .map(|i| {
            let (a, b) = (outline[i], outline[(i + 1) % n]);
            a.x * b.y - b.x * a.y
        })
        .sum();
    let side = if area > 0.0 { 1.0 } else { -1.0 };
    let normal = |a: Pos2, b: Pos2| {
        let d = (b - a).normalized();
        vec2(d.y, -d.x) * side
    };
    let mut mesh = egui::Mesh::default();
    for &v in outline {
        mesh.colored_vertex(v, color);
    }
    for t in tris {
        mesh.add_triangle(t[0], t[1], t[2]);
    }
    for i in 0..n {
        let (prev, v, next) = (outline[(i + n - 1) % n], outline[i], outline[(i + 1) % n]);
        let (n0, n1) = (normal(prev, v), normal(v, next));
        let m = (n0 + n1).normalized();
        let scale = 1.0 / m.dot(n0).max(0.3);
        mesh.colored_vertex(v + m * feather * scale, Color32::TRANSPARENT);
    }
    let n32 = n as u32;
    for i in 0..n32 {
        let j = (i + 1) % n32;
        mesh.add_triangle(i, j, n32 + j);
        mesh.add_triangle(i, n32 + j, n32 + i);
    }
    p.add(Shape::mesh(mesh));
}

/// Outline and triangles of a ring with an arrow head at its end (a "deal again" sign):
/// radius `r` to the middle of the band, band half-width `h`.
fn redeal_shape(c: Pos2, r: f32, h: f32) -> (Vec<Pos2>, Vec<[u32; 3]>) {
    const STEPS: usize = 40;
    let start = -PI * 0.5 + 0.25;
    let sweep = 2.0 * PI - 1.25;
    let end = start + sweep;
    let tip_angle = end + 0.65;
    let wing = h * 1.7;
    let at = |a: f32, rad: f32| c + rad * vec2(a.cos(), a.sin());
    let arc = |rad: f32| -> Vec<Pos2> {
        (0..=STEPS)
            .map(|i| at(start + sweep * i as f32 / STEPS as f32, rad))
            .collect()
    };
    let (outer, inner) = (arc(r + h), arc(r - h));
    // outline: outer arc, arrow head, inner arc back
    let mut pts = outer.clone();
    let p_out = pts.len() as u32;
    pts.push(at(end, r + h + wing));
    let tip = pts.len() as u32;
    pts.push(at(tip_angle, r));
    let p_in = pts.len() as u32;
    pts.push(at(end, (r - h - wing).max(0.0)));
    let inner0 = pts.len() as u32;
    pts.extend(inner.iter().rev());
    let o = |i: usize| i as u32;
    let inn = |i: usize| inner0 + (STEPS - i) as u32;
    let mut tris = Vec::new();
    for i in 0..STEPS {
        tris.push([o(i), o(i + 1), inn(i + 1)]);
        tris.push([o(i), inn(i + 1), inn(i)]);
    }
    let (a_out, a_in) = (o(STEPS), inn(STEPS));
    tris.push([p_out, tip, a_out]);
    tris.push([a_out, tip, a_in]);
    tris.push([a_in, tip, p_in]);
    (pts, tris)
}

/// Outline and triangles of a diagonal cross: arms reach `len` from the centre, `h` half wide.
fn cross_shape(c: Pos2, len: f32, h: f32) -> (Vec<Pos2>, Vec<[u32; 3]>) {
    let (l, t) = (len, h);
    let local = [
        (l, -t),
        (l, t),
        (t, t),
        (t, l),
        (-t, l),
        (-t, t),
        (-l, t),
        (-l, -t),
        (-t, -t),
        (-t, -l),
        (t, -l),
        (t, -t),
    ];
    let (s, k) = (
        std::f32::consts::FRAC_1_SQRT_2,
        std::f32::consts::FRAC_1_SQRT_2,
    );
    let pts = local
        .iter()
        .map(|&(x, y)| c + vec2(x * k - y * s, x * s + y * k))
        .collect();
    let tris = vec![
        [2, 5, 8],
        [2, 8, 11],
        [11, 0, 1],
        [11, 1, 2],
        [2, 3, 4],
        [2, 4, 5],
        [5, 6, 7],
        [5, 7, 8],
        [8, 9, 10],
        [8, 10, 11],
    ];
    (pts, tris)
}

#[cfg(test)]
mod render {
    use super::*;

    /// Development aid: the empty-cell symbols, large, on a table green.
    /// `XMSOL_RENDER_DIR=dir cargo test -p xmsol-app --lib cell_symbols -- --ignored`
    #[test]
    #[ignore = "development aid: writes a PNG"]
    fn cell_symbols() {
        let dir = std::env::var("XMSOL_RENDER_DIR").expect("set XMSOL_RENDER_DIR");
        let mut h = egui_kittest::Harness::builder()
            .with_size(vec2(760.0, 330.0))
            .with_render_cursor(false)
            .build_ui(|ui| {
                let p = ui.painter();
                p.rect_filled(ui.max_rect(), 0.0, Color32::from_rgb(0x1a, 0x6e, 0x2a));
                let kinds = [CellKind::Redeal, CellKind::Blocked, CellKind::Empty];
                for (i, k) in kinds.into_iter().enumerate() {
                    for (j, col) in [
                        Color32::from_rgba_unmultiplied(0, 0, 0, 80),
                        Color32::from_rgba_unmultiplied(255, 255, 255, 90),
                    ]
                    .into_iter()
                    .enumerate()
                    {
                        let r = Rect::from_min_size(
                            pos2(20.0 + (i * 2 + j) as f32 * 120.0, 20.0),
                            vec2(105.0, 145.0),
                        );
                        draw_cell(p, r, k, col, 8.0);
                        let small = Rect::from_min_size(
                            r.left_bottom() + vec2(0.0, 20.0),
                            vec2(71.0, 96.0),
                        );
                        draw_cell(p, small, k, col, 5.0);
                    }
                }
            });
        h.run();
        h.render()
            .unwrap()
            .save(format!("{dir}/cell-symbols.png"))
            .unwrap();
    }

    /// Lay out faces with real egui fonts at `ppp` pixels per point.
    fn with_fonts(ppp: f32, f: impl FnOnce(&Measure)) {
        let ctx = egui::Context::default();
        let mut raw = egui::RawInput::default();
        if let Some(v) = raw.viewports.get_mut(&raw.viewport_id) {
            v.native_pixels_per_point = Some(ppp);
        }
        let mut f = Some(f);
        let mut out = ctx.run_ui(raw, |ui| {
            if let Some(f) = f.take() {
                f(&measure_with(ui.painter()));
            }
        });
        out.textures_delta.clear();
    }

    #[test]
    fn face_parts_never_overlap() {
        for ppp in [1.0, 1.5, 2.1875] {
            with_fonts(ppp, |measure| {
                for wi in 0..=26 {
                    let w = 40.0 + wi as f32 * 10.0;
                    for aspect in [0.55, 0.64, 71.0 / 96.0, 0.8, 0.9] {
                        let rect = Rect::from_min_size(pos2(13.0, 7.0), vec2(w, w / aspect));
                        for rank in 1..=13 {
                            check_face(rect, rank, measure);
                        }
                    }
                }
            });
        }
    }

    fn check_face(rect: Rect, rank: u8, measure: &Measure) {
        let lay = face_layout(rect, rank, measure);
        let what = format!("rank {rank} in {:?}", rect.size());
        let index = lay.index_boxes(rect);
        let pips: Vec<Rect> = lay.pips.iter().map(|&(c, s, _)| suit_box(c, s)).collect();
        let inside = rect.shrink(1.0);
        for b in index.iter().chain(&pips) {
            assert!(inside.contains_rect(*b), "{what}: {b:?} leaves the card");
        }
        // the two halves of each index sit side by side, clear of each other
        assert!(
            apart(&index[..2], 1.0),
            "{what}: corner rank touches its suit"
        );
        assert!(
            apart(&index[2..], 1.0),
            "{what}: corner rank touches its suit"
        );
        let mut body = pips.clone();
        if let Some(c) = &lay.court {
            for b in &index {
                assert!(
                    !b.expand(1.0).intersects(c.panel),
                    "{what}: corner index {b:?} touches the frame {:?}",
                    c.panel
                );
            }
            let within = c.panel.shrink(c.stroke + 1.0);
            body.push(c.letter_ink);
            for b in &body {
                assert!(within.contains_rect(*b), "{what}: {b:?} touches the frame");
            }
            assert!(apart(&body, 1.0), "{what}: letter touches a frame suit");
        } else {
            assert!(apart(&body, 1.0), "{what}: pips touch each other");
            for b in &body {
                for i in &index {
                    assert!(
                        !b.expand(1.0).intersects(*i),
                        "{what}: pip {b:?} touches corner index {i:?}"
                    );
                }
            }
        }
    }

    /// Development aid: every face of the vector deck.
    /// `XMSOL_RENDER_DIR=dir cargo test -p xmsol-app --lib vector_deck -- --ignored`
    #[test]
    #[ignore = "development aid: writes a PNG"]
    fn vector_deck() {
        let dir = std::env::var("XMSOL_RENDER_DIR").expect("set XMSOL_RENDER_DIR");
        let style = VectorStyle::defaults(false);
        let (cw, ch) = (105.0, 142.0);
        let mut h = egui_kittest::Harness::builder()
            .with_size(vec2(
                20.0 + 13.0 * (cw + 8.0),
                20.0 + 4.0 * (ch + 10.0) + 110.0,
            ))
            .with_render_cursor(false)
            .build_ui(move |ui| {
                let p = ui.painter();
                p.rect_filled(ui.max_rect(), 0.0, Color32::from_rgb(0x1a, 0x6e, 0x2a));
                let suits = [Suit::Spade, Suit::Heart, Suit::Diamond, Suit::Club];
                for (j, suit) in suits.into_iter().enumerate() {
                    for rank in 1..=13u8 {
                        let r = Rect::from_min_size(
                            pos2(
                                10.0 + (rank - 1) as f32 * (cw + 8.0),
                                10.0 + j as f32 * (ch + 10.0),
                            ),
                            vec2(cw, ch),
                        );
                        draw_face(p, r, CardFace { rank, suit }, &style, 6.0);
                    }
                }
                // small cards
                for rank in 1..=13u8 {
                    let r = Rect::from_min_size(
                        pos2(10.0 + (rank - 1) as f32 * 76.0, 20.0 + 4.0 * (ch + 10.0)),
                        vec2(71.0, 96.0),
                    );
                    draw_face(
                        p,
                        r,
                        CardFace {
                            rank,
                            suit: Suit::Heart,
                        },
                        &style,
                        4.0,
                    );
                }
            });
        h.run();
        h.render()
            .unwrap()
            .save(format!("{dir}/vector-deck.png"))
            .unwrap();
    }
}
