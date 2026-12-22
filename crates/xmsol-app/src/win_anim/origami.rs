//! The paper model of the origami butterfly: a card divided into panels along creases, and
//! where every point of the card ends up for a set of fold angles. Pure geometry, no drawing.
//!
//! The card is folded like this (left half shown; the right half is its mirror image):
//!
//! ```text
//!  A--------P1.         |      A   outer top corner: the forewing tip
//!  |  fore-    `.  head |      P1-P2   head crease: the inner top corner folds over (head notch)
//!  |  wing       P2     |      H-E     wing crease: the hindwing tucks behind the forewing
//!  |              |     | b    body edge (x = C): the wing hinge, the wings flap about it
//!  E.             |     | o
//!  | ``--..___    H     | d    B1-B2   hem crease: the outer bottom corner folds over
//!  |  hind-       |     | y    T1-T2   tail crease: the inner bottom corner folds over
//!  B2  wing       T1    |
//!  |`.           /      |
//!  +--B1-------T2-------|
//! ```
//!
//! Flaps fold onto the face side (`+z`, toward the viewer), so they show the card back, like
//! real origami shows the other side of the paper. Coordinates: card pixels, origin at the
//! card centre, `x` right, `y` down, `z` toward the viewer.

pub type V3 = [f32; 3];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Side {
    Left,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Part {
    Body,
    Forewing,
    Hindwing,
    HeadFlap,
    TailFlap,
    HemFlap,
}

/// A panel: one part on one side (the body has no side).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PanelId {
    pub part: Part,
    pub side: Option<Side>,
}

/// A flat piece of the card between creases: a convex polygon in card UV (`u` right, `v` down,
/// both `0..=1`).
#[derive(Clone, Debug)]
pub struct Panel {
    pub id: PanelId,
    pub uv: Vec<[f32; 2]>,
}

/// Fold angles in radians. Positive lifts toward the viewer; `hind` is negative to tuck the
/// hindwings behind.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Folds {
    /// Both wings about the body edges (the wing beat).
    pub wing: f32,
    pub hind: f32,
    pub head: f32,
    pub tail: f32,
    pub hem: f32,
}

/// Half the body width, as a fraction of the card width.
pub const BODY_HALF: f32 = 0.07;
/// `u` of the left body edge.
pub const C: f32 = 0.5 - BODY_HALF;

// Left-half crease points in card UV.
const A: [f32; 2] = [0.0, 0.0];
const P1: [f32; 2] = [C - 0.24, 0.0];
const HEAD_CORNER: [f32; 2] = [C, 0.0];
const P2: [f32; 2] = [C, 0.24];
const H: [f32; 2] = [C, 0.52];
const E: [f32; 2] = [0.0, 0.60];
const T1: [f32; 2] = [C, 0.80];
const TAIL_CORNER: [f32; 2] = [C, 1.0];
const T2: [f32; 2] = [C - 0.15, 1.0];
const B1: [f32; 2] = [0.20, 1.0];
const HEM_CORNER: [f32; 2] = [0.0, 1.0];
const B2: [f32; 2] = [0.0, 0.72];

/// A flap folded flat lies this close to (not exactly on) the panel under it.
pub const FLAT: f32 = 178.0 * std::f32::consts::PI / 180.0;

/// All panels of the card.
pub fn panels() -> Vec<Panel> {
    let mut out = vec![Panel {
        id: PanelId {
            part: Part::Body,
            side: None,
        },
        uv: vec![[C, 0.0], [1.0 - C, 0.0], [1.0 - C, 1.0], [C, 1.0]],
    }];
    let left: [(Part, Vec<[f32; 2]>); 5] = [
        (Part::Forewing, vec![A, P1, P2, H, E]),
        (Part::Hindwing, vec![E, H, T1, T2, B1, B2]),
        (Part::HeadFlap, vec![P1, HEAD_CORNER, P2]),
        (Part::TailFlap, vec![T1, TAIL_CORNER, T2]),
        (Part::HemFlap, vec![B1, HEM_CORNER, B2]),
    ];
    for side in [Side::Left, Side::Right] {
        for (part, uv) in &left {
            let uv = match side {
                Side::Left => uv.clone(),
                // mirrored, and reversed so the winding stays the same
                Side::Right => uv.iter().rev().map(|&[u, v]| [1.0 - u, v]).collect(),
            };
            out.push(Panel {
                id: PanelId {
                    part: *part,
                    side: Some(side),
                },
                uv,
            });
        }
    }
    out
}

/// The creases, as `(panel a, panel b, end 1, end 2)` in card UV: points on them belong to both
/// panels and must land on the same spot (the paper does not tear).
pub fn creases() -> Vec<(PanelId, PanelId, [f32; 2], [f32; 2])> {
    let body = PanelId {
        part: Part::Body,
        side: None,
    };
    let mut out = Vec::new();
    for side in [Side::Left, Side::Right] {
        let id = |part| PanelId {
            part,
            side: Some(side),
        };
        let m = |p: [f32; 2]| match side {
            Side::Left => p,
            Side::Right => [1.0 - p[0], p[1]],
        };
        out.push((body, id(Part::Forewing), m(P2), m(H)));
        out.push((id(Part::Forewing), id(Part::Hindwing), m(E), m(H)));
        out.push((id(Part::Forewing), id(Part::HeadFlap), m(P1), m(P2)));
        out.push((id(Part::Hindwing), id(Part::TailFlap), m(T1), m(T2)));
        out.push((id(Part::Hindwing), id(Part::HemFlap), m(B1), m(B2)));
    }
    out
}

pub(super) fn flat(uv: [f32; 2], size: [f32; 2]) -> V3 {
    [(uv[0] - 0.5) * size[0], (uv[1] - 0.5) * size[1], 0.0]
}

pub fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

pub fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

pub fn scale(a: V3, s: f32) -> V3 {
    [a[0] * s, a[1] * s, a[2] * s]
}

pub fn cross(a: V3, b: V3) -> V3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

pub fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub fn normalize(a: V3) -> V3 {
    let l = dot(a, a).sqrt();
    if l > 0.0 { scale(a, 1.0 / l) } else { a }
}

/// Rotate `p` by `angle` about the crease from `a` to `b` (flat card positions), turned so that
/// a positive angle lifts the side of the crease where `side` lies toward the viewer.
pub(super) fn fold(
    p: V3,
    a: [f32; 2],
    b: [f32; 2],
    side: [f32; 2],
    angle: f32,
    size: [f32; 2],
) -> V3 {
    if angle == 0.0 {
        return p;
    }
    let (a, b, s) = (flat(a, size), flat(b, size), flat(side, size));
    let mut k = normalize(sub(b, a));
    if cross(k, sub(s, a))[2] < 0.0 {
        k = scale(k, -1.0);
    }
    // Rodrigues' rotation about the axis through `a`
    let v = sub(p, a);
    let (sin, cos) = angle.sin_cos();
    let r = add(
        add(scale(v, cos), scale(cross(k, v), sin)),
        scale(k, dot(k, v) * (1.0 - cos)),
    );
    add(a, r)
}

/// Where the card point `uv` of panel `id` lies for `folds`, on a card of `size` pixels.
pub fn place(id: PanelId, uv: [f32; 2], folds: &Folds, size: [f32; 2]) -> V3 {
    let Some(side) = id.side else {
        return flat(uv, size);
    };
    // work on the left half; the right half is its mirror image
    let uv = match side {
        Side::Left => uv,
        Side::Right => [1.0 - uv[0], uv[1]],
    };
    let mut p = flat(uv, size);
    p = match id.part {
        Part::HeadFlap => fold(p, P1, P2, HEAD_CORNER, folds.head, size),
        Part::TailFlap => fold(p, T1, T2, TAIL_CORNER, folds.tail, size),
        Part::HemFlap => fold(p, B1, B2, HEM_CORNER, folds.hem, size),
        _ => p,
    };
    if matches!(id.part, Part::Hindwing | Part::TailFlap | Part::HemFlap) {
        p = fold(p, E, H, B2, folds.hind, size);
    }
    if id.part != Part::Body {
        p = fold(p, [C, 0.0], [C, 1.0], A, folds.wing, size);
    }
    if side == Side::Right {
        p[0] = -p[0];
    }
    p
}

/// The direction the face side of panel `id` points for `folds` (`[0, 0, 1]` when flat).
pub fn normal(id: PanelId, folds: &Folds, size: [f32; 2]) -> V3 {
    let panel = panels().into_iter().find(|p| p.id == id).expect("panel");
    let q = |i: usize| place(id, panel.uv[i], folds, size);
    // every polygon winds so that this is `+z` on the flat card
    normalize(cross(sub(q(1), q(0)), sub(q(2), q(0))))
}

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// `0..1` across `[a, b]` of `f`, eased.
fn span(f: f32, a: f32, b: f32) -> f32 {
    smooth((f - a) / (b - a))
}

/// Resting wing angle once folded (the wings are slightly raised).
pub const WING_REST: f32 = 22.0 * std::f32::consts::PI / 180.0;
/// How far the hindwings tuck behind the forewings.
pub const HIND_TUCK: f32 = -50.0 * std::f32::consts::PI / 180.0;
/// How far the card closes like a book during the first fold.
const BOOK: f32 = 60.0 * std::f32::consts::PI / 180.0;

/// The folding sequence: `0` is the flat card, `1` the finished butterfly at rest. The card
/// first creases down the middle and half closes like a book, the corners fold over while it
/// is closed, then it opens again and the hindwings tuck in.
pub fn folds_at(f: f32) -> Folds {
    let close = span(f, 0.0, 0.25);
    let open = span(f, 0.55, 0.9);
    Folds {
        wing: BOOK * close * (1.0 - open) + WING_REST * open,
        hind: HIND_TUCK * span(f, 0.5, 0.85),
        head: FLAT * span(f, 0.12, 0.42),
        tail: FLAT * span(f, 0.2, 0.5),
        hem: FLAT * span(f, 0.26, 0.56),
    }
}

/// The folded butterfly with its wings at `wing` radians.
pub fn flying(wing: f32) -> Folds {
    Folds {
        wing,
        ..folds_at(1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: [f32; 2] = [100.0, 140.0];

    fn close(a: V3, b: V3) -> bool {
        a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-3)
    }

    #[test]
    fn flat_folds_leave_the_card_flat() {
        let f = folds_at(0.0);
        assert_eq!(f, Folds::default());
        for p in panels() {
            for &uv in &p.uv {
                assert!(
                    close(place(p.id, uv, &f, SIZE), flat(uv, SIZE)),
                    "{:?}",
                    p.id
                );
            }
        }
    }

    #[test]
    fn panels_cover_the_card_once() {
        // shoelace area of each panel; together they are the whole card
        let area: f32 = panels()
            .iter()
            .map(|p| {
                let n = p.uv.len();
                (0..n)
                    .map(|i| {
                        let (a, b) = (p.uv[i], p.uv[(i + 1) % n]);
                        a[0] * b[1] - b[0] * a[1]
                    })
                    .sum::<f32>()
                    .abs()
                    / 2.0
            })
            .sum();
        assert!((area - 1.0).abs() < 1e-4, "{area}");
    }

    #[test]
    fn creases_never_tear() {
        for i in 0..=40 {
            let mut folds = vec![folds_at(i as f32 / 40.0)];
            folds.push(flying(-0.6 + 0.05 * i as f32));
            for f in folds {
                for (a, b, p, q) in creases() {
                    for t in [0.0, 0.3, 0.5, 1.0] {
                        let uv = [p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t];
                        let (pa, pb) = (place(a, uv, &f, SIZE), place(b, uv, &f, SIZE));
                        assert!(close(pa, pb), "{a:?}/{b:?} at {uv:?}: {pa:?} vs {pb:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn the_two_halves_are_mirror_images() {
        let f = folds_at(0.7);
        for p in panels()
            .into_iter()
            .filter(|p| p.id.side == Some(Side::Left))
        {
            let right = PanelId {
                side: Some(Side::Right),
                ..p.id
            };
            for &uv in &p.uv {
                let l = place(p.id, uv, &f, SIZE);
                let r = place(right, [1.0 - uv[0], uv[1]], &f, SIZE);
                assert!(close(l, [-r[0], r[1], r[2]]));
            }
        }
    }

    #[test]
    fn flaps_end_up_on_the_face_side_showing_the_back() {
        let f = folds_at(1.0);
        for part in [Part::HeadFlap, Part::TailFlap, Part::HemFlap] {
            for side in [Side::Left, Side::Right] {
                let id = PanelId {
                    part,
                    side: Some(side),
                };
                let wing = PanelId {
                    part: if part == Part::HeadFlap {
                        Part::Forewing
                    } else {
                        Part::Hindwing
                    },
                    side: Some(side),
                };
                // turned over: its face points the opposite way to the wing it lies on
                assert!(dot(normal(id, &f, SIZE), normal(wing, &f, SIZE)) < -0.99);
            }
        }
    }

    #[test]
    fn wings_rise_toward_the_viewer_and_hindwings_tuck_behind() {
        let up = flying(0.5);
        for side in [Side::Left, Side::Right] {
            let fore = PanelId {
                part: Part::Forewing,
                side: Some(side),
            };
            let tip = match side {
                Side::Left => A,
                Side::Right => [1.0, 0.0],
            };
            assert!(place(fore, tip, &up, SIZE)[2] > 10.0);
            let hind = PanelId {
                part: Part::Hindwing,
                side: Some(side),
            };
            let corner = match side {
                Side::Left => B2,
                Side::Right => [1.0, B2[1]],
            };
            let flat_wings = flying(0.0);
            assert!(place(hind, corner, &flat_wings, SIZE)[2] < -1.0);
        }
    }

    #[test]
    fn the_sequence_closes_like_a_book_then_opens_to_rest() {
        assert!(folds_at(0.4).wing > 55f32.to_radians());
        assert!((folds_at(1.0).wing - WING_REST).abs() < 1e-6);
        assert!((folds_at(1.0).head - FLAT).abs() < 1e-6);
    }
}
