//! A small 3D stage for win animations: poses, a tilted camera, cards drawn as textured quads
//! with smooth edges, shadows on the table and additive lights.
//!
//! World coordinates are pixels: `x` right, `y` toward the player along the table, `z` up from
//! the table. With the camera straight above ([`View::top`]) that is the board itself, `z`
//! pointing at the viewer.

use egui::epaint::Vertex;
use egui::{Color32, Mesh, Painter, Rect, Shape, Stroke, TextureHandle, TextureOptions};
use egui::{Pos2, pos2, vec2};

use super::atlas::Atlas;
use super::card_bitmap::CardBitmap;
use super::origami::{V3, add, cross, dot, normalize, scale, sub};
use super::{PaintEnv, WinSetup};

/// Direction toward the light, in view coordinates.
const LIGHT: V3 = [-0.35, -0.45, 0.82];
/// Cards seen flatter than this (cosine) get a drawn outline as well.
const THIN: f32 = 0.3;
/// Every card is split into this many quads, so perspective looks right.
const GRID: (usize, usize) = (2, 3);
/// Darkest shadow (alpha).
const SHADOW: f32 = 46.0;

pub fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

pub fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

pub fn mix3(a: V3, b: V3, t: f32) -> V3 {
    [mix(a[0], b[0], t), mix(a[1], b[1], t), mix(a[2], b[2], t)]
}

/// A rotation (unit quaternion `w, x, y, z`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rot([f32; 4]);

impl Rot {
    pub const NONE: Rot = Rot([1.0, 0.0, 0.0, 0.0]);

    pub fn about(axis: V3, angle: f32) -> Rot {
        let a = normalize(axis);
        let (s, c) = (angle / 2.0).sin_cos();
        Rot([c, a[0] * s, a[1] * s, a[2] * s])
    }

    /// The rotation that turns the axes of a card (right, down) to `x` and, as near as
    /// possible, `y`.
    pub fn from_axes(x: V3, y: V3) -> Rot {
        let x = normalize(x);
        let z = normalize(cross(x, y));
        let y = cross(z, x);
        // columns of the matrix are x, y, z
        let (m00, m11, m22) = (x[0], y[1], z[2]);
        let q = if m00 + m11 + m22 > 0.0 {
            let s = (1.0 + m00 + m11 + m22).sqrt() * 2.0;
            [
                s / 4.0,
                (y[2] - z[1]) / s,
                (z[0] - x[2]) / s,
                (x[1] - y[0]) / s,
            ]
        } else if m00 > m11 && m00 > m22 {
            let s = (1.0 + m00 - m11 - m22).max(1e-9).sqrt() * 2.0;
            [
                (y[2] - z[1]) / s,
                s / 4.0,
                (y[0] + x[1]) / s,
                (z[0] + x[2]) / s,
            ]
        } else if m11 > m22 {
            let s = (1.0 + m11 - m00 - m22).max(1e-9).sqrt() * 2.0;
            [
                (z[0] - x[2]) / s,
                (y[0] + x[1]) / s,
                s / 4.0,
                (z[1] + y[2]) / s,
            ]
        } else {
            let s = (1.0 + m22 - m00 - m11).max(1e-9).sqrt() * 2.0;
            [
                (x[1] - y[0]) / s,
                (z[0] + x[2]) / s,
                (z[1] + y[2]) / s,
                s / 4.0,
            ]
        };
        Rot(q).unit()
    }

    fn unit(self) -> Rot {
        let q = self.0;
        let l = q.iter().map(|v| v * v).sum::<f32>().sqrt();
        if l > 1e-9 {
            Rot(q.map(|v| v / l))
        } else {
            Rot::NONE
        }
    }

    /// `self` applied after `first`.
    pub fn after(self, first: Rot) -> Rot {
        let ([aw, ax, ay, az], [bw, bx, by, bz]) = (self.0, first.0);
        Rot([
            aw * bw - ax * bx - ay * by - az * bz,
            aw * bx + ax * bw + ay * bz - az * by,
            aw * by - ax * bz + ay * bw + az * bx,
            aw * bz + ax * by - ay * bx + az * bw,
        ])
        .unit()
    }

    pub fn apply(self, v: V3) -> V3 {
        let [w, x, y, z] = self.0;
        let u = [x, y, z];
        let t = scale(cross(u, v), 2.0);
        add(add(v, scale(t, w)), cross(u, t))
    }

    /// Turn from `self` to `to`, the short way.
    pub fn slerp(self, to: Rot, t: f32) -> Rot {
        let (a, mut b) = (self.0, to.0);
        let mut d: f32 = a.iter().zip(b).map(|(x, y)| x * y).sum();
        if d < 0.0 {
            b = b.map(|v| -v);
            d = -d;
        }
        let (ka, kb) = if d > 0.9995 {
            (1.0 - t, t)
        } else {
            let th = d.min(1.0).acos();
            (((1.0 - t) * th).sin() / th.sin(), (t * th).sin() / th.sin())
        };
        Rot(std::array::from_fn(|i| a[i] * ka + b[i] * kb)).unit()
    }
}

/// Where a card is: its centre, how it is turned, and its size relative to the board's cards.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub pos: V3,
    pub rot: Rot,
    pub scale: f32,
}

impl Pose {
    pub fn normal(&self) -> V3 {
        self.rot.apply([0.0, 0.0, 1.0])
    }

    pub fn blend(&self, to: &Pose, t: f32) -> Pose {
        Pose {
            pos: mix3(self.pos, to.pos, t),
            rot: self.rot.slerp(to.rot, t),
            scale: mix(self.scale, to.scale, t),
        }
    }

    /// Fly from `self` to `to`, rising by `lift` along `up` on the way.
    pub fn fly(&self, to: &Pose, t: f32, up: V3, lift: f32) -> Pose {
        let e = smooth(t);
        let mut p = self.blend(to, e);
        p.pos = add(p.pos, scale(up, lift * (e * std::f32::consts::PI).sin()));
        p
    }

    pub fn finite(&self) -> bool {
        self.pos.iter().chain(&self.rot.0).all(|v| v.is_finite()) && self.scale.is_finite()
    }
}

/// The camera: turned by `yaw` about the vertical, looking down at `tilt` (a quarter turn is
/// straight down). `origin` is the board pixel where the world origin appears.
#[derive(Clone, Copy, Debug)]
pub struct View {
    pub origin: [f32; 2],
    yaw: (f32, f32),
    tilt: (f32, f32),
    /// Distance of the eye from the origin, pixels.
    pub eye: f32,
}

impl View {
    pub fn new(origin: [f32; 2], yaw: f32, tilt: f32, eye: f32) -> View {
        View {
            origin,
            yaw: yaw.sin_cos(),
            tilt: tilt.sin_cos(),
            eye,
        }
    }

    /// Straight above the board; world `x`, `y` are board pixels.
    pub fn top(canvas: [f32; 2], eye: f32) -> View {
        View {
            origin: [canvas[0] / 2.0, canvas[1] / 2.0],
            yaw: (0.0, 1.0),
            tilt: (1.0, 0.0),
            eye,
        }
    }

    /// A direction in view coordinates: right, down, toward the viewer.
    pub fn dir(&self, v: V3) -> V3 {
        let (sy, cy) = self.yaw;
        let (se, ce) = self.tilt;
        let (x, y) = (v[0] * cy - v[1] * sy, v[0] * sy + v[1] * cy);
        [x, y * se - v[2] * ce, y * ce + v[2] * se]
    }

    /// The world direction of a view direction.
    pub fn undir(&self, v: V3) -> V3 {
        let (sy, cy) = self.yaw;
        let (se, ce) = self.tilt;
        let (y, z) = (v[1] * se + v[2] * ce, -v[1] * ce + v[2] * se);
        [v[0] * cy + y * sy, -v[0] * sy + y * cy, z]
    }

    /// How near the viewer a point is (larger is nearer).
    pub fn depth(&self, p: V3) -> f32 {
        self.dir(p)[2]
    }

    /// Board pixel of a world point.
    pub fn project(&self, p: V3) -> [f32; 2] {
        let v = self.dir(p);
        let k = self.eye / (self.eye - v[2].min(self.eye * 0.8));
        [self.origin[0] + v[0] * k, self.origin[1] + v[1] * k]
    }

    /// The pose of a card lying on the board, seen from this camera, with its centre at board
    /// pixel `at`.
    pub fn flat(&self, at: [f32; 2]) -> Pose {
        Pose {
            pos: self.undir([at[0] - self.origin[0], at[1] - self.origin[1], 0.0]),
            rot: Rot::from_axes(self.undir([1.0, 0.0, 0.0]), self.undir([0.0, 1.0, 0.0])),
            scale: 1.0,
        }
    }

    pub fn toward_viewer(&self) -> V3 {
        self.undir([0.0, 0.0, 1.0])
    }
}

/// Additive dots and streaks, drawn in one mesh.
pub struct Lights {
    mesh: Mesh,
    origin: Pos2,
    ppp: f32,
}

impl Lights {
    /// A soft light at `c`, `len` long along `dir` and `width` wide, of brightness `b`.
    pub fn streak(
        &mut self,
        c: [f32; 2],
        dir: [f32; 2],
        len: f32,
        width: f32,
        rgb: [u8; 3],
        b: f32,
    ) {
        let b = b.clamp(0.0, 1.0);
        if b <= 0.004 {
            return;
        }
        let [r, g, bl] = rgb.map(|v| (v as f32 * b) as u8);
        // premultiplied with zero alpha: adds light
        let color = Color32::from_rgba_premultiplied(r, g, bl, 0);
        let (hl, hw) = (len.max(width) / 2.0, width / 2.0);
        let base = self.mesh.vertices.len() as u32;
        for (u, v) in [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)] {
            let (a, s) = ((u * 2.0 - 1.0) * hl, (v * 2.0 - 1.0) * hw);
            let p = vec2(
                c[0] + dir[0] * a - dir[1] * s,
                c[1] + dir[1] * a + dir[0] * s,
            );
            self.mesh.vertices.push(Vertex {
                pos: self.origin + p / self.ppp,
                uv: pos2(u, v),
                color,
            });
        }
        self.mesh.add_triangle(base, base + 1, base + 2);
        self.mesh.add_triangle(base, base + 2, base + 3);
    }

    pub fn dot(&mut self, c: [f32; 2], size: f32, rgb: [u8; 3], b: f32) {
        self.streak(c, [1.0, 0.0], size, size, rgb, b);
    }

    pub fn paint(self, painter: &Painter) {
        painter.add(Shape::mesh(self.mesh));
    }
}

/// The cards of a win and their textures.
pub struct Props {
    pub setup: WinSetup,
    atlas: Option<Atlas>,
    glow: Option<TextureHandle>,
    tints: Vec<[f32; 3]>,
    back_tint: [f32; 3],
}

impl Props {
    pub fn new(setup: WinSetup) -> Props {
        Props {
            tints: setup.cards.iter().map(|c| tint(&c.bitmap)).collect(),
            back_tint: tint(&setup.back),
            setup,
            atlas: None,
            glow: None,
        }
    }

    pub fn len(&self) -> usize {
        self.setup.cards.len()
    }

    pub fn is_empty(&self) -> bool {
        self.setup.cards.is_empty()
    }

    pub fn canvas(&self) -> [f32; 2] {
        self.setup.canvas_px.map(|v| v as f32)
    }

    pub fn card(&self) -> [f32; 2] {
        self.setup.card_px.map(|v| v as f32)
    }

    /// Board pixel of the centre of card `i` on its pile.
    pub fn home(&self, i: usize) -> [f32; 2] {
        let [w, h] = self.card();
        let p = self.setup.cards[i].pos_px;
        [p[0] + w / 2.0, p[1] + h / 2.0]
    }

    /// Upload the textures when first needed.
    pub fn load(&mut self, env: &PaintEnv<'_>, name: &str) {
        if self.atlas.is_none() {
            self.atlas = Some(Atlas::build(env.ctx, &self.setup, name));
        }
    }

    pub fn atlas(&self) -> &Atlas {
        self.atlas.as_ref().expect("loaded before painting")
    }

    pub fn lights(&mut self, env: &PaintEnv<'_>) -> Lights {
        lights(&mut self.glow, env)
    }

    /// Draw card `i` at `pose`.
    pub fn draw(
        &self,
        out: &mut Vec<Shape>,
        env: &PaintEnv<'_>,
        view: &View,
        i: usize,
        pose: &Pose,
    ) {
        if pose.scale <= 0.01 {
            return;
        }
        let atlas = self.atlas();
        let [w, h] = self.card();
        let (ax, ay) = (
            pose.rot.apply([w * pose.scale, 0.0, 0.0]),
            pose.rot.apply([0.0, h * pose.scale, 0.0]),
        );
        let corner = |u: f32, v: f32| {
            view.project(add(pose.pos, add(scale(ax, u - 0.5), scale(ay, v - 0.5))))
        };
        let (a, b, d) = (corner(0.0, 0.0), corner(1.0, 0.0), corner(0.0, 1.0));
        let area = (b[0] - a[0]) * (d[1] - a[1]) - (b[1] - a[1]) * (d[0] - a[0]);
        let facing = area >= 0.0;
        let n = view.dir(pose.normal());
        let lit = dot(n, normalize(LIGHT)).abs();
        let shade = 0.66 + 0.34 * lit.min(1.0);
        let g = (shade * 255.0) as u8;
        let uv = if facing { atlas.cards[i] } else { atlas.back };
        let mut mesh = Mesh::with_texture(atlas.tex.id());
        // reach a little past the card into the clear border of the atlas: the texture filter
        // then smooths the edges
        let m = [1.2 / (w * pose.scale), 1.2 / (h * pose.scale)].map(|v| v.min(0.06));
        for j in 0..=GRID.1 {
            for k in 0..=GRID.0 {
                let u = -m[0] + (1.0 + 2.0 * m[0]) * k as f32 / GRID.0 as f32;
                let v = -m[1] + (1.0 + 2.0 * m[1]) * j as f32 / GRID.1 as f32;
                mesh.vertices.push(Vertex {
                    pos: point(env, corner(u, v)),
                    uv: pos2(
                        uv.min.x + if facing { u } else { 1.0 - u } * uv.width(),
                        uv.min.y + v * uv.height(),
                    ),
                    color: Color32::from_gray(g),
                });
            }
        }
        let row = GRID.0 as u32 + 1;
        for j in 0..GRID.1 as u32 {
            for k in 0..GRID.0 as u32 {
                let a = j * row + k;
                mesh.add_triangle(a, a + 1, a + row + 1);
                mesh.add_triangle(a, a + row + 1, a + row);
            }
        }
        out.push(Shape::mesh(mesh));
        // nearly edge-on: a smooth line in the card's own colour keeps it from breaking up
        if n[2].abs() < THIN {
            let t = if facing {
                self.tints[i]
            } else {
                self.back_tint
            };
            let [r, g, bl] = t.map(|v| (v * shade) as u8);
            let c = corner(1.0, 1.0);
            out.push(Shape::closed_line(
                [a, b, c, d].map(|p| point(env, p)).to_vec(),
                Stroke::new(1.0 / env.ppp, Color32::from_rgb(r, g, bl)),
            ));
        }
    }

    /// Add the shadow the card casts on the table (`z = 0`).
    pub fn shadow(&self, mesh: &mut Mesh, env: &PaintEnv<'_>, view: &View, pose: &Pose) {
        let [w, h] = self.card();
        let base = mesh.vertices.len() as u32;
        let fade = 1.0 / (1.0 + pose.pos[2].max(0.0) / (2.0 * h));
        let col = Color32::from_black_alpha((SHADOW * fade) as u8);
        // cut corners, or they would show past the round corners of the card
        let (cx, cy) = (0.5 - 0.09, 0.5 - 0.09 * w / h);
        for (u, v) in [
            (-cx, -0.5),
            (cx, -0.5),
            (0.5, -cy),
            (0.5, cy),
            (cx, 0.5),
            (-cx, 0.5),
            (-0.5, cy),
            (-0.5, -cy),
        ] {
            let p = add(
                pose.pos,
                pose.rot
                    .apply([u * w * pose.scale, v * h * pose.scale, 0.0]),
            );
            let z = p[2].max(0.0);
            let on = [p[0] + 0.3 * z, p[1] + 0.25 * z, 0.0];
            mesh.colored_vertex(point(env, view.project(on)), col);
        }
        for k in 1..7 {
            mesh.add_triangle(base, base + k, base + k + 1);
        }
    }
}

/// An empty set of lights; `glow` keeps their texture.
pub fn lights(glow: &mut Option<TextureHandle>, env: &PaintEnv<'_>) -> Lights {
    let tex = glow.get_or_insert_with(|| {
        env.ctx.load_texture(
            "xmsol-win-light",
            super::fireworks::glow_image(64),
            TextureOptions::LINEAR,
        )
    });
    Lights {
        mesh: Mesh::with_texture(tex.id()),
        origin: env.origin,
        ppp: env.ppp,
    }
}

pub fn point(env: &PaintEnv<'_>, p: [f32; 2]) -> Pos2 {
    env.origin + vec2(p[0], p[1]) / env.ppp
}

/// Darken the whole board to night (`k` from 0 to 1).
pub fn night(painter: &Painter, env: &PaintEnv<'_>, canvas: [f32; 2], k: f32) {
    if k > 0.0 {
        painter.rect_filled(
            Rect::from_min_size(env.origin, vec2(canvas[0], canvas[1]) / env.ppp),
            0.0,
            Color32::from_rgba_unmultiplied(4, 6, 22, (215.0 * k.min(1.0)) as u8),
        );
    }
}

/// Average colour of the opaque part of a card image.
pub fn tint(b: &CardBitmap) -> [f32; 3] {
    let (mut sum, mut n) = ([0.0f32; 3], 0.0f32);
    for p in b.image.pixels().iter().step_by(3) {
        if p.a() > 200 {
            for (s, v) in sum.iter_mut().zip([p.r(), p.g(), p.b()]) {
                *s += v as f32;
            }
            n += 1.0;
        }
    }
    if n == 0.0 {
        [230.0, 228.0, 220.0]
    } else {
        sum.map(|v| v / n)
    }
}

/// How far a card reaches up and down from its centre when posed at `rot`.
pub fn half_height(rot: Rot, card: [f32; 2]) -> f32 {
    rot.apply([card[0] / 2.0, 0.0, 0.0])[2].abs() + rot.apply([0.0, card[1] / 2.0, 0.0])[2].abs()
}

/// What the tests look at in an animation built on this stage.
pub trait Show: super::WinAnimation {
    fn poses(&self) -> Vec<Pose>;
    /// The time after which it has certainly ended.
    fn cap(&self) -> f32;
}

/// Distance between two points.
pub fn dist(a: V3, b: V3) -> f32 {
    let d = sub(a, b);
    dot(d, d).sqrt()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: V3, b: V3) -> bool {
        dist(a, b) < 1e-3
    }

    #[test]
    fn rotations_compose_and_turn_axes() {
        let q = std::f32::consts::FRAC_PI_2;
        let a = Rot::about([0.0, 0.0, 1.0], q);
        assert!(close(a.apply([1.0, 0.0, 0.0]), [0.0, 1.0, 0.0]));
        let b = Rot::about([1.0, 0.0, 0.0], q);
        let v = [0.3, -0.7, 0.2];
        assert!(close(b.after(a).apply(v), b.apply(a.apply(v))));
        assert!(close(a.slerp(b, 0.0).apply(v), a.apply(v)));
        assert!(close(a.slerp(b, 1.0).apply(v), b.apply(v)));
    }

    #[test]
    fn a_rotation_is_found_from_its_axes() {
        for i in 0..60 {
            let r = Rot::about(
                [(i as f32).sin(), (i as f32 * 1.7).cos(), 0.4],
                i as f32 * 0.37,
            );
            let (x, y) = (r.apply([1.0, 0.0, 0.0]), r.apply([0.0, 1.0, 0.0]));
            let back = Rot::from_axes(x, y);
            for v in [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]] {
                assert!(close(r.apply(v), back.apply(v)), "{i}");
            }
        }
    }

    #[test]
    fn a_flat_card_appears_where_it_lies() {
        for view in [
            View::top([800.0, 600.0], 900.0),
            View::new([400.0, 500.0], 0.5, 0.3, 4000.0),
        ] {
            let p = view.flat([120.0, 90.0]);
            let at = view.project(p.pos);
            assert!((at[0] - 120.0).abs() < 0.01 && (at[1] - 90.0).abs() < 0.01);
            // facing the viewer
            assert!(view.dir(p.normal())[2] > 0.999);
        }
    }
}
