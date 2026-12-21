//! Falling leaves: the cards let go of their piles one after another and drift down like
//! leaves. Each tips forward as it falls and swings from side to side, tilting into each swing
//! and dropping fastest through the middle of it, until it settles onto a growing heap along
//! the bottom of the board. The heap stays behind the win prompt.
//!
//! A card is a flat 3D quad: tipped forward about its horizontal axis (so its top comes towards
//! the viewer and the card foreshortens), turned in the plane of the board, and projected with
//! a little perspective. Its face is drawn from the card atlas, as a small grid of triangles so
//! the perspective looks right.

use std::f32::consts::TAU;

use egui::epaint::Vertex;
use egui::{Color32, Mesh, Painter, Shape, Stroke, pos2, vec2};

use super::atlas::Atlas;
use super::{AnimState, PaintEnv, Rng, WinAnimInfo, WinAnimation, WinSetup};

pub const INFO: WinAnimInfo = WinAnimInfo {
    id: "leaves",
    name_key: "app-win-leaves",
    name: "Falling leaves",
    description_key: "app-win-leaves-desc",
    description: "the cards let go one by one and drift down like leaves, swinging from side to \
                  side, and settle into a heap at the bottom of the board",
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
/// How a card lies on the heap: tipped forward this far (radians), turned up to this much.
/// a card at rest shows this share of its face (lying almost flat).
const REST_SHOW: f32 = 0.05;
/// Least height in pixels a resting card shows, so thin ones do not break up.
const MIN_SLIVER_PX: f32 = 2.5;
const REST_TURN: f32 = 0.12;
/// Thickness of a card as a share of its height, used to build up the heap.
const EDGE: f32 = 0.012;
/// How fast a card spins about the vertical as it falls: a steady turn (rad/s) plus a part
/// that swings with its sway.
const SPIN: f32 = 1.4;
const SPIN_SWAY: (f32, f32) = (0.6, 1.8);
/// Seconds a landed card takes to settle into its resting pose.
const SETTLE: f32 = 0.35;
/// Seconds the finished heap is shown before the prompt.
pub const HOLD: f32 = 1.2;
/// The heap may rise this far up the board (share of its height); wider spread after that.
pub const HEAP_MAX: f32 = 0.45;
/// Area of the board the heap may cover, used to size the cards for crowded games.
const HEAP_AREA: f32 = 0.33;
const MAX_SCALE: f32 = 0.9;
const MIN_SCALE: f32 = 0.35;
/// Viewer distance in card heights (perspective).
const EYE_CH: f32 = 6.0;
/// How much a resting card raises the heap under its middle, in its half height.
const THICK: f32 = 0.8;
/// Steepest the heap may be, as rise over run.
const SLOPE: f32 = 0.35;
/// Width of one column of the heap, in card widths.
const BIN_CW: f32 = 0.25;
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
    /// Tipped forward (radians; 0 is flat on the board as dealt).
    pub pitch: f32,
    /// Turned in the plane of the board (radians, clockwise).
    pub turn: f32,
    /// Spun about the vertical (radians; past a quarter turn the back shows).
    pub yaw: f32,
    /// When it landed, if it has.
    pub landed_at: Option<f32>,
    /// Centre of its swing, drifting from where it started to where it lands.
    centre: f32,
    target_x: f32,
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
    touch: ([f32; 2], f32, f32),
}

#[derive(Default)]
pub struct Leaves {
    setup: Option<WinSetup>,
    leaves: Vec<Leaf>,
    /// Top of the heap in each column, in pixels from the top.
    surface: Vec<f32>,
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

/// Card size for `n` cards: as large as [`MAX_SCALE`], smaller when the heap would not fit.
pub fn leaf_scale(n: usize, canvas: [f32; 2], card: [f32; 2]) -> f32 {
    // a resting card covers about this share of its flat area, overlaps included
    let per = 0.22 * card[0] * card[1] * n.max(1) as f32;
    (HEAP_AREA * canvas[0] * canvas[1] / per)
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

    /// Top of the heap across the board, in pixels from the top.
    pub fn heap_top(&self) -> f32 {
        self.surface.iter().copied().fold(f32::MAX, f32::min)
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

    fn bin_w(&self) -> f32 {
        let (_, card) = self.sizes();
        (card[0] * BIN_CW).max(1.0)
    }

    /// Columns of the heap under a card centred at `x`.
    fn bins_under(&self, x: f32, half_w: f32) -> std::ops::Range<usize> {
        let bw = self.bin_w();
        let n = self.surface.len();
        let a = (((x - half_w) / bw).floor().max(0.0) as usize).min(n.saturating_sub(1));
        let b = (((x + half_w) / bw).ceil().max(1.0) as usize).min(n);
        a..b.max(a + 1)
    }

    /// Half the width and height a card covers on the board when tipped forward by `pitch`,
    /// spun by `yaw` and turned by `turn`, its thickness included.
    fn extent(card: [f32; 2], pitch: f32, yaw: f32, turn: f32) -> (f32, f32) {
        let (w, h) = (card[0] / 2.0, card[1] / 2.0);
        let ex = w * yaw.cos().abs() + h * pitch.sin().abs() * yaw.sin().abs();
        let ey = h * pitch.cos().abs() + card[1] * EDGE / 2.0 * pitch.sin().abs();
        (
            ex * turn.cos().abs() + ey * turn.sin().abs(),
            ex * turn.sin().abs() + ey * turn.cos().abs(),
        )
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
                    let (p0, pitch0, turn0) = l.touch;
                    let (rp, rpitch, rturn) = (l.rest_pos, l.rest_pitch, l.rest_turn);
                    let l = &mut self.leaves[i];
                    l.pos = [p0[0] + (rp[0] - p0[0]) * k, p0[1] + (rp[1] - p0[1]) * k];
                    l.pitch = pitch0 + (rpitch - pitch0) * k;
                    l.turn = turn0 + (rturn - turn0) * k;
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
            // the swing grows in as it gets going, and its centre drifts to where it will land
            let drift = (l.target_x - l.centre) * (dt * 0.25).min(1.0);
            l.centre += drift;
            let half = card[0] * 0.5 + l.sway;
            l.centre = l.centre.clamp(half, (canvas[0] - half).max(half));
            l.pos[0] = l.centre + l.sway * s * start;
            // tilted into the swing, tipped forward and rocking with it
            l.turn = l.tilt * c * start;
            // spinning about the vertical, faster and slower with the swing
            l.yaw += (l.spin + l.spin_sway * c) * start * dt;
            l.pitch = (PITCH + PITCH_ROCK * (2.0 * l.phase).sin()) * start;
            // reached the heap?
            let (hw, hh) = Self::extent(card, l.pitch, l.yaw, l.turn);
            let (x, y) = (l.pos[0], l.pos[1]);
            // the heap's height under the middle of the card
            let bins = self.bins_under(x, hw * 0.5);
            let top = self.surface[bins.clone()].iter().sum::<f32>() / bins.len() as f32;
            if y + hh >= top {
                self.land(i, top);
            }
        }
    }

    /// Let the heap settle into a mound: no column stands higher above its neighbour than
    /// [`SLOPE`] times the column width.
    fn slump(&mut self) {
        let d = self.bin_w() * SLOPE;
        let n = self.surface.len();
        for _ in 0..8 {
            let mut moved = false;
            for b in 0..n.saturating_sub(1) {
                // `surface` is the top of the heap from the top of the board: smaller is higher
                let (hi, lo) = if self.surface[b] < self.surface[b + 1] {
                    (b, b + 1)
                } else {
                    (b + 1, b)
                };
                let step = self.surface[lo] - self.surface[hi];
                if step > d {
                    let m = (step - d) / 2.0;
                    self.surface[hi] += m;
                    self.surface[lo] -= m;
                    moved = true;
                }
            }
            if !moved {
                break;
            }
        }
    }

    /// Lay card `i` onto the heap whose top under it is `top`.
    fn land(&mut self, i: usize, top: f32) {
        let (canvas, card) = self.sizes();
        let l = &self.leaves[i];
        let (rp, rt) = (l.rest_pitch, l.rest_turn);
        let (hw, hh) = Self::extent(card, rp, l.yaw, rt);
        let x = l.pos[0].clamp(hw, (canvas[0] - hw).max(hw));
        // lie flat on the heap, a little into the cards already there
        let y = (top - hh * 0.8).min(canvas[1] - hh);
        let bw = self.bin_w();
        for b in self.bins_under(x, hw * 0.9) {
            // a card raises the heap most under its middle
            let bx = (b as f32 + 0.5) * bw;
            let k = 1.0 - ((bx - x) / hw).abs().min(1.0) * 0.3;
            self.surface[b] -= hh * THICK * k;
        }
        self.slump();
        let t = self.time;
        let l = &mut self.leaves[i];
        l.touch = (l.pos, l.pitch, l.turn);
        l.rest_pos = [x, y];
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
        // a resting card shows at least [`MIN_SLIVER_PX`] of its face
        let rest_show = REST_SHOW.max(MIN_SLIVER_PX / card[1].max(1.0)).min(1.0);
        let mut rng = Rng::new(u64::from(setup.seed) ^ 0x1eaf_5eed);
        let mut leaves: Vec<Leaf> = setup
            .cards
            .iter()
            .enumerate()
            .map(|(i, c)| {
                // let go from where it lies, at its own size
                let pos = [c.pos_px[0] + full[0] / 2.0, c.pos_px[1] + full[1] / 2.0];
                // land somewhere in a mound around the middle
                let g = (rng.unit() + rng.unit() + rng.unit()) / 3.0 - 0.5;
                let target_x = canvas[0] * (0.5 + 1.4 * g).clamp(0.08, 0.92);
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
                    centre: pos[0],
                    target_x,
                    sway: sway * dir,
                    swing_rate: TAU / rng.range(SWING.0, SWING.1),
                    // start at the middle of a swing
                    phase: 0.0,
                    tilt: tilt * dir,
                    yaw: 0.0,
                    spin: rng.range(-SPIN, SPIN),
                    spin_sway: rng.range(SPIN_SWAY.0, SPIN_SWAY.1) * dir,
                    fall: rng.range(FALL.0, FALL.1),
                    rest_pitch: rest_show.acos(),
                    rest_turn: rng.range(-REST_TURN, REST_TURN),
                    rest_pos: pos,
                    touch: (pos, 0.0, 0.0),
                }
            })
            .collect();
        // a card that starts low on the board (a tableau) lets go above where it lies
        for l in &mut leaves {
            l.pos[1] = l.pos[1].min(canvas[1] * (1.0 - HEAP_MAX) - card[1]);
        }
        let bins = ((canvas[0] / (card[0] * BIN_CW).max(1.0)).ceil() as usize).max(1);
        self.face_tint = setup.cards.iter().map(|c| tint(&c.bitmap)).collect();
        self.back_tint = tint(&setup.back);
        self.leaves = leaves;
        self.surface = vec![canvas[1]; bins];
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
            // a point of the card (u, v in 0..1) -> board pixels, with perspective
            let project = |u: f32, v: f32| -> [f32; 2] {
                let (x, y) = ((u - 0.5) * size[0], (v - 0.5) * size[1]);
                // tipped forward: the top comes towards the viewer
                let (y, z) = (y * cp, -y * sp);
                // spun about the vertical
                let (x, z) = (x * cy + z * sy, -x * sy + z * cy);
                let (x, y) = (x * ct - y * st, x * st + y * ct);
                let k = eye / (eye - z);
                [l.pos[0] + x * k, l.pos[1] + y * k]
            };
            // how much the card faces the viewer
            let nz = cp * cy;
            let shade = (0.72 + 0.28 * nz.abs()).clamp(0.0, 1.0);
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
            // a card lying on the heap is only a few pixels tall, and textured meshes get no
            // anti-aliasing: draw it now, with a smooth outline in its own colour, so its edges
            // are clean (and later cards still cover it)
            if l.stage != Stage::Falling {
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
