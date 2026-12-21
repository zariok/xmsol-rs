//! Folding models for more paper shapes than the butterfly: a crane and a paper plane. Pure
//! geometry on the crease maths of [`super::origami`], plus drawing a folded card.
//!
//! Both are described for the left half of the card; the right half is its mirror image. Card
//! coordinates as in `origami`: `u` right, `v` down, `z` toward the viewer; both fly with the
//! top of the card ahead.
//!
//! ```text
//!  crane (left half)              plane (left half): every crease runs through the nose
//!  +------------+-head            +---------------+ nose
//!  | front flap | neck            | A    _,-' ,'/||
//!  |`-.         |                 | _,-'  B ,' / ||   1. the corner (A, B) folds onto the
//!  |   `-.______|                 |'      ,'  /  ||      face along the 45 degree line
//!  | wing       | body            |     ,'   /   ||   2. the edge (B, C) once more
//!  |  __.-------|                 |   ,' C  /    ||   3. the keel folds up and the wings
//!  |-' rear flap| tail            | ,'     /  D  ||      back down
//!  |  (pleated) |                 |'      /   | keel
//!  +------------+-                +------+----+--+
//! ```

use std::f32::consts::PI;

use egui::epaint::Vertex;
use egui::{Color32, Mesh, pos2};

use super::PaintEnv;
use super::origami::{FLAT, V3, add, cross, dot, flat, fold, normalize, scale, sub};
use super::scene::{Pose, Props, View, point, smooth};
use super::soft_shadow::SoftShadow;

/// A triangle of the card and the part it belongs to.
pub type Tri = (u8, [[f32; 2]; 3]);

/// A shape a card can be folded into.
pub trait Folding {
    /// Panels as `(part, polygon)`, left half and middle; `part` below [`MIDDLE`] is mirrored.
    fn panels(&self) -> Vec<(u8, Vec<[f32; 2]>)>;
    /// Where a point of the left half of `part` lies.
    fn place(&self, part: u8, uv: [f32; 2], size: [f32; 2]) -> V3;
    /// Drawing order of the parts seen from above (`true`) or below.
    fn layer(&self, part: u8, above: bool) -> i8 {
        let l = part_of(part) as i8;
        if above { l } else { -l }
    }
}

/// Parts from here on are in the middle of the card and have no mirror image.
pub const MIDDLE: u8 = 0x40;
const RIGHT: u8 = 0x80;

fn part_of(part: u8) -> u8 {
    part & !RIGHT
}

/// `0..1` across `[a, b]` of `f`, eased.
fn span(f: f32, a: f32, b: f32) -> f32 {
    smooth((f - a) / (b - a))
}

/// All triangles of the card, both halves, small enough for affine textures.
pub fn triangles(f: &dyn Folding) -> Vec<Tri> {
    let mid = |a: [f32; 2], b: [f32; 2]| [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
    let mut out = Vec::new();
    let mut fan = |part: u8, uv: &[[f32; 2]]| {
        for i in 1..uv.len() - 1 {
            let (a, b, c) = (uv[0], uv[i], uv[i + 1]);
            let (ab, bc, ca) = (mid(a, b), mid(b, c), mid(c, a));
            for t in [[a, ab, ca], [ab, b, bc], [ca, bc, c], [ab, bc, ca]] {
                out.push((part, t));
            }
        }
    };
    for (part, uv) in f.panels() {
        fan(part, &uv);
        if part < MIDDLE {
            let m: Vec<[f32; 2]> = uv.iter().rev().map(|&[u, v]| [1.0 - u, v]).collect();
            fan(part | RIGHT, &m);
        }
    }
    out
}

/// Where a point of any part lies.
pub fn placed(f: &dyn Folding, part: u8, uv: [f32; 2], size: [f32; 2]) -> V3 {
    if part & RIGHT != 0 {
        let p = f.place(part_of(part), [1.0 - uv[0], uv[1]], size);
        [-p[0], p[1], p[2]]
    } else {
        f.place(part, uv, size)
    }
}

// ---- crane -----------------------------------------------------------------------------------

/// Half the width of the crane's body strip.
const BODY: f32 = 0.09;
const EDGE: f32 = 0.5 - BODY;
/// Front and rear edges of the wing: at the body, and at the tip.
const FRONT: (f32, f32) = (0.33, 0.24);
const REAR: (f32, f32) = (0.68, 0.46);
/// The rear flap is pleated half way.
const PLEAT: (f32, f32) = (0.84, 0.73);
const HEAD_V: f32 = 0.09;

pub const WING: u8 = 3;
const FRONT_FLAP: u8 = 2;
const REAR_FLAP: u8 = 1;
const REAR_TIP: u8 = 0;
const TRUNK: u8 = MIDDLE;
const TAIL: u8 = MIDDLE + 1;
const NECK: u8 = MIDDLE + 2;
const HEAD: u8 = MIDDLE + 3;

/// The crane, `f` folded (0 is the flat card), its wings raised by `wing` radians.
#[derive(Clone, Copy, Debug, Default)]
pub struct Crane {
    pub f: f32,
    pub wing: f32,
}

impl Folding for Crane {
    fn panels(&self) -> Vec<(u8, Vec<[f32; 2]>)> {
        let (l, r) = (EDGE, 1.0 - EDGE);
        let strip = |a: f32, b: f32| vec![[l, a], [r, a], [r, b], [l, b]];
        vec![
            (
                FRONT_FLAP,
                vec![[0.0, 0.0], [l, 0.0], [l, FRONT.0], [0.0, FRONT.1]],
            ),
            (
                WING,
                vec![[0.0, FRONT.1], [l, FRONT.0], [l, REAR.0], [0.0, REAR.1]],
            ),
            (
                REAR_FLAP,
                vec![[0.0, REAR.1], [l, REAR.0], [l, PLEAT.0], [0.0, PLEAT.1]],
            ),
            (
                REAR_TIP,
                vec![[0.0, PLEAT.1], [l, PLEAT.0], [l, 1.0], [0.0, 1.0]],
            ),
            (HEAD, strip(0.0, HEAD_V)),
            (NECK, strip(HEAD_V, FRONT.0)),
            (TRUNK, strip(FRONT.0, REAR.0)),
            (TAIL, strip(REAR.0, 1.0)),
        ]
    }

    fn place(&self, part: u8, uv: [f32; 2], size: [f32; 2]) -> V3 {
        let mut p = flat(uv, size);
        let k = self.f;
        // the flaps go behind the wing, so they fold away from the viewer
        match part {
            FRONT_FLAP => {
                let a = -FLAT * span(k, 0.0, 0.35);
                p = fold(p, [0.0, FRONT.1], [EDGE, FRONT.0], [0.0, 0.0], a, size);
            }
            REAR_FLAP | REAR_TIP => {
                if part == REAR_TIP {
                    let a = -FLAT * span(k, 0.1, 0.4);
                    p = fold(p, [0.0, PLEAT.1], [EDGE, PLEAT.0], [0.0, 1.0], a, size);
                }
                let a = -FLAT * span(k, 0.35, 0.65);
                p = fold(p, [0.0, REAR.1], [EDGE, REAR.0], [0.0, 1.0], a, size);
            }
            NECK | HEAD => {
                if part == HEAD {
                    // the head bends down again
                    let a = -1.5 * span(k, 0.8, 1.0);
                    p = fold(p, [0.0, HEAD_V], [1.0, HEAD_V], [0.5, 0.0], a, size);
                }
                let a = 0.65 * span(k, 0.65, 0.95);
                p = fold(p, [0.0, FRONT.0], [1.0, FRONT.0], [0.5, 0.0], a, size);
            }
            TAIL => {
                let a = 0.5 * span(k, 0.65, 0.95);
                p = fold(p, [0.0, REAR.0], [1.0, REAR.0], [0.5, 1.0], a, size);
            }
            _ => {}
        }
        if part < MIDDLE {
            p = fold(p, [EDGE, 0.0], [EDGE, 1.0], [0.0, 0.0], self.wing, size);
        }
        p
    }
}

// ---- plane -----------------------------------------------------------------------------------

/// The plane's creases all run through the nose. Angles from the middle line, in degrees: the
/// wing crease; the second fold; the first fold.
const KEEL: f32 = 8.0;
const SECOND: f32 = 22.5;
const FIRST: f32 = 45.0;

// The sectors between the creases, from the middle outward. Folding the corner over (first
// fold) and then the edge once more (second fold) lays all of them over the innermost two.
const D_KEEL: u8 = 0;
const D_WING: u8 = 1;
const C_WING: u8 = 2;
const C_KEEL: u8 = 3;
const B_KEEL: u8 = 4;
const B_WING: u8 = 5;
const A_WING: u8 = 6;
const A_KEEL: u8 = 7;
const SECTORS: [f32; 9] = [
    0.0,
    KEEL,
    SECOND,
    FIRST - KEEL,
    FIRST,
    FIRST + KEEL,
    90.0 - SECOND,
    90.0 - KEEL,
    90.0,
];
const NOSE: [f32; 2] = [0.5, 0.0];

/// The paper plane (a dart), `f` folded. `aspect` is the card's width divided by its height.
#[derive(Clone, Copy, Debug)]
pub struct Plane {
    pub f: f32,
    pub aspect: f32,
}

impl Plane {
    /// Where the ray at `deg` from the middle line leaves the left half of the card.
    fn ray(&self, deg: f32) -> [f32; 2] {
        let (s, c) = deg.to_radians().sin_cos();
        // in card widths
        let h = 1.0 / self.aspect;
        let k = (0.5 / s.max(1e-6)).min(h / c.max(1e-6));
        [0.5 - s * k, c * k / h]
    }

    fn folds(&self) -> (f32, f32) {
        (PI * span(self.f, 0.0, 0.35), PI * span(self.f, 0.35, 0.65))
    }
}

impl Folding for Plane {
    fn panels(&self) -> Vec<(u8, Vec<[f32; 2]>)> {
        (0..8u8)
            .map(|k| {
                let (a, b) = (
                    self.ray(SECTORS[k as usize]),
                    self.ray(SECTORS[k as usize + 1]),
                );
                let mut poly = vec![NOSE, a];
                // round the corner of the card
                if a[0] > 1e-4 && b[0] <= 1e-4 && a[1] > 0.99 {
                    poly.push([0.0, 1.0]);
                }
                poly.push(b);
                (k, poly)
            })
            .collect()
    }

    fn place(&self, part: u8, uv: [f32; 2], size: [f32; 2]) -> V3 {
        let mut p = flat(uv, size);
        let (first, second) = self.folds();
        let outer = [0.0, 0.0];
        if part >= B_KEEL {
            p = fold(p, NOSE, self.ray(FIRST), outer, first, size);
        }
        if matches!(part, C_WING | C_KEEL | B_WING | B_KEEL) {
            p = fold(p, NOSE, self.ray(SECOND), outer, second, size);
        }
        // the middle folds up, and the wings back down until they are level
        let up = 1.35 * span(self.f, 0.65, 0.9);
        let out = -1.3 * span(self.f, 0.72, 1.0);
        if matches!(part, D_WING | C_WING | B_WING | A_WING) {
            p = fold(p, NOSE, self.ray(KEEL), outer, out, size);
        }
        p = fold(p, NOSE, [0.5, 1.0], outer, up, size);
        // turn about the wings, not the keel
        p[2] -= 0.5 * KEEL.to_radians().tan() * size[1] * up.sin();
        p
    }

    fn layer(&self, part: u8, above: bool) -> i8 {
        let turned = self.folds().1 > 1.6;
        let l = match part_of(part) {
            D_KEEL => 1,
            A_KEEL => 2,
            B_KEEL => 3,
            C_KEEL => {
                if turned {
                    4
                } else {
                    1
                }
            }
            D_WING => 5,
            A_WING => 6,
            B_WING => 7,
            _ => {
                if turned {
                    8
                } else {
                    5
                }
            }
        };
        if above { l } else { -l }
    }
}

// ---- drawing ---------------------------------------------------------------------------------

const LIGHT: V3 = [-0.35, -0.5, 0.79];
/// Darkest shadow (0 to 1).
const SHADOW: f32 = 0.42;

/// Start the shadows of a frame, as soft as suits the size of the folded cards.
pub fn begin_shadows(shadows: &mut SoftShadow, props: &Props) {
    let [w, h] = props.card();
    shadows.begin(props.canvas(), w.min(h) / 26.0);
}

/// Draw card `i` folded as `f` at `pose` (whose `y` axis points from nose to tail), and its
/// shadow `height` below it.
#[allow(clippy::too_many_arguments)]
pub fn draw(
    props: &Props,
    paper: &mut Mesh,
    shadows: &mut SoftShadow,
    env: &PaintEnv<'_>,
    view: &View,
    i: usize,
    f: &dyn Folding,
    tris: &[Tri],
    pose: &Pose,
) {
    let size = props.card();
    let atlas = props.atlas();
    let (face, back) = (atlas.cards[i], atlas.back);
    let above = view.dir(pose.normal())[2] > 0.0;
    let light = normalize(LIGHT);
    let height = pose.pos[2].max(0.0);
    let dark = SHADOW / (1.0 + height / (3.0 * size[1]));
    let mut out: Vec<(i8, f32, [Vertex; 3])> = Vec::with_capacity(tris.len());
    for &(part, uv) in tris {
        let w = uv.map(|t| {
            let p = placed(f, part, t, size);
            add(pose.pos, pose.rot.apply(scale(p, pose.scale)))
        });
        let s = w.map(|p| view.project(p));
        let area = |p: [[f32; 2]; 3]| {
            (p[1][0] - p[0][0]) * (p[2][1] - p[0][1]) - (p[1][1] - p[0][1]) * (p[2][0] - p[0][0])
        };
        let facing = (area(s) > 0.0) == (area(uv) > 0.0);
        let n = view.dir(normalize(cross(sub(w[1], w[0]), sub(w[2], w[0]))));
        let g = ((0.6 + 0.4 * dot(n, light).abs()) * 255.0) as u8;
        let verts = std::array::from_fn(|k| {
            let [u, v] = uv[k];
            let (r, u) = if facing { (face, u) } else { (back, 1.0 - u) };
            Vertex {
                pos: point(env, s[k]),
                uv: pos2(r.min.x + u * r.width(), r.min.y + v * r.height()),
                color: Color32::from_gray(g),
            }
        });
        let depth = w.iter().map(|p| view.depth(*p)).sum();
        out.push((f.layer(part, above), depth, verts));
        let on = w.map(|p| [p[0] + 0.35 * height, p[1] + 0.5 * height, 0.0]);
        shadows.triangle(on.map(|p| view.project(p)), dark);
    }
    out.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
    for (_, _, v) in out {
        let base = paper.vertices.len() as u32;
        paper.vertices.extend(v);
        paper.add_triangle(base, base + 1, base + 2);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: [f32; 2] = [100.0, 150.0];

    fn models(f: f32) -> Vec<Box<dyn Folding>> {
        vec![
            Box::new(Crane { f, wing: 0.4 * f }),
            Box::new(Plane {
                f,
                aspect: SIZE[0] / SIZE[1],
            }),
        ]
    }

    #[test]
    fn the_panels_cover_the_card_once() {
        for m in models(0.0) {
            let area: f32 = triangles(&*m)
                .iter()
                .map(|(_, p)| {
                    ((p[1][0] - p[0][0]) * (p[2][1] - p[0][1])
                        - (p[1][1] - p[0][1]) * (p[2][0] - p[0][0]))
                        .abs()
                        / 2.0
                })
                .sum();
            assert!((area - 1.0).abs() < 1e-3, "{area}");
        }
    }

    #[test]
    fn an_unfolded_card_is_flat() {
        for m in models(0.0) {
            for (part, uv) in triangles(&*m) {
                for t in uv {
                    let (p, q) = (placed(&*m, part, t, SIZE), flat(t, SIZE));
                    assert!(p.iter().zip(q).all(|(a, b)| (a - b).abs() < 1e-3));
                }
            }
        }
    }

    #[test]
    fn folding_keeps_the_size_of_every_piece() {
        let len = |a: V3, b: V3| dot(sub(a, b), sub(a, b)).sqrt();
        for k in 0..=20 {
            for m in models(k as f32 / 20.0) {
                for (part, uv) in triangles(&*m) {
                    let p = uv.map(|t| placed(&*m, part, t, SIZE));
                    let q = uv.map(|t| flat(t, SIZE));
                    for (a, b) in [(0, 1), (1, 2), (2, 0)] {
                        assert!((len(p[a], p[b]) - len(q[a], q[b])).abs() < 0.01);
                    }
                }
            }
        }
    }

    #[test]
    fn the_planes_creases_do_not_tear() {
        // points on a crease belong to the sectors on both sides
        for k in 0..=40 {
            let m = Plane {
                f: k as f32 / 40.0,
                aspect: SIZE[0] / SIZE[1],
            };
            for s in 0..7u8 {
                let end = m.ray(SECTORS[s as usize + 1]);
                let uv = [(NOSE[0] + end[0]) / 2.0, end[1] / 2.0];
                let (p, q) = (m.place(s, uv, SIZE), m.place(s + 1, uv, SIZE));
                let d = dot(sub(p, q), sub(p, q)).sqrt();
                assert!(d < 4.0, "sector {s} at {}: {d}", m.f);
            }
        }
    }

    #[test]
    fn the_planes_wings_end_up_level_over_the_keel() {
        let m = Plane {
            f: 1.0,
            aspect: SIZE[0] / SIZE[1],
        };
        let (tip, root, keel) = (
            m.place(D_WING, [0.0, 1.0], SIZE),
            m.place(D_WING, m.ray(KEEL), SIZE),
            m.place(D_KEEL, [0.5, 1.0], SIZE),
        );
        assert!((tip[2] - root[2]).abs() < 8.0, "{tip:?} {root:?}");
        assert!(keel[2] < root[2] - 12.0, "{keel:?}");
    }
}
