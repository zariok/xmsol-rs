//! Falling leaves: the cards let go of their piles one after another and drift down like
//! leaves. Each tips over as it falls and swings from side to side, tilting into each swing and
//! dropping fastest through the middle of it, until it lies flat among the others in a loose
//! pile across the whole bottom of the board. The pile stays behind the win prompt.
//!
//! The bottom of the board is a table seen from a little above, as in the house of cards. A
//! card is a flat 3D quad: tipped about its horizontal axis, spun about the vertical, turned in
//! the plane of the board and seen from that height with a little perspective. Its picture is
//! drawn from the card atlas, as a small grid of triangles so the perspective looks right.

use std::f32::consts::{FRAC_PI_2, TAU};

use egui::epaint::Vertex;
use egui::{Color32, Mesh, Painter, Shape, Stroke, pos2, vec2};

use super::atlas::Atlas;
use super::origami::{dot, normalize};
use super::{AnimState, PaintEnv, Rng, WinAnimInfo, WinAnimation, WinSetup};

pub const INFO: WinAnimInfo = WinAnimInfo {
    id: "leaves",
    name_key: "app-win-leaves",
    name: "Falling leaves",
    description_key: "app-win-leaves-desc",
    description: "the cards let go one by one and drift down like leaves, swinging from side to \
                  side, and settle into a loose pile across the bottom of the board",
    wins: 0,
    make,
};

fn make() -> Box<dyn WinAnimation> {
    Box::new(Leaves::default())
}

/// Seconds between two cards letting go, and the longest it takes them all to let go.
const RELEASE_GAP: f32 = 0.24;
const RELEASE_SPAN: f32 = 12.0;
/// Seconds a card takes to tip forward after letting go.
pub const TIP: f32 = 0.8;
/// How far a falling card is tipped forward (radians), and how much that rocks with its swing.
pub const PITCH: f32 = 0.95;
const PITCH_ROCK: f32 = 0.22;
/// How far a card swings each side, in card widths, and how long a full swing takes (s).
const SWAY_CW: (f32, f32) = (1.0, 1.8);
const SWING: (f32, f32) = (1.7, 2.6);
/// How far a card tilts into its swing (radians).
const TILT: (f32, f32) = (0.3, 0.55);
/// Average falling speed, as a share of the board height per second.
const FALL: (f32, f32) = (0.11, 0.16);
/// How far above the table the viewer looks from (radians): cards at rest show the sine of it.
const LEAN: f32 = 0.4;
/// Most a card at rest is off level, and turned in the plane of the board (radians).
const REST_ROCK: f32 = 0.1;
const REST_TURN: f32 = 0.04;
/// Share of the cards that land face up.
const FACE_UP: f32 = 0.65;
/// How fast a card spins about the vertical as it falls: a steady turn (rad/s) plus a part
/// that swings with its sway.
const SPIN: f32 = 1.4;
const SPIN_SWAY: (f32, f32) = (0.6, 1.8);
/// Seconds a landed card takes to settle into its resting pose.
const SETTLE: f32 = 0.45;
/// Seconds the finished heap is shown before the prompt.
pub const HOLD: f32 = 1.2;
/// The pile may reach this far up the board (share of its height).
pub const HEAP_MAX: f32 = 0.4;
/// Most of the board height the middles of the resting cards are spread over.
const BAND: f32 = 0.24;
/// How many cards lie on top of each other on average: when the band is not full, and most.
const LAYERS: (f32, f32) = (1.5, 2.2);
const MAX_SCALE: f32 = 0.95;
const MIN_SCALE: f32 = 0.35;
/// Viewer distance in card heights (perspective).
const EYE_CH: f32 = 6.0;
/// Direction toward the light.
const LIGHT: [f32; 3] = [-0.3, -0.62, 0.72];
/// Grid of triangles a card is drawn with.
const GRID: (usize, usize) = (3, 4);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Waiting,
    Falling,
    Settling,
    Landed,
}

pub struct Leaf {
    pub card: usize,
    /// Seconds from the start when it lets go.
    pub release: f32,
    pub stage: Stage,
    /// Centre on the board, in pixels.
    pub pos: [f32; 2],
    /// Tipped over (radians; 0 is flat on the board as dealt). Forward is positive and lands
    /// face down, backward is negative and lands face up.
    pub pitch: f32,
    /// Turned in the plane of the board (radians, clockwise).
    pub turn: f32,
    /// Spun about the vertical (radians; past a quarter turn the back shows).
    pub yaw: f32,
    /// When it landed, if it has.
    pub landed_at: Option<f32>,
    /// Where it let go, and where it will lie.
    from: [f32; 2],
    target: [f32; 2],
    side: f32,
    sway: f32,
    swing_rate: f32,
    phase: f32,
    tilt: f32,
    spin: f32,
    spin_sway: f32,
    fall: f32,
    rest_pitch: f32,
    rest_turn: f32,
    rest_pos: [f32; 2],
    /// Pose when it touched the heap, eased to the resting one.
    touch: ([f32; 2], f32, f32, f32),
    rest_yaw: f32,
}

#[derive(Default)]
pub struct Leaves {
    setup: Option<WinSetup>,
    leaves: Vec<Leaf>,
    /// Order the cards landed in (later ones lie on top).
    heap: Vec<usize>,
    scale: f32,
    /// Average colour of each card's face, and of the back (for the outlines of resting cards).
    face_tint: Vec<[f32; 3]>,
    back_tint: [f32; 3],
    time: f32,
    done_at: Option<f32>,
    state: Option<AnimState>,
    atlas: Option<Atlas>,
}

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// Card size for `n` cards: as large as [`MAX_SCALE`], smaller when they would lie too deep.
pub fn leaf_scale(n: usize, canvas: [f32; 2], card: [f32; 2]) -> f32 {
    let per = card[0] * card[1] * LEAN.sin() * n.max(1) as f32;
    (LAYERS.1 * BAND * canvas[0] * canvas[1] / per)
        .sqrt()
        .clamp(MIN_SCALE, MAX_SCALE)
}

impl Leaves {
    pub fn leaves(&self) -> &[Leaf] {
        &self.leaves
    }

    pub fn time(&self) -> f32 {
        self.time
    }

    pub fn scale(&self) -> f32 {
        self.scale
    }

    /// Highest point of the pile, in pixels from the top.
    pub fn heap_top(&self) -> f32 {
        let (canvas, card) = self.sizes();
        self.heap
            .iter()
            .map(|&i| {
                let l = &self.leaves[i];
                l.rest_pos[1] - Self::flat_extent(card, l.rest_yaw).1
            })
            .fold(canvas[1], f32::min)
    }

    /// The time after which the animation is ended regardless.
    pub fn cap(&self) -> f32 {
        let last = self.leaves.last().map_or(0.0, |l| l.release);
        last + 1.0 / FALL.0 + 6.0
    }

    fn sizes(&self) -> ([f32; 2], [f32; 2]) {
        let s = self.setup.as_ref().expect("started");
        (
            [s.canvas_px[0] as f32, s.canvas_px[1] as f32],
            [
                s.card_px[0] as f32 * self.scale,
                s.card_px[1] as f32 * self.scale,
            ],
        )
    }

    /// Half the width and height that a card lying on the table covers on the board.
    fn flat_extent(card: [f32; 2], yaw: f32) -> (f32, f32) {
        let (w, h) = (card[0] / 2.0, card[1] / 2.0);
        let (s, c) = (yaw.sin().abs(), yaw.cos().abs());
        (w * c + h * s, (w * s + h * c) * LEAN.sin())
    }

    fn step_leaves(&mut self, dt: f32) {
        let (canvas, card) = self.sizes();
        let t = self.time;
        for i in 0..self.leaves.len() {
            let l = &self.leaves[i];
            match l.stage {
                Stage::Waiting if t >= l.release => {
                    self.leaves[i].stage = Stage::Falling;
                }
                Stage::Settling => {
                    let k = smooth((t - l.landed_at.unwrap_or(t)) / SETTLE);
                    let (p0, pitch0, turn0, yaw0) = l.touch;
                    let (rp, rpitch, rturn) = (l.rest_pos, l.rest_pitch, l.rest_turn);
                    let l = &mut self.leaves[i];
                    l.pos = [p0[0] + (rp[0] - p0[0]) * k, p0[1] + (rp[1] - p0[1]) * k];
                    l.pitch = pitch0 + (rpitch - pitch0) * k;
                    l.turn = turn0 + (rturn - turn0) * k;
                    l.yaw = yaw0 + (l.rest_yaw - yaw0) * k;
                    if k >= 1.0 {
                        l.stage = Stage::Landed;
                    }
                    continue;
                }
                _ => {}
            }
            if self.leaves[i].stage != Stage::Falling {
                continue;
            }
            let l = &mut self.leaves[i];
            let age = t - l.release;
            l.phase += l.swing_rate * dt;
            let (s, c) = l.phase.sin_cos();
            // fastest through the middle of a swing, almost hanging at its ends
            let fall = l.fall * canvas[1] * (0.3 + 1.4 * c * c);
            // a gentle start as it lets go of its pile
            let start = smooth(age / TIP);
            l.pos[1] += fall * dt * (0.25 + 0.75 * start);
            // the swing grows in as it gets going and dies down near the table, while the card
            // drifts over to where it will lie
            let way = (l.pos[1] - l.from[1]) / (l.target[1] - l.from[1]).max(1.0);
            let centre = l.from[0] + (l.target[0] - l.from[0]) * smooth(way);
            let free = 1.0 - smooth((way - 0.7) / 0.3);
            let sway = l.sway * (0.25 + 0.75 * free);
            // a whole swing fits on the board, until the card nears its place
            let half = card[0] * 0.5 + l.sway.abs();
            let inside = centre.clamp(
                half.min(canvas[0] / 2.0),
                (canvas[0] - half).max(canvas[0] / 2.0),
            );
            let centre = centre + (inside - centre) * start * free;
            l.pos[0] = (centre + sway * s * start).clamp(0.0, canvas[0]);
            // tilted into the swing, tipped forward and rocking with it
            l.turn = l.tilt * c * start;
            // spinning about the vertical, faster and slower with the swing
            let spin = (l.spin + l.spin_sway * c) * start;
            l.yaw += spin * dt;
            l.pitch = l.side * (PITCH + PITCH_ROCK * (2.0 * l.phase).sin()) * start;
            if l.pos[1] >= l.target[1] {
                self.land(i, spin);
            }
        }
    }

    /// Card `i`, spinning at `spin`, has reached its place in the pile.
    fn land(&mut self, i: usize, spin: f32) {
        let (canvas, card) = self.sizes();
        let t = self.time;
        let l = &mut self.leaves[i];
        l.touch = (l.pos, l.pitch, l.turn, l.yaw);
        // the spin runs out
        l.rest_yaw = l.yaw + spin * SETTLE * 0.5;
        let (_, hh) = Self::flat_extent(card, l.rest_yaw);
        l.rest_pos = [l.pos[0], l.pos[1].min(canvas[1] - hh)];
        l.stage = Stage::Settling;
        l.landed_at = Some(t);
        self.heap.push(i);
    }
}

impl WinAnimation for Leaves {
    fn id(&self) -> &'static str {
        INFO.id
    }

    fn start(&mut self, setup: WinSetup) {
        let n = setup.cards.len();
        let canvas = [setup.canvas_px[0] as f32, setup.canvas_px[1] as f32];
        let full = [setup.card_px[0] as f32, setup.card_px[1] as f32];
        self.scale = leaf_scale(n, canvas, full);
        let card = [full[0] * self.scale, full[1] * self.scale];
        let gap = RELEASE_GAP.min(RELEASE_SPAN / n.max(1) as f32);
        let mut rng = Rng::new(u64::from(setup.seed) ^ 0x1eaf_5eed);
        // the pile: a band as wide as the board, and as deep as the cards can fill
        let low = card[1] * LEAN.sin() / 2.0;
        let area = n as f32 * card[0] * card[1] * LEAN.sin();
        let band = (area / (LAYERS.0 * canvas[0])).min(BAND * canvas[1]);
        let (u0, v0) = (rng.unit(), rng.unit());
        let mut leaves: Vec<Leaf> = setup
            .cards
            .iter()
            .enumerate()
            .map(|(i, c)| {
                // let go from where it lies, at its own size
                let pos = [c.pos_px[0] + full[0] / 2.0, c.pos_px[1] + full[1] / 2.0];
                // places spread evenly over the band however many have landed (the R2 sequence),
                // a little out of line
                let k = i as f32;
                let u = (u0 + k * 0.754_877_7).fract() + rng.range(-0.02, 0.02);
                let v = (v0 + k * 0.569_840_3).fract();
                let edge = card[0] * 0.3;
                let target = [
                    edge + (canvas[0] - 2.0 * edge) * u.clamp(0.0, 1.0),
                    canvas[1] - low - band * v,
                ];
                let side = if rng.unit() < FACE_UP { -1.0 } else { 1.0 };
                let sway = rng.range(SWAY_CW.0, SWAY_CW.1) * card[0];
                let tilt = rng.range(TILT.0, TILT.1);
                let dir = if rng.unit() < 0.5 { 1.0 } else { -1.0 };
                Leaf {
                    card: i,
                    release: gap * i as f32,
                    stage: Stage::Waiting,
                    pos,
                    pitch: 0.0,
                    turn: 0.0,
                    landed_at: None,
                    from: pos,
                    target,
                    side,
                    sway: sway * dir,
                    swing_rate: TAU / rng.range(SWING.0, SWING.1),
                    // start at the middle of a swing
                    phase: 0.0,
                    tilt: tilt * dir,
                    yaw: 0.0,
                    spin: rng.range(-SPIN, SPIN),
                    spin_sway: rng.range(SPIN_SWAY.0, SPIN_SWAY.1) * dir,
                    fall: rng.range(FALL.0, FALL.1),
                    rest_pitch: side * (FRAC_PI_2 + rng.range(-REST_ROCK, REST_ROCK)),
                    rest_turn: rng.range(-REST_TURN, REST_TURN),
                    rest_pos: pos,
                    touch: (pos, 0.0, 0.0, 0.0),
                    rest_yaw: 0.0,
                }
            })
            .collect();
        // a card that starts low on the board (a tableau) lets go above where it lies
        for l in &mut leaves {
            l.pos[1] = l.pos[1].min(canvas[1] * (1.0 - HEAP_MAX) - card[1]);
            l.from = l.pos;
        }
        self.face_tint = setup.cards.iter().map(|c| tint(&c.bitmap)).collect();
        self.back_tint = tint(&setup.back);
        self.leaves = leaves;
        self.heap.clear();
        self.setup = Some(setup);
        self.time = 0.0;
        self.done_at = None;
        self.state = Some(AnimState::Running);
        self.atlas = None;
    }

    fn step(&mut self, dt: f32) -> AnimState {
        if self.setup.is_none() || self.state == Some(AnimState::Finished) {
            return AnimState::Finished;
        }
        self.time += dt;
        self.step_leaves(dt);
        if self.done_at.is_none() && self.leaves.iter().all(|l| l.stage == Stage::Landed) {
            self.done_at = Some(self.time);
        }
        let held = self.done_at.is_some_and(|d| self.time >= d + HOLD);
        if held || self.time >= self.cap() {
            self.state = Some(AnimState::Finished);
        }
        self.state.unwrap_or(AnimState::Running)
    }

    fn launched(&self) -> usize {
        self.leaves
            .iter()
            .filter(|l| self.time >= l.release)
            .count()
    }

    fn paint(&mut self, painter: &Painter, env: &PaintEnv<'_>) {
        if self.setup.is_none() {
            return;
        }
        if self.atlas.is_none() {
            self.atlas = self
                .setup
                .as_ref()
                .map(|s| Atlas::build(env.ctx, s, "xmsol-win-leaves"));
        }
        let (Some(setup), Some(atlas)) = (&self.setup, &self.atlas) else {
            return;
        };
        let card = [
            setup.card_px[0] as f32 * self.scale,
            setup.card_px[1] as f32 * self.scale,
        ];
        let full = [setup.card_px[0] as f32, setup.card_px[1] as f32];
        let eye = EYE_CH * card[1];
        let to_pt = |p: [f32; 2]| env.origin + vec2(p[0], p[1]) / env.ppp;
        let mut mesh = Mesh::with_texture(atlas.tex.id());
        let mut shadows = Mesh::default();
        let shadow_slot = painter.add(Shape::Noop);

        // the heap first (in the order it grew), then the falling cards above it
        let falling = self
            .leaves
            .iter()
            .enumerate()
            .filter(|(_, l)| l.stage == Stage::Falling)
            .map(|(i, _)| i);
        let order: Vec<usize> = self.heap.iter().copied().chain(falling).collect();
        for i in order {
            let l = &self.leaves[i];
            // still at full size as it lets go, its own size once it is falling
            let grow = smooth((self.time - l.release) / TIP);
            let size = [
                full[0] + (card[0] - full[0]) * grow,
                full[1] + (card[1] - full[1]) * grow,
            ];
            let (sp, cp) = l.pitch.sin_cos();
            let (st, ct) = l.turn.sin_cos();
            let (sy, cy) = l.yaw.sin_cos();
            let (sl, cl) = (LEAN * grow).sin_cos();
            // a point of the card (u, v in 0..1) -> board pixels, with perspective
            let project = |u: f32, v: f32| -> [f32; 2] {
                let (x, y) = ((u - 0.5) * size[0], (v - 0.5) * size[1]);
                // tipped forward: the top comes towards the viewer
                let (y, z) = (y * cp, -y * sp);
                // spun about the vertical
                let (x, z) = (x * cy + z * sy, -x * sy + z * cy);
                let (x, y) = (x * ct - y * st, x * st + y * ct);
                // seen from above
                let (y, z) = (y * cl + z * sl, z * cl - y * sl);
                let k = eye / (eye - z);
                [l.pos[0] + x * k, l.pos[1] + y * k]
            };
            // the way its face looks, in the same steps
            let n = [cp * sy, sp, cp * cy];
            let n = [n[0] * ct - n[1] * st, n[0] * st + n[1] * ct, n[2]];
            let n = [n[0], n[1] * cl + n[2] * sl, n[2] * cl - n[1] * sl];
            let nz = n[2];
            let lit = dot(n, normalize(LIGHT)).abs();
            let shade = 0.64 + 0.36 * lit.min(1.0);
            let g = (shade * 255.0) as u8;
            let col = Color32::from_rgb(g, g, g);
            let face = atlas.cards[l.card];
            let back = atlas.back;
            // seen from behind once spun past a quarter turn
            let facing = nz >= 0.0;
            let base = mesh.vertices.len() as u32;
            let (gx, gy) = GRID;
            for j in 0..=gy {
                for k in 0..=gx {
                    let (u, v) = (k as f32 / gx as f32, j as f32 / gy as f32);
                    let uv = if facing {
                        pos2(
                            face.min.x + u * face.width(),
                            face.min.y + v * face.height(),
                        )
                    } else {
                        pos2(
                            back.min.x + (1.0 - u) * back.width(),
                            back.min.y + v * back.height(),
                        )
                    };
                    mesh.vertices.push(Vertex {
                        pos: to_pt(project(u, v)),
                        uv,
                        color: col,
                    });
                }
            }
            let w = (gx + 1) as u32;
            for j in 0..gy as u32 {
                for k in 0..gx as u32 {
                    let a = base + j * w + k;
                    mesh.add_triangle(a, a + 1, a + w + 1);
                    mesh.add_triangle(a, a + w + 1, a + w);
                }
            }
            // textured meshes get no anti-aliasing: draw a card of the pile now, with a smooth
            // outline in its own colour (later cards still cover it), over a thin shadow that
            // sets it off from the cards below
            if l.stage != Stage::Falling {
                let off = [0.012 * card[1], 0.018 * card[1]];
                let under: Vec<_> = [(0.03, 0.02), (0.97, 0.02), (0.97, 0.98), (0.03, 0.98)]
                    .into_iter()
                    .map(|(u, v)| {
                        let p = project(u, v);
                        to_pt([p[0] + off[0], p[1] + off[1]])
                    })
                    .collect();
                painter.add(Shape::convex_polygon(
                    under,
                    Color32::from_black_alpha(70),
                    Stroke::NONE,
                ));
                painter.add(Shape::mesh(std::mem::replace(
                    &mut mesh,
                    Mesh::with_texture(atlas.tex.id()),
                )));
                let t = if facing {
                    self.face_tint[l.card]
                } else {
                    self.back_tint
                };
                let c = t.map(|v| (v * shade) as u8);
                let outline: Vec<_> = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)]
                    .into_iter()
                    .map(|(u, v)| to_pt(project(u, v)))
                    .collect();
                painter.add(Shape::convex_polygon(
                    outline,
                    Color32::TRANSPARENT,
                    Stroke::new(1.0 / env.ppp, Color32::from_rgb(c[0], c[1], c[2])),
                ));
            }
            // a soft shadow under falling cards, stronger as they near the heap
            if l.stage == Stage::Falling {
                let below = (self.heap_top() - l.pos[1]).max(0.0);
                let a = (40.0 * (1.0 - below / (setup.canvas_px[1] as f32)).clamp(0.0, 1.0)) as u8;
                if a > 0 {
                    let off = [below * 0.08, below * 0.05];
                    let b = shadows.vertices.len() as u32;
                    for (u, v) in [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)] {
                        let p = project(u, v);
                        shadows.colored_vertex(
                            to_pt([p[0] + off[0], p[1] + off[1]]),
                            Color32::from_black_alpha(a),
                        );
                    }
                    shadows.add_triangle(b, b + 1, b + 2);
                    shadows.add_triangle(b, b + 2, b + 3);
                }
            }
        }
        painter.set(shadow_slot, Shape::mesh(shadows));
        painter.add(Shape::mesh(mesh));
    }
}

/// Average colour of the opaque part of a card image.
fn tint(b: &super::card_bitmap::CardBitmap) -> [f32; 3] {
    let (mut sum, mut n) = ([0.0f32; 3], 0.0f32);
    for p in b.image.pixels().iter().step_by(3) {
        if p.a() > 200 {
            sum[0] += p.r() as f32;
            sum[1] += p.g() as f32;
            sum[2] += p.b() as f32;
            n += 1.0;
        }
    }
    if n == 0.0 {
        [230.0, 228.0, 220.0]
    } else {
        sum.map(|v| v / n)
    }
}
