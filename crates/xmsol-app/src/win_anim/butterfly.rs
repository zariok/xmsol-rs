//! Origami butterflies: each card lifts off its pile, folds itself into a paper butterfly
//! ([`super::origami`]) and flutters around the board. After the flight time chosen in Options
//! the butterflies fly off the nearest edge, and the win prompt follows.
//!
//! The paper is 3D, projected on the CPU into one textured mesh per frame: every face and the
//! card back are packed into one texture atlas, triangles facing the viewer show the face and
//! the others the back, and each triangle is shaded by how much it faces the light.

use std::sync::Arc;

use egui::epaint::Vertex;
use egui::{
    Color32, ColorImage, Mesh, Painter, Pos2, Rect, Shape, Stroke, TextureFilter, TextureHandle,
    TextureOptions, TextureWrapMode, pos2, vec2,
};

use super::card_bitmap::CardBitmap;
use super::origami::{self, Folds, Panel, PanelId, Part, V3};
use super::{AnimState, PaintEnv, Rng, WinAnimInfo, WinAnimation, WinSetup};

pub const INFO: WinAnimInfo = WinAnimInfo {
    id: "butterflies",
    name_key: "app-win-butterflies",
    name: "Origami butterflies",
    description_key: "app-win-butterflies-desc",
    description: "each card folds itself into a paper butterfly and flutters around the board, \
                  then the butterflies fly away and the prompt to deal again appears",
    make,
};

fn make() -> Box<dyn WinAnimation> {
    Box::new(Butterflies::default())
}

/// Seconds a card takes to rise off its pile.
pub const LIFT: f32 = 0.35;
/// Seconds the folding takes.
pub const FOLD: f32 = 1.3;
/// Longest gap between two cards leaving (fewer cards leave less often than many).
const LAUNCH_GAP: f32 = 0.06;
/// All cards have left within about this many seconds, however many there are.
const LAUNCH_SPAN: f32 = 3.0;
/// The butterflies leave over this many seconds once the flight time is up.
pub const EXIT_SPREAD: f32 = 2.0;
/// Extra seconds after the exit before the animation is ended regardless.
const EXIT_CAP: f32 = 8.0;
/// Largest size of a flying butterfly relative to the card.
const FLIGHT_SCALE: f32 = 0.6;
/// Smallest size, however crowded the board.
const MIN_FLIGHT_SCALE: f32 = 0.3;
/// Share of the board the flock may cover; more cards or a smaller board make them smaller.
const COVERAGE: f32 = 0.25;
/// Cruise speed range, card widths per second.
const SPEED_CW: (f32, f32) = (1.6, 2.6);
/// Exit speed relative to the cruise speed.
const EXIT_BOOST: f32 = 3.0;
/// How quickly the velocity follows the steering (per second).
const TURN_RATE: f32 = 2.5;
/// Distance from the board edges, in card widths, where butterflies are turned back.
const MARGIN_CW: f32 = 0.8;
/// Neighbours closer than this, in card widths, push each other apart.
const PERSONAL_CW: f32 = 1.3;
/// Height above the felt, in card heights: middle and swing.
const ALT_CH: (f32, f32) = (0.7, 0.35);
/// Distance of the eye above the felt, in card heights (perspective).
const EYE_CH: f32 = 6.0;
/// Wing beats per second.
const FLAP_HZ: (f32, f32) = (3.5, 5.0);
/// Wing beat swing about the resting angle, radians.
const FLAP_SWING: f32 = 0.8;
/// Direction the shadows fall, per unit of height.
const SHADOW_DIR: [f32; 2] = [0.35, 0.55];
/// Darkest shadow (alpha).
const SHADOW_ALPHA: f32 = 55.0;
/// Forward tilt of a flying butterfly (head away from the viewer), radians.
const FLIGHT_PITCH: f32 = 0.3;
/// Extra tilt at the middle of the fold, so the folding reads in 3D.
const FOLD_PITCH: f32 = 0.55;
/// Direction toward the light (for shading the paper).
const LIGHT: V3 = [-0.35, -0.55, 0.76];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Waiting,
    Lifting,
    Folding,
    Flying,
    Leaving,
    Gone,
}

#[derive(Clone, Debug)]
pub struct Butterfly {
    pub card: usize,
    pub launch: f32,
    /// Centre on the board, physical pixels.
    pub pos: [f32; 2],
    pub vel: [f32; 2],
    /// Height above the felt, pixels.
    pub alt: f32,
    /// Heading: where the head points, radians (0 = up the screen).
    pub heading: f32,
    pub roll: f32,
    pub pitch: f32,
    pub scale: f32,
    /// Fold progress `0..=1` and current folds.
    pub fold: f32,
    pub folds: Folds,
    pub stage: Stage,
    exit_at: f32,
    exit_dir: [f32; 2],
    start: [f32; 2],
    speed: f32,
    flap_hz: f32,
    flap_phase: f32,
    flap_amp: f32,
    glide_until: f32,
    next_glide: f32,
    target: [f32; 2],
    retarget_at: f32,
    alt_phase: f32,
    alt_rate: f32,
    wobble: [f32; 2],
    rng: Rng,
}

#[derive(Default)]
pub struct Butterflies {
    setup: Option<WinSetup>,
    flock: Vec<Butterfly>,
    time: f32,
    flight_end: f32,
    flight_scale: f32,
    state: Option<AnimState>,
    atlas: Option<Atlas>,
    tris: Vec<(PanelId, [[f32; 2]; 3])>,
}

struct Atlas {
    tex: TextureHandle,
    /// UV rectangle of each card of the setup.
    cards: Vec<Rect>,
    back: Rect,
}

/// Size of the flying butterflies for `n` cards: as large as [`FLIGHT_SCALE`], smaller when
/// the flock would cover more than [`COVERAGE`] of the board.
pub fn flight_scale(n: usize, canvas: [f32; 2], card: [f32; 2]) -> f32 {
    let each = card[0] * card[1] * 0.8;
    let fit = (COVERAGE * canvas[0] * canvas[1] / (n.max(1) as f32 * each)).sqrt();
    fit.clamp(MIN_FLIGHT_SCALE, FLIGHT_SCALE)
}

fn len(v: [f32; 2]) -> f32 {
    (v[0] * v[0] + v[1] * v[1]).sqrt()
}

fn norm(v: [f32; 2]) -> [f32; 2] {
    let l = len(v);
    if l > 1e-6 {
        [v[0] / l, v[1] / l]
    } else {
        [0.0, 0.0]
    }
}

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// Signed difference `b - a` of two angles, in `-PI..PI`.
fn angle_diff(a: f32, b: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    (b - a + PI).rem_euclid(TAU) - PI
}

fn heading_of(v: [f32; 2]) -> f32 {
    v[0].atan2(-v[1])
}

impl Butterflies {
    pub fn flock(&self) -> &[Butterfly] {
        &self.flock
    }

    /// When the flight time is up and the butterflies start to leave.
    pub fn flight_end(&self) -> f32 {
        self.flight_end
    }

    /// Simulated seconds since the start.
    pub fn time_for_tests(&self) -> f32 {
        self.time
    }

    /// The time after which the animation is ended regardless.
    pub fn cap(&self) -> f32 {
        self.flight_end + EXIT_SPREAD + EXIT_CAP
    }

    fn sizes(&self) -> ([f32; 2], [f32; 2]) {
        let s = self.setup.as_ref().expect("started");
        (
            [s.canvas_px[0] as f32, s.canvas_px[1] as f32],
            [s.card_px[0] as f32, s.card_px[1] as f32],
        )
    }

    fn pick_target(rng: &mut Rng, canvas: [f32; 2], card: [f32; 2]) -> [f32; 2] {
        let m = (MARGIN_CW * card[0]).min(canvas[0] / 3.0);
        let my = (MARGIN_CW * card[0]).min(canvas[1] / 3.0);
        [rng.range(m, canvas[0] - m), rng.range(my, canvas[1] - my)]
    }

    fn step_flock(&mut self, dt: f32) {
        let (canvas, card) = self.sizes();
        let t = self.time;
        let positions: Vec<([f32; 2], bool)> = self
            .flock
            .iter()
            .map(|b| (b.pos, matches!(b.stage, Stage::Flying | Stage::Folding)))
            .collect();
        let (cw, ch) = (card[0], card[1]);
        let flight_scale = self.flight_scale;
        let margin = (MARGIN_CW * cw).min(canvas[0].min(canvas[1]) / 3.0);
        for (i, b) in self.flock.iter_mut().enumerate() {
            let age = t - b.launch;
            b.stage = match b.stage {
                Stage::Gone => Stage::Gone,
                _ if age < 0.0 => Stage::Waiting,
                _ if age < LIFT => Stage::Lifting,
                _ if age < LIFT + FOLD => Stage::Folding,
                _ if t < b.exit_at => Stage::Flying,
                _ => Stage::Leaving,
            };
            match b.stage {
                Stage::Waiting | Stage::Gone => continue,
                Stage::Lifting => {
                    let k = smooth(age / LIFT);
                    // rise toward the open board, not off its edge
                    let away = norm(b.vel);
                    b.pos = [
                        b.start[0] + away[0] * 0.25 * ch * k,
                        b.start[1] + away[1] * 0.25 * ch * k,
                    ];
                    b.alt = ALT_CH.0 * ch * 0.5 * k;
                    b.scale = 1.0 + 0.04 * k;
                    b.pitch = FOLD_PITCH * 0.4 * k;
                    b.fold = 0.0;
                    b.folds = Folds::default();
                    continue;
                }
                Stage::Folding => {
                    b.fold = (age - LIFT) / FOLD;
                    let k = smooth(b.fold);
                    b.folds = origami::folds_at(b.fold);
                    b.scale = 1.04 + (flight_scale - 1.04) * k;
                    // drift off slowly, turning toward the first direction of flight
                    // drift off while folding, so a pile of leaving cards spreads out
                    let drift = 0.35 + 0.65 * k;
                    b.pos[0] += b.vel[0] * drift * dt;
                    b.pos[1] += b.vel[1] * drift * dt;
                    let target_alt = ALT_CH.0 * ch;
                    b.alt += (target_alt - b.alt) * (1.0 - (-3.0 * dt).exp());
                    b.heading = heading_of(b.vel) * smooth((b.fold - 0.6) / 0.4);
                    let bump = (b.fold * std::f32::consts::PI).sin();
                    b.pitch = FOLD_PITCH * (0.4 + 0.6 * bump) * (1.0 - k) + FLIGHT_PITCH * k;
                    b.flap_phase = 0.0;
                    continue;
                }
                Stage::Flying | Stage::Leaving => {}
            }
            let leaving = b.stage == Stage::Leaving;

            // where to go
            if !leaving
                && (t >= b.retarget_at
                    || len([b.target[0] - b.pos[0], b.target[1] - b.pos[1]]) < 0.5 * cw)
            {
                b.target = Self::pick_target(&mut b.rng, canvas, card);
                b.retarget_at = t + b.rng.range(1.5, 3.5);
            }
            let mut dir = if leaving {
                b.exit_dir
            } else {
                norm([b.target[0] - b.pos[0], b.target[1] - b.pos[1]])
            };
            // meander
            let w = 0.6 * (t * 1.7 + b.wobble[0]).sin() + 0.3 * (t * 3.1 + b.wobble[1]).sin();
            let (s, c) = w.sin_cos();
            dir = [dir[0] * c - dir[1] * s, dir[0] * s + dir[1] * c];
            if !leaving {
                // keep apart
                let mut push = [0.0f32, 0.0];
                let r = PERSONAL_CW * cw * flight_scale / FLIGHT_SCALE;
                for (j, &(p, flying)) in positions.iter().enumerate() {
                    if j == i || !flying {
                        continue;
                    }
                    let d = [b.pos[0] - p[0], b.pos[1] - p[1]];
                    let l = len(d);
                    if l > 1e-3 && l < r {
                        let k = (r - l) / r;
                        push[0] += d[0] / l * k;
                        push[1] += d[1] / l * k;
                    }
                }
                // stay on the board
                let mut edge = [0.0f32, 0.0];
                if b.pos[0] < margin {
                    edge[0] += (margin - b.pos[0]) / margin;
                }
                if b.pos[0] > canvas[0] - margin {
                    edge[0] -= (b.pos[0] - (canvas[0] - margin)) / margin;
                }
                if b.pos[1] < margin {
                    edge[1] += (margin - b.pos[1]) / margin;
                }
                if b.pos[1] > canvas[1] - margin {
                    edge[1] -= (b.pos[1] - (canvas[1] - margin)) / margin;
                }
                dir = norm([
                    dir[0] + 2.0 * push[0] + 3.0 * edge[0],
                    dir[1] + 2.0 * push[1] + 3.0 * edge[1],
                ]);
            }

            // gliding now and then
            if t >= b.next_glide && t >= b.glide_until {
                b.glide_until = t + b.rng.range(0.5, 1.0);
                b.next_glide = b.glide_until + b.rng.range(2.0, 5.0);
            }
            let gliding = t < b.glide_until && !leaving;
            let mut speed = b.speed * if gliding { 0.8 } else { 1.0 };
            if leaving {
                speed *= 1.0 + (EXIT_BOOST - 1.0) * smooth((t - b.exit_at) / 1.0);
            }
            let want = [dir[0] * speed, dir[1] * speed];
            let k = 1.0 - (-(if leaving { 2.0 * TURN_RATE } else { TURN_RATE }) * dt).exp();
            b.vel[0] += (want[0] - b.vel[0]) * k;
            b.vel[1] += (want[1] - b.vel[1]) * k;
            b.pos[0] += b.vel[0] * dt;
            b.pos[1] += b.vel[1] * dt;
            if !leaving {
                // never further out than half a card, whatever the steering does
                let lo = 0.2 * cw;
                for (axis, size) in [(0, canvas[0]), (1, canvas[1])] {
                    if b.pos[axis] < lo {
                        b.pos[axis] = lo;
                        b.vel[axis] = b.vel[axis].abs();
                    } else if b.pos[axis] > size - lo {
                        b.pos[axis] = size - lo;
                        b.vel[axis] = -b.vel[axis].abs();
                    }
                }
            }

            // face the way it flies and bank into turns
            let h = heading_of(b.vel);
            let turn = angle_diff(b.heading, h);
            let rate = turn.clamp(-6.0 * dt, 6.0 * dt);
            b.heading += rate;
            b.roll += ((-rate / dt * 0.18).clamp(-0.5, 0.5) - b.roll) * (1.0 - (-6.0 * dt).exp());

            // height
            b.alt_phase += b.alt_rate * dt;
            let mut alt = (ALT_CH.0 + ALT_CH.1 * b.alt_phase.sin()) * ch;
            if leaving {
                alt += 0.4 * ch * smooth(t - b.exit_at);
            }
            b.alt += (alt - b.alt) * (1.0 - (-2.0 * dt).exp());

            // wing beat
            let hz = b.flap_hz * if leaving { 1.4 } else { 1.0 };
            b.flap_phase += std::f32::consts::TAU * hz * dt;
            let amp = if gliding { 0.0 } else { 1.0 };
            b.flap_amp += (amp - b.flap_amp) * (1.0 - (-5.0 * dt).exp());
            // the beat fades in after the fold
            let start = smooth((age - LIFT - FOLD) / 0.4);
            b.folds = origami::flying(
                origami::WING_REST + FLAP_SWING * b.flap_amp * start * b.flap_phase.sin(),
            );
            b.fold = 1.0;
            b.scale = flight_scale;
            b.pitch = FLIGHT_PITCH;

            if leaving {
                let r = cw;
                if b.pos[0] < -r
                    || b.pos[0] > canvas[0] + r
                    || b.pos[1] < -r
                    || b.pos[1] > canvas[1] + r
                    || t > b.exit_at + EXIT_CAP
                {
                    b.stage = Stage::Gone;
                }
            }
        }
    }

    /// Pack every card face of the setup and the back into one texture.
    fn build_atlas(&self, ctx: &egui::Context) -> Atlas {
        let setup = self.setup.as_ref().expect("started");
        let [cw, ch] = [setup.card_px[0] as usize, setup.card_px[1] as usize];
        // one slot per distinct bitmap
        let mut uniq: Vec<Arc<CardBitmap>> = Vec::new();
        let mut slot_of = Vec::with_capacity(setup.cards.len());
        for c in &setup.cards {
            let i = match uniq.iter().position(|u| Arc::ptr_eq(u, &c.bitmap)) {
                Some(i) => i,
                None => {
                    uniq.push(c.bitmap.clone());
                    uniq.len() - 1
                }
            };
            slot_of.push(i);
        }
        uniq.push(setup.back.clone());
        let n = uniq.len();
        let pad = 2;
        let max_side = ctx.input(|i| i.max_texture_side).max(2048);
        let (sw, sh) = (cw + pad, ch + pad);
        let mut cols = ((n as f32).sqrt().ceil() as usize).max(1);
        while cols > 1 && cols * sw > max_side {
            cols -= 1;
        }
        let rows = n.div_ceil(cols);
        let (aw, ah) = (cols * sw + pad, (rows * sh + pad).min(max_side));
        let mut px = vec![Color32::TRANSPARENT; aw * ah];
        let mut rects = Vec::with_capacity(n);
        for (i, b) in uniq.iter().enumerate() {
            let (x0, y0) = (pad + (i % cols) * sw, pad + (i / cols) * sh);
            let [bw, bh] = b.size();
            for y in 0..bh.min(ch) {
                if y0 + y >= ah {
                    break;
                }
                for x in 0..bw.min(cw) {
                    px[(y0 + y) * aw + x0 + x] = b.image.pixels()[y * bw + x];
                }
            }
            rects.push(Rect::from_min_max(
                pos2(x0 as f32 / aw as f32, y0 as f32 / ah as f32),
                pos2((x0 + cw) as f32 / aw as f32, (y0 + ch) as f32 / ah as f32),
            ));
        }
        let opts = TextureOptions {
            magnification: TextureFilter::Linear,
            minification: TextureFilter::Linear,
            wrap_mode: TextureWrapMode::ClampToEdge,
            mipmap_mode: Some(TextureFilter::Linear),
        };
        let tex = ctx.load_texture("xmsol-win-butterflies", ColorImage::new([aw, ah], px), opts);
        Atlas {
            tex,
            cards: slot_of.iter().map(|&i| rects[i]).collect(),
            back: rects[n - 1],
        }
    }
}

/// The card's triangles in UV, each panel's polygon split into a fan and each triangle into
/// four, so perspective looks right on the affine-textured triangles.
fn triangles(panels: &[Panel]) -> Vec<(PanelId, [[f32; 2]; 3])> {
    let mid = |a: [f32; 2], b: [f32; 2]| [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
    let mut out = Vec::new();
    for p in panels {
        for i in 1..p.uv.len() - 1 {
            let (a, b, c) = (p.uv[0], p.uv[i], p.uv[i + 1]);
            let (ab, bc, ca) = (mid(a, b), mid(b, c), mid(c, a));
            for t in [[a, ab, ca], [ab, b, bc], [ca, bc, c], [ab, bc, ca]] {
                out.push((p.id, t));
            }
        }
    }
    out
}

/// Drawing order of the parts within one butterfly: hindwings under forewings, each flap above
/// its panel when that panel faces the viewer and below it otherwise. A flap lies turned over on
/// its panel, so it faces the viewer exactly when its panel does not.
fn layer(id: PanelId, facing: bool) -> u8 {
    let flap = |base: u8| {
        if facing {
            base.saturating_sub(1)
        } else {
            base + 1
        }
    };
    match id.part {
        Part::Body => 0,
        Part::Hindwing => 3,
        Part::TailFlap | Part::HemFlap => flap(3),
        Part::Forewing => 6,
        Part::HeadFlap => flap(6),
    }
}

impl WinAnimation for Butterflies {
    fn id(&self) -> &'static str {
        INFO.id
    }

    fn start(&mut self, setup: WinSetup) {
        let n = setup.cards.len();
        let gap = LAUNCH_GAP.min(LAUNCH_SPAN / n.max(1) as f32);
        let [cw, ch] = [setup.card_px[0] as f32, setup.card_px[1] as f32];
        let canvas = [setup.canvas_px[0] as f32, setup.canvas_px[1] as f32];
        let mut master = Rng::new(u64::from(setup.seed) ^ 0x0b07_7e2f);
        let last_launch = gap * n.saturating_sub(1) as f32;
        self.flight_scale = flight_scale(n, canvas, [cw, ch]);
        self.flight_end = last_launch + LIFT + FOLD + setup.options.flight_seconds.max(0.0);
        self.flock = setup
            .cards
            .iter()
            .enumerate()
            .map(|(i, c)| {
                let mut rng = Rng::new(master.next_u64());
                let start = [c.pos_px[0] + cw / 2.0, c.pos_px[1] + ch / 2.0];
                // first flight: out over the board, in a fan around the way to its middle
                let speed = rng.range(SPEED_CW.0, SPEED_CW.1) * cw;
                let to_mid = heading_of([canvas[0] / 2.0 - start[0], canvas[1] / 2.0 - start[1]]);
                let ang = to_mid + rng.range(-1.0, 1.0);
                let vel = [ang.sin() * speed, -ang.cos() * speed];
                let exit_at = self.flight_end + rng.range(0.0, EXIT_SPREAD);
                Butterfly {
                    card: i,
                    launch: gap * i as f32,
                    pos: start,
                    vel,
                    alt: 0.0,
                    heading: 0.0,
                    roll: 0.0,
                    pitch: 0.0,
                    scale: 1.0,
                    fold: 0.0,
                    folds: Folds::default(),
                    stage: Stage::Waiting,
                    exit_at,
                    exit_dir: [0.0, -1.0],
                    start,
                    speed,
                    flap_hz: rng.range(FLAP_HZ.0, FLAP_HZ.1),
                    flap_phase: 0.0,
                    flap_amp: 1.0,
                    glide_until: 0.0,
                    next_glide: gap * i as f32 + LIFT + FOLD + rng.range(1.0, 4.0),
                    target: Self::pick_target(&mut rng, canvas, [cw, ch]),
                    retarget_at: 0.0,
                    alt_phase: rng.range(0.0, std::f32::consts::TAU),
                    alt_rate: rng.range(0.4, 0.8),
                    wobble: [
                        rng.range(0.0, std::f32::consts::TAU),
                        rng.range(0.0, std::f32::consts::TAU),
                    ],
                    rng,
                }
            })
            .collect();
        self.tris = triangles(&origami::panels());
        self.setup = Some(setup);
        self.time = 0.0;
        self.state = Some(AnimState::Running);
        self.atlas = None;
    }

    fn step(&mut self, dt: f32) -> AnimState {
        if self.setup.is_none() || self.state == Some(AnimState::Finished) {
            return AnimState::Finished;
        }
        self.time += dt;
        let (canvas, _) = self.sizes();
        // pick each butterfly's way out when its exit begins
        for b in &mut self.flock {
            if b.stage == Stage::Flying && self.time >= b.exit_at {
                let (x, y) = (b.pos[0], b.pos[1]);
                let d = [x, canvas[0] - x, y, canvas[1] - y];
                let near = d.iter().copied().fold(f32::MAX, f32::min);
                b.exit_dir = if d[2] <= 1.5 * near {
                    norm([b.rng.range(-0.4, 0.4), -1.0])
                } else if near == d[0] {
                    norm([-1.0, b.rng.range(-0.4, 0.2)])
                } else if near == d[1] {
                    norm([1.0, b.rng.range(-0.4, 0.2)])
                } else {
                    norm([b.rng.range(-0.4, 0.4), 1.0])
                };
            }
        }
        self.step_flock(dt);
        let all_gone = self.flock.iter().all(|b| b.stage == Stage::Gone);
        if all_gone || self.time >= self.cap() {
            for b in &mut self.flock {
                b.stage = Stage::Gone;
            }
            self.state = Some(AnimState::Finished);
        }
        self.state.unwrap_or(AnimState::Running)
    }

    fn launched(&self) -> usize {
        self.flock.iter().filter(|b| self.time >= b.launch).count()
    }

    fn paint(&mut self, painter: &Painter, env: &PaintEnv<'_>) {
        if self.setup.is_none() {
            return;
        }
        if self.atlas.is_none() {
            self.atlas = Some(self.build_atlas(env.ctx));
        }
        let (Some(setup), Some(atlas)) = (&self.setup, &self.atlas) else {
            return;
        };
        let card = [setup.card_px[0] as f32, setup.card_px[1] as f32];
        let eye = EYE_CH * card[1];
        let to_pt = |x: f32, y: f32| env.origin + vec2(x, y) / env.ppp;
        let light = origami::normalize(LIGHT);

        let mut live: Vec<&Butterfly> = self
            .flock
            .iter()
            .filter(|b| !matches!(b.stage, Stage::Waiting | Stage::Gone))
            .collect();
        live.sort_by(|a, b| a.alt.total_cmp(&b.alt));

        let mut shadows = Mesh::default();
        let mut paper = Mesh::with_texture(atlas.tex.id());
        let mut bodies: Vec<Shape> = Vec::new();
        let mut tris: Vec<(u8, f32, [Vertex; 3])> = Vec::new();
        // every shadow lies on the felt, under every butterfly
        let shadow_slot = painter.add(Shape::Noop);
        for b in live {
            let (sin_h, cos_h) = b.heading.sin_cos();
            let (sin_r, cos_r) = b.roll.sin_cos();
            let (sin_p, cos_p) = b.pitch.sin_cos();
            // card point -> board pixels (x, y) and height
            let world = |p: V3| -> V3 {
                let p = [p[0] * b.scale, p[1] * b.scale, p[2] * b.scale];
                // tip the head away from the viewer (about the card's horizontal axis)
                let p = [
                    p[0],
                    p[1] * cos_p - p[2] * sin_p,
                    p[1] * sin_p + p[2] * cos_p,
                ];
                // bank about the body (the card's vertical axis)
                let (x, z) = (p[0] * cos_r - p[2] * sin_r, p[0] * sin_r + p[2] * cos_r);
                let (x, y) = (x * cos_h - p[1] * sin_h, x * sin_h + p[1] * cos_h);
                [x, y, b.alt + z]
            };
            let project = |w: V3| -> [f32; 2] {
                let k = eye / (eye - w[2].min(eye * 0.8));
                [b.pos[0] + w[0] * k, b.pos[1] + w[1] * k]
            };
            let shadow_a = (SHADOW_ALPHA * (b.alt / (ALT_CH.0 * card[1])).clamp(0.0, 1.0)) as u8;
            let face = atlas.cards[b.card];
            let back = atlas.back;
            tris.clear();
            for &(id, uv) in &self.tris {
                let w = uv.map(|t| world(origami::place(id, t, &b.folds, card)));
                let s = w.map(project);
                let area_s = (s[1][0] - s[0][0]) * (s[2][1] - s[0][1])
                    - (s[1][1] - s[0][1]) * (s[2][0] - s[0][0]);
                let area_uv = (uv[1][0] - uv[0][0]) * (uv[2][1] - uv[0][1])
                    - (uv[1][1] - uv[0][1]) * (uv[2][0] - uv[0][0]);
                let facing = (area_s > 0.0) == (area_uv > 0.0);
                let n = origami::normalize(origami::cross(
                    [w[1][0] - w[0][0], w[1][1] - w[0][1], w[1][2] - w[0][2]],
                    [w[2][0] - w[0][0], w[2][1] - w[0][1], w[2][2] - w[0][2]],
                ));
                let lit = 0.62 + 0.38 * origami::dot(n, light).abs();
                let g = (lit * 255.0).round() as u8;
                let color = Color32::from_rgb(g, g, g);
                let verts = [0, 1, 2].map(|i| {
                    let [u, v] = uv[i];
                    let tuv = if facing {
                        pos2(
                            face.min.x + u * face.width(),
                            face.min.y + v * face.height(),
                        )
                    } else {
                        // seen from behind: the back, mirrored
                        pos2(
                            back.min.x + (1.0 - u) * back.width(),
                            back.min.y + v * back.height(),
                        )
                    };
                    Vertex {
                        pos: to_pt(s[i][0], s[i][1]),
                        uv: tuv,
                        color,
                    }
                });
                tris.push((layer(id, facing), w[0][2] + w[1][2] + w[2][2], verts));
                if shadow_a > 0
                    && id.part != Part::HeadFlap
                    && id.part != Part::TailFlap
                    && id.part != Part::HemFlap
                {
                    let base = shadows.vertices.len() as u32;
                    for p in w {
                        let h = p[2].max(0.0);
                        shadows.colored_vertex(
                            to_pt(
                                b.pos[0] + p[0] + SHADOW_DIR[0] * h,
                                b.pos[1] + p[1] + SHADOW_DIR[1] * h,
                            ),
                            Color32::from_black_alpha(shadow_a),
                        );
                    }
                    shadows.add_triangle(base, base + 1, base + 2);
                }
            }
            // the parts in order; within a layer, the farther triangles first
            tris.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
            for (_, _, v) in &tris {
                let base = paper.vertices.len() as u32;
                paper.vertices.extend_from_slice(v);
                paper.add_triangle(base, base + 1, base + 2);
            }
            // the body and antennae, drawn on once the folding is nearly done
            let show = smooth((b.fold - 0.6) / 0.35);
            if show > 0.0 {
                let a = (230.0 * show) as u8;
                let col = Color32::from_rgba_unmultiplied(45, 32, 28, a);
                let lift = 0.02 * card[1];
                let pt = |x: f32, y: f32| {
                    let p = project(world([x * card[0], y * card[1], lift]));
                    to_pt(p[0], p[1])
                };
                // head, thorax and abdomen as ellipses along the body
                for (cy, rx, ry) in [
                    (-0.3, 0.035, 0.035),
                    (-0.17, 0.05, 0.08),
                    (0.12, 0.04, 0.27),
                ] {
                    let pts: Vec<Pos2> = (0..14)
                        .map(|i| {
                            let a = i as f32 / 14.0 * std::f32::consts::TAU;
                            pt(rx * a.cos(), cy + ry * a.sin())
                        })
                        .collect();
                    bodies.push(Shape::convex_polygon(pts, col, Stroke::NONE));
                }
                let width = (0.016 * card[0] * b.scale / env.ppp).max(0.8);
                for side in [-1.0f32, 1.0] {
                    let line: Vec<Pos2> = (0..=6)
                        .map(|i| {
                            let t = i as f32 / 6.0;
                            pt(side * (0.02 + 0.16 * t * t), -0.32 - 0.24 * t)
                        })
                        .collect();
                    let tip = *line.last().unwrap_or(&Pos2::ZERO);
                    bodies.push(Shape::line(line, Stroke::new(width, col)));
                    bodies.push(Shape::circle_filled(tip, width * 1.6, col));
                }
            }
            // keep the draw order between butterflies: flush this one's body now
            if !bodies.is_empty() {
                painter.add(Shape::mesh(std::mem::replace(
                    &mut paper,
                    Mesh::with_texture(atlas.tex.id()),
                )));
                painter.extend(bodies.drain(..));
            }
        }
        painter.set(shadow_slot, Shape::mesh(shadows));
        painter.add(Shape::mesh(paper));
    }
}
