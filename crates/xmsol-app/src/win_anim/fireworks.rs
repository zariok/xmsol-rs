//! Fireworks: the board darkens like a night sky, and the cards rise one after another, slowly
//! and turning, towards the middle of the board, trailing sparks. Each one bursts at a random
//! moment near the end of its climb into a firework (one of several kinds, in colours of its
//! suit) and the card itself breaks into tumbling pieces. A finale sends the last cards up
//! together; when the last spark has faded the sky clears and the win prompt follows.
//!
//! Everything glowing is one additive mesh of soft dots (a colour with zero alpha in egui's
//! premultiplied blending adds light); the cards and their pieces are drawn from the card atlas.

use std::f32::consts::{PI, TAU};

use egui::epaint::Vertex;
use egui::{
    Color32, ColorImage, Mesh, Painter, Rect, Shape, TextureHandle, TextureOptions, pos2, vec2,
};

use super::atlas::Atlas;
use super::{AnimState, PaintEnv, Rng, WinAnimInfo, WinAnimation, WinSetup};
use crate::theme::Suit;

pub const INFO: WinAnimInfo = WinAnimInfo {
    id: "fireworks",
    name_key: "app-win-fireworks",
    name: "Fireworks",
    description_key: "app-win-fireworks-desc",
    description: "the board turns to night and the cards rise slowly, trailing sparks, then \
                  burst into fireworks in the colours of their suits",
    make,
};

fn make() -> Box<dyn WinAnimation> {
    Box::new(Fireworks::default())
}

/// Seconds of launches per card, and the shortest and longest show (before the finale ends).
const SHOW_PER_CARD: f32 = 0.2;
const SHOW_MIN: f32 = 5.0;
const SHOW_MAX: f32 = 16.0;
/// Share of the cards that go up together at the end, over [`FINALE_SPAN`] seconds.
const FINALE_SHARE: f32 = 0.2;
const FINALE_SPAN: f32 = 1.4;
/// Seconds a card takes to climb to its burst point.
pub const CLIMB: (f32, f32) = (1.8, 2.8);
/// A card bursts this far through its climb (as a share of the climb time).
const BURST_AT: (f32, f32) = (0.8, 1.0);
/// Size of a card at the top of its climb.
const TOP_SCALE: f32 = 0.45;
/// Where the bursts are: a share of the board, from the top-left.
const SKY: Rect = Rect {
    min: pos2(0.2, 0.15),
    max: pos2(0.8, 0.6),
};
/// Burst radius as a share of the board's shorter side.
const RADIUS: (f32, f32) = (0.26, 0.38);
/// Slowing of the sparks (1/s), and their fall (shares of the board's shorter side per s²).
const DRAG: f32 = 1.6;
const GRAVITY: f32 = 0.3;
/// Sparks a climbing card trails per second.
const TRAIL_RATE: f32 = 80.0;
/// How dark the sky gets (alpha of black over the board), and how fast it darkens and clears.
const NIGHT: f32 = 215.0;
const DUSK: f32 = 0.9;
pub const DAWN: f32 = 0.9;
/// No more sparks than this at once.
const MAX_SPARKS: usize = 30_000;
/// Rows and columns of pieces a card breaks into.
const SHARDS: (usize, usize) = (3, 2);
/// Seconds after the last launch by which the animation is ended regardless.
const CAP_AFTER: f32 = 12.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Burst {
    /// A ball of sparks.
    Peony,
    /// A ball of long, streaking sparks that twinkle.
    Chrysanthemum,
    /// Golden trails that droop and hang.
    Willow,
    /// A tilted ring.
    Ring,
    /// A few stars that each split into four.
    Crossette,
    /// Sparks that end in crackling pops.
    Crackle,
    /// The card's suit drawn in sparks.
    Suit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Waiting,
    Climbing,
    Burst,
}

pub struct Rocket {
    pub card: usize,
    /// Seconds from the start.
    pub launch: f32,
    pub climb: f32,
    /// Seconds after the launch at which it bursts.
    pub burst_after: f32,
    pub stage: Stage,
    pub burst: Burst,
    /// Centre of the card on the board, in pixels.
    pub pos: [f32; 2],
    pub angle: f32,
    pub scale: f32,
    from: [f32; 2],
    ctrl: [f32; 2],
    to: [f32; 2],
    spin: f32,
    radius: f32,
    colors: [[u8; 3]; 2],
    suit: Suit,
    trail_due: f32,
}

#[derive(Clone, Copy)]
enum Kind {
    Plain,
    /// Flickers.
    Glitter,
    /// Pops into small white sparks when it dies.
    Crackle,
    /// Splits into four when it dies.
    Comet,
}

#[derive(Clone, Copy)]
struct Spark {
    pos: [f32; 2],
    vel: [f32; 2],
    age: f32,
    life: f32,
    /// Diameter of its glow in pixels.
    size: f32,
    color: [u8; 3],
    /// Colour it turns to by the end of its life.
    fade_to: [u8; 3],
    drag: f32,
    gravity: f32,
    /// Seconds of motion its streak shows.
    streak: f32,
    kind: Kind,
    id: u32,
}

/// A piece of a burst card.
struct Shard {
    card: usize,
    /// Its part of the card, `0..1`.
    part: Rect,
    pos: [f32; 2],
    vel: [f32; 2],
    angle: f32,
    spin: f32,
    tumble: f32,
    tumble_rate: f32,
    age: f32,
    life: f32,
    /// Card size in pixels at the moment it broke.
    card_size: [f32; 2],
}

/// A flash of light where a card burst.
struct Flash {
    pos: [f32; 2],
    age: f32,
    size: f32,
    color: [u8; 3],
}

#[derive(Default)]
pub struct Fireworks {
    setup: Option<WinSetup>,
    rockets: Vec<Rocket>,
    sparks: Vec<Spark>,
    shards: Vec<Shard>,
    flashes: Vec<Flash>,
    time: f32,
    /// When the last spark had gone and the sky began to clear.
    dawn_at: Option<f32>,
    state: Option<AnimState>,
    rng: Option<Rng>,
    next_id: u32,
    atlas: Option<Atlas>,
    glow: Option<TextureHandle>,
}

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

fn lerp(a: [f32; 2], b: [f32; 2], t: f32) -> [f32; 2] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
}

fn bezier(a: [f32; 2], c: [f32; 2], b: [f32; 2], t: f32) -> [f32; 2] {
    lerp(lerp(a, c, t), lerp(c, b, t), t)
}

/// Cheap integer hash to `0..1`.
fn hash01(mut x: u32) -> f32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^= x >> 16;
    (x >> 8) as f32 / (1u32 << 24) as f32
}

/// Launch times for `n` cards, in order: scattered over the show, then a finale.
pub fn launch_times(n: usize, rng: &mut Rng) -> Vec<f32> {
    if n == 0 {
        return vec![];
    }
    let show = (SHOW_PER_CARD * n as f32).clamp(SHOW_MIN, SHOW_MAX);
    let finale = if n >= 10 {
        (n as f32 * FINALE_SHARE).round() as usize
    } else {
        0
    };
    let main_end = show - FINALE_SPAN;
    let mut main: Vec<f32> = (0..n - finale)
        .map(|i| {
            if i == 0 {
                0.0
            } else {
                rng.range(0.0, main_end)
            }
        })
        .collect();
    main.sort_by(f32::total_cmp);
    let mut fin: Vec<f32> = (0..finale)
        .map(|_| main_end + rng.range(0.0, FINALE_SPAN))
        .collect();
    fin.sort_by(f32::total_cmp);
    main.extend(fin);
    main
}

fn palette(suit: Suit, rng: &mut Rng) -> [[u8; 3]; 2] {
    const WARM: [[u8; 3]; 6] = [
        [255, 60, 60],
        [255, 110, 170],
        [255, 190, 70],
        [255, 130, 40],
        [255, 235, 210],
        [230, 70, 255],
    ];
    const COOL: [[u8; 3]; 6] = [
        [80, 150, 255],
        [70, 255, 140],
        [170, 110, 255],
        [90, 240, 255],
        [225, 230, 255],
        [255, 220, 120],
    ];
    let set = if matches!(suit, Suit::Heart | Suit::Diamond) {
        &WARM
    } else {
        &COOL
    };
    let a = set[rng.below(set.len())];
    let b = if rng.unit() < 0.45 {
        a
    } else {
        set[rng.below(set.len())]
    };
    [a, b]
}

fn pick_burst(rank: u8, rng: &mut Rng) -> Burst {
    // aces and court cards like to show their suit
    if (rank == 1 || rank >= 11) && rng.unit() < 0.4 {
        return Burst::Suit;
    }
    const WEIGHTS: [(Burst, f32); 7] = [
        (Burst::Peony, 24.0),
        (Burst::Chrysanthemum, 20.0),
        (Burst::Willow, 12.0),
        (Burst::Ring, 12.0),
        (Burst::Crossette, 12.0),
        (Burst::Crackle, 12.0),
        (Burst::Suit, 6.0),
    ];
    let total: f32 = WEIGHTS.iter().map(|w| w.1).sum();
    let mut r = rng.range(0.0, total);
    for (b, w) in WEIGHTS {
        if r < w {
            return b;
        }
        r -= w;
    }
    Burst::Peony
}

/// Points on the outline of a suit symbol, about the unit circle (y down).
pub fn suit_outline(suit: Suit, n: usize) -> Vec<[f32; 2]> {
    let heart = |t: f32| {
        let s = t.sin();
        [
            16.0 * s * s * s / 17.0,
            -(13.0 * t.cos() - 5.0 * (2.0 * t).cos() - 2.0 * (3.0 * t).cos() - (4.0 * t).cos())
                / 17.0
                - 0.15,
        ]
    };
    let mut out = Vec::with_capacity(n);
    match suit {
        Suit::Heart => {
            for i in 0..n {
                out.push(heart(i as f32 / n as f32 * TAU));
            }
        }
        Suit::Diamond => {
            let c = [[0.0, -1.0], [0.68, 0.0], [0.0, 1.0], [-0.68, 0.0]];
            for i in 0..n {
                let t = i as f32 / n as f32 * 4.0;
                let k = t as usize % 4;
                out.push(lerp(c[k], c[(k + 1) % 4], t.fract()));
            }
        }
        Suit::Spade | Suit::Club => {
            let stem = n / 6;
            let body = n - stem;
            if suit == Suit::Spade {
                for i in 0..body {
                    let [x, y] = heart(i as f32 / body as f32 * TAU);
                    out.push([x * 0.85, -y * 0.85 + 0.05]);
                }
            } else {
                let lobes = [[0.0, -0.5], [-0.45, 0.05], [0.45, 0.05]];
                for i in 0..body {
                    let c = lobes[i % 3];
                    let a = (i / 3) as f32 / (body / 3).max(1) as f32 * TAU;
                    out.push([c[0] + 0.36 * a.cos(), c[1] + 0.36 * a.sin()]);
                }
            }
            for i in 0..stem {
                let t = i as f32 / stem.max(1) as f32;
                out.push([(t - 0.5) * 0.5 * t, 0.35 + 0.6 * t]);
            }
        }
    }
    out
}

impl Fireworks {
    pub fn rockets(&self) -> &[Rocket] {
        &self.rockets
    }

    pub fn spark_count(&self) -> usize {
        self.sparks.len()
    }

    pub fn shard_count(&self) -> usize {
        self.shards.len()
    }

    pub fn time(&self) -> f32 {
        self.time
    }

    /// The time after which the animation is ended regardless.
    pub fn cap(&self) -> f32 {
        self.rockets.last().map_or(0.0, |r| r.launch) + CLIMB.1 + CAP_AFTER
    }

    /// How dark the sky is now, `0..1`.
    pub fn night(&self) -> f32 {
        let dusk = smooth(self.time / DUSK);
        let dawn = self
            .dawn_at
            .map_or(1.0, |d| 1.0 - smooth((self.time - d) / DAWN));
        dusk * dawn
    }

    fn sizes(&self) -> ([f32; 2], [f32; 2]) {
        let s = self.setup.as_ref().expect("started");
        (
            [s.canvas_px[0] as f32, s.canvas_px[1] as f32],
            [s.card_px[0] as f32, s.card_px[1] as f32],
        )
    }

    fn spark(&mut self, mut s: Spark) {
        if self.sparks.len() < MAX_SPARKS {
            s.id = self.next_id;
            self.next_id = self.next_id.wrapping_add(1);
            self.sparks.push(s);
        }
    }

    /// Burst rocket `i`: sparks, a flash and the card's pieces.
    fn burst(&mut self, i: usize) {
        let (canvas, card) = self.sizes();
        let short = canvas[0].min(canvas[1]);
        let mut rng = self.rng.take().expect("started");
        let r = &self.rockets[i];
        let (pos, radius, colors, kind, suit) = (r.pos, r.radius, r.colors, r.burst, r.suit);
        let (angle, scale, card_i) = (r.angle, r.scale, r.card);
        let v0 = radius * DRAG;
        let g = GRAVITY * short;
        let dot = (0.034 * short).max(8.0);
        let base = Spark {
            pos,
            vel: [0.0, 0.0],
            age: 0.0,
            life: 1.5,
            size: dot,
            color: colors[0],
            fade_to: colors[1],
            drag: DRAG,
            gravity: g,
            streak: 0.05,
            kind: Kind::Plain,
            id: 0,
        };
        // a random direction in a ball, seen from the front: dense in the middle like the real thing
        let ball = |rng: &mut Rng| {
            let z = rng.range(-1.0, 1.0);
            let a = rng.range(0.0, TAU);
            let r = (1.0 - z * z).sqrt();
            [r * a.cos(), r * a.sin()]
        };
        match kind {
            Burst::Peony | Burst::Chrysanthemum | Burst::Crackle => {
                let n = 70 + rng.below(40);
                for k in 0..n {
                    let d = ball(&mut rng);
                    let sp = v0 * rng.range(0.85, 1.05);
                    let mut s = base;
                    s.vel = [d[0] * sp, d[1] * sp];
                    s.life = rng.range(1.2, 1.8);
                    s.color = colors[k % 2];
                    match kind {
                        Burst::Chrysanthemum => {
                            s.streak = 0.16;
                            s.kind = Kind::Glitter;
                            s.fade_to = [255, 200, 120];
                        }
                        Burst::Crackle => {
                            s.kind = Kind::Crackle;
                            s.life = rng.range(0.9, 1.3);
                            s.fade_to = [255, 240, 200];
                        }
                        _ => {}
                    }
                    self.spark(s);
                }
            }
            Burst::Willow => {
                let n = 60 + rng.below(30);
                for _ in 0..n {
                    let d = ball(&mut rng);
                    let sp = v0 * rng.range(0.8, 1.1) * 1.3;
                    let mut s = base;
                    s.vel = [d[0] * sp, d[1] * sp];
                    s.drag = DRAG * 1.4;
                    s.gravity = g * 1.6;
                    s.life = rng.range(2.4, 3.2);
                    s.color = [255, 200, 90];
                    s.fade_to = [190, 90, 20];
                    s.streak = 0.3;
                    s.size = dot * 0.8;
                    s.kind = Kind::Glitter;
                    self.spark(s);
                }
            }
            Burst::Ring => {
                let n = 48 + rng.below(16);
                let tilt = rng.range(0.25, 1.0);
                let turn = rng.range(0.0, PI);
                let (st, ct) = turn.sin_cos();
                for k in 0..n {
                    let a = k as f32 / n as f32 * TAU;
                    let (x, y) = (a.cos(), a.sin() * tilt);
                    let d = [x * ct - y * st, x * st + y * ct];
                    let mut s = base;
                    s.vel = [d[0] * v0, d[1] * v0];
                    s.life = rng.range(1.3, 1.7);
                    s.size = dot * 1.1;
                    self.spark(s);
                }
                // a few in the middle
                for _ in 0..12 {
                    let d = ball(&mut rng);
                    let mut s = base;
                    s.vel = [d[0] * v0 * 0.3, d[1] * v0 * 0.3];
                    s.color = colors[1];
                    s.kind = Kind::Glitter;
                    self.spark(s);
                }
            }
            Burst::Crossette => {
                let n = 6 + rng.below(3);
                let a0 = rng.range(0.0, TAU);
                for k in 0..n {
                    let a = a0 + k as f32 / n as f32 * TAU;
                    let mut s = base;
                    s.vel = [a.cos() * v0 * 0.75, a.sin() * v0 * 0.75];
                    s.life = rng.range(0.55, 0.7);
                    s.size = dot * 1.4;
                    s.streak = 0.12;
                    s.kind = Kind::Comet;
                    s.fade_to = colors[0];
                    self.spark(s);
                }
            }
            Burst::Suit => {
                let pts = suit_outline(suit, 90);
                let red = matches!(suit, Suit::Heart | Suit::Diamond);
                let color = if red { [255, 70, 80] } else { [200, 215, 255] };
                for (k, p) in pts.iter().enumerate() {
                    let mut s = base;
                    let sp = v0 * 0.95;
                    s.vel = [p[0] * sp, p[1] * sp];
                    // a gentle fall keeps the shape
                    s.gravity = g * 0.35;
                    s.life = rng.range(1.6, 1.9);
                    s.color = if k % 5 == 0 { [255, 255, 255] } else { color };
                    s.fade_to = color;
                    s.streak = 0.02;
                    self.spark(s);
                }
            }
        }
        self.flashes.push(Flash {
            pos,
            age: 0.0,
            size: radius * 1.6,
            color: colors[0],
        });
        // the card breaks into pieces that tumble away
        let size = [card[0] * scale, card[1] * scale];
        let (sa, ca) = angle.sin_cos();
        let (rows, cols) = SHARDS;
        for row in 0..rows {
            for col in 0..cols {
                let u0 = col as f32 / cols as f32;
                let v0p = row as f32 / rows as f32;
                let part = Rect::from_min_max(
                    pos2(u0, v0p),
                    pos2(u0 + 1.0 / cols as f32, v0p + 1.0 / rows as f32),
                );
                let off = [
                    (part.center().x - 0.5) * size[0],
                    (part.center().y - 0.5) * size[1],
                ];
                let off = [off[0] * ca - off[1] * sa, off[0] * sa + off[1] * ca];
                let out = [off[0] / size[0].max(1.0), off[1] / size[1].max(1.0)];
                let sp = v0 * rng.range(0.25, 0.55);
                self.shards.push(Shard {
                    card: card_i,
                    part,
                    pos: [pos[0] + off[0], pos[1] + off[1]],
                    vel: [
                        out[0] * sp * 2.0 + rng.range(-0.15, 0.15) * v0,
                        out[1] * sp * 2.0 + rng.range(-0.25, 0.05) * v0,
                    ],
                    angle,
                    spin: rng.range(-6.0, 6.0),
                    tumble: rng.range(0.0, TAU),
                    tumble_rate: rng.range(4.0, 9.0),
                    age: 0.0,
                    life: rng.range(0.7, 1.1),
                    card_size: size,
                });
            }
        }
        self.rng = Some(rng);
    }

    fn step_sparks(&mut self, dt: f32) {
        let mut born: Vec<Spark> = Vec::new();
        let mut rng = self.rng.take().expect("started");
        self.sparks.retain_mut(|s| {
            s.age += dt;
            let k = (-s.drag * dt).exp();
            s.vel = [s.vel[0] * k, s.vel[1] * k + s.gravity * dt];
            s.pos = [s.pos[0] + s.vel[0] * dt, s.pos[1] + s.vel[1] * dt];
            if s.age < s.life {
                return true;
            }
            match s.kind {
                Kind::Crackle => {
                    for _ in 0..3 {
                        let a = rng.range(0.0, TAU);
                        let sp = rng.range(20.0, 60.0) * s.size / 8.0;
                        born.push(Spark {
                            vel: [a.cos() * sp, a.sin() * sp],
                            age: 0.0,
                            life: rng.range(0.08, 0.2),
                            size: s.size * 0.7,
                            color: [255, 250, 235],
                            fade_to: [255, 220, 160],
                            streak: 0.0,
                            kind: Kind::Plain,
                            ..*s
                        });
                    }
                }
                Kind::Comet => {
                    let a0 = rng.range(0.0, PI / 2.0);
                    let sp = (s.vel[0].hypot(s.vel[1]) * 1.6).max(s.size * 15.0);
                    for k in 0..4 {
                        let a = a0 + k as f32 * PI / 2.0;
                        born.push(Spark {
                            vel: [s.vel[0] * 0.3 + a.cos() * sp, s.vel[1] * 0.3 + a.sin() * sp],
                            age: 0.0,
                            life: rng.range(0.7, 1.0),
                            size: s.size * 0.75,
                            streak: 0.1,
                            kind: Kind::Glitter,
                            color: s.fade_to,
                            fade_to: [255, 240, 210],
                            ..*s
                        });
                    }
                }
                _ => {}
            }
            false
        });
        self.rng = Some(rng);
        for s in born {
            self.spark(s);
        }
        let (canvas, _) = self.sizes();
        let g = GRAVITY * canvas[0].min(canvas[1]) * 1.5;
        self.shards.retain_mut(|p| {
            p.age += dt;
            let k = (-0.8 * dt).exp();
            p.vel = [p.vel[0] * k, p.vel[1] * k + g * dt];
            p.pos = [p.pos[0] + p.vel[0] * dt, p.pos[1] + p.vel[1] * dt];
            p.angle += p.spin * dt;
            p.tumble += p.tumble_rate * dt;
            p.age < p.life
        });
        self.flashes.retain_mut(|f| {
            f.age += dt;
            f.age < 0.45
        });
    }
}

impl WinAnimation for Fireworks {
    fn id(&self) -> &'static str {
        INFO.id
    }

    fn start(&mut self, setup: WinSetup) {
        let canvas = [setup.canvas_px[0] as f32, setup.canvas_px[1] as f32];
        let [cw, ch] = [setup.card_px[0] as f32, setup.card_px[1] as f32];
        let short = canvas[0].min(canvas[1]);
        let mut rng = Rng::new(u64::from(setup.seed) ^ 0xf12e_3047);
        let times = launch_times(setup.cards.len(), &mut rng);
        self.rockets = setup
            .cards
            .iter()
            .enumerate()
            .map(|(i, c)| {
                let from = [c.pos_px[0] + cw / 2.0, c.pos_px[1] + ch / 2.0];
                let to = [
                    canvas[0] * rng.range(SKY.min.x, SKY.max.x),
                    canvas[1] * rng.range(SKY.min.y, SKY.max.y),
                ];
                // a gentle arc, bowed to one side and a little upwards
                let mid = lerp(from, to, 0.5);
                let d = [to[0] - from[0], to[1] - from[1]];
                let bow = rng.range(-0.3, 0.3);
                let ctrl = [
                    mid[0] - d[1] * bow,
                    mid[1] + d[0] * bow - d[0].hypot(d[1]) * 0.15,
                ];
                let climb = rng.range(CLIMB.0, CLIMB.1);
                Rocket {
                    card: i,
                    launch: times[i],
                    climb,
                    burst_after: climb * rng.range(BURST_AT.0, BURST_AT.1),
                    stage: Stage::Waiting,
                    burst: pick_burst(c.face.rank, &mut rng),
                    pos: from,
                    angle: 0.0,
                    scale: 1.0,
                    from,
                    ctrl,
                    to,
                    spin: rng.range(-1.6, 1.6),
                    radius: short * rng.range(RADIUS.0, RADIUS.1),
                    colors: palette(c.face.suit, &mut rng),
                    suit: c.face.suit,
                    trail_due: 0.0,
                }
            })
            .collect();
        self.sparks.clear();
        self.shards.clear();
        self.flashes.clear();
        self.rng = Some(rng);
        self.setup = Some(setup);
        self.time = 0.0;
        self.dawn_at = None;
        self.next_id = 0;
        self.state = Some(AnimState::Running);
        self.atlas = None;
    }

    fn step(&mut self, dt: f32) -> AnimState {
        if self.setup.is_none() || self.state == Some(AnimState::Finished) {
            return AnimState::Finished;
        }
        self.time += dt;
        let (canvas, _) = self.sizes();
        let short = canvas[0].min(canvas[1]);
        let mut to_burst = Vec::new();
        let mut trail = Vec::new();
        for (i, r) in self.rockets.iter_mut().enumerate() {
            let t = self.time - r.launch;
            if t < 0.0 || r.stage == Stage::Burst {
                continue;
            }
            r.stage = Stage::Climbing;
            // eases out of the pile and slows towards the top, like a rocket coasting
            let s = |t: f32| {
                let x = (t / r.climb).clamp(0.0, 1.0);
                1.0 - (1.0 - x).powf(1.8) * (1.0 - 0.6 * x * (1.0 - x))
            };
            let prev = r.pos;
            r.pos = bezier(r.from, r.ctrl, r.to, s(t));
            r.angle = r.spin * t * (0.4 + 0.6 * (t / r.climb).min(1.0));
            r.scale = 1.0 + (TOP_SCALE - 1.0) * smooth(t / r.climb);
            if t >= r.burst_after {
                r.stage = Stage::Burst;
                to_burst.push(i);
                continue;
            }
            // sparks trail behind the climbing card
            r.trail_due += TRAIL_RATE * dt;
            let vel = [(r.pos[0] - prev[0]) / dt, (r.pos[1] - prev[1]) / dt];
            while r.trail_due >= 1.0 {
                r.trail_due -= 1.0;
                trail.push((r.pos, vel, r.scale));
            }
        }
        if !trail.is_empty() {
            let (_, card) = self.sizes();
            let mut rng = self.rng.take().expect("started");
            let mut new = Vec::with_capacity(trail.len());
            for (pos, vel, scale) in trail {
                let along = rng.range(0.0, 0.4);
                let jit = [rng.range(-0.25, 0.25), rng.range(-0.25, 0.25)];
                let spark = Spark {
                    pos: [
                        pos[0] - vel[0] * 0.02 + jit[0] * card[0] * scale,
                        pos[1] - vel[1] * 0.02 + jit[1] * card[1] * scale,
                    ],
                    vel: [
                        -vel[0] * along + rng.range(-0.05, 0.05) * short,
                        -vel[1] * along + rng.range(-0.05, 0.02) * short,
                    ],
                    age: 0.0,
                    life: rng.range(0.45, 0.9),
                    size: (0.024 * short).max(6.0),
                    color: [255, 235, 180],
                    fade_to: [255, 140, 40],
                    drag: 2.0,
                    gravity: GRAVITY * short * 0.8,
                    streak: 0.0,
                    kind: Kind::Glitter,
                    id: 0,
                };
                new.push(spark);
            }
            self.rng = Some(rng);
            for spark in new {
                self.spark(spark);
            }
        }
        for i in to_burst {
            self.burst(i);
        }
        self.step_sparks(dt);
        let all_burst = self.rockets.iter().all(|r| r.stage == Stage::Burst);
        if all_burst && self.sparks.is_empty() && self.shards.is_empty() && self.dawn_at.is_none() {
            self.dawn_at = Some(self.time);
        }
        let dawn_done = self.dawn_at.is_some_and(|d| self.time >= d + DAWN);
        if dawn_done || self.time >= self.cap() {
            for r in &mut self.rockets {
                r.stage = Stage::Burst;
            }
            self.sparks.clear();
            self.shards.clear();
            self.flashes.clear();
            self.state = Some(AnimState::Finished);
        }
        self.state.unwrap_or(AnimState::Running)
    }

    fn launched(&self) -> usize {
        self.rockets
            .iter()
            .filter(|r| self.time >= r.launch)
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
                .map(|s| Atlas::build(env.ctx, s, "xmsol-win-fireworks"));
        }
        let glow = self
            .glow
            .get_or_insert_with(|| {
                env.ctx
                    .load_texture("xmsol-win-glow", glow_image(64), TextureOptions::LINEAR)
            })
            .id();
        let (Some(setup), Some(atlas)) = (&self.setup, &self.atlas) else {
            return;
        };
        let canvas = [setup.canvas_px[0] as f32, setup.canvas_px[1] as f32];
        let card = [setup.card_px[0] as f32, setup.card_px[1] as f32];
        let ppp = env.ppp;
        let to_pt = |p: [f32; 2]| env.origin + vec2(p[0], p[1]) / ppp;

        // the night sky
        let night = self.night();
        if night > 0.0 {
            painter.rect_filled(
                Rect::from_min_size(env.origin, vec2(canvas[0], canvas[1]) / ppp),
                0.0,
                Color32::from_rgba_unmultiplied(4, 6, 22, (NIGHT * night) as u8),
            );
        }

        let mut light = Mesh::with_texture(glow);
        // an additive dot: premultiplied colour with zero alpha
        let mut dot = |c: [f32; 2], dir: [f32; 2], len: f32, width: f32, rgb: [u8; 3], b: f32| {
            let b = b.clamp(0.0, 1.0);
            let col = Color32::from_rgba_premultiplied(
                (rgb[0] as f32 * b) as u8,
                (rgb[1] as f32 * b) as u8,
                (rgb[2] as f32 * b) as u8,
                0,
            );
            let (hl, hw) = (len.max(width) / 2.0, width / 2.0);
            let ax = [dir[0] * hl, dir[1] * hl];
            let ay = [-dir[1] * hw, dir[0] * hw];
            let base = light.vertices.len() as u32;
            for (u, v, sx, sy) in [
                (0.0, 0.0, -1.0, -1.0),
                (1.0, 0.0, 1.0, -1.0),
                (1.0, 1.0, 1.0, 1.0),
                (0.0, 1.0, -1.0, 1.0),
            ] {
                light.vertices.push(Vertex {
                    pos: to_pt([
                        c[0] + ax[0] * sx + ay[0] * sy,
                        c[1] + ax[1] * sx + ay[1] * sy,
                    ]),
                    uv: pos2(u, v),
                    color: col,
                });
            }
            light.add_triangle(base, base + 1, base + 2);
            light.add_triangle(base, base + 2, base + 3);
        };

        for f in &self.flashes {
            let k = 1.0 - f.age / 0.45;
            let c = [
                ((f.color[0] as u16 + 255) / 2) as u8,
                ((f.color[1] as u16 + 255) / 2) as u8,
                ((f.color[2] as u16 + 255) / 2) as u8,
            ];
            dot(f.pos, [1.0, 0.0], f.size, f.size, c, 0.55 * k * k);
        }
        for s in &self.sparks {
            let x = s.age / s.life;
            let mut b = 1.0 - x * x * x;
            if matches!(s.kind, Kind::Glitter) && x > 0.3 {
                // a twinkle that changes about 20 times a second
                let tick = (s.age * 20.0) as u32;
                b *= 0.35 + 0.65 * hash01(s.id.wrapping_mul(7919) ^ tick);
            }
            let m = smooth(x);
            let rgb = [0, 1, 2]
                .map(|i| (s.color[i] as f32 + (s.fade_to[i] as f32 - s.color[i] as f32) * m) as u8);
            let speed = s.vel[0].hypot(s.vel[1]);
            let dir = if speed > 1e-3 {
                [s.vel[0] / speed, s.vel[1] / speed]
            } else {
                [1.0, 0.0]
            };
            let len = s.size + speed * s.streak;
            let back = [
                s.pos[0] - dir[0] * speed * s.streak / 2.0,
                s.pos[1] - dir[1] * speed * s.streak / 2.0,
            ];
            dot(back, dir, len, s.size, rgb, b);
        }
        // a warm glow around each climbing card
        for r in &self.rockets {
            if r.stage == Stage::Climbing {
                let w = card[1] * r.scale * 1.7;
                dot(r.pos, [1.0, 0.0], w, w, [255, 190, 110], 0.22);
            }
        }
        painter.add(Shape::mesh(light));

        // the cards and their pieces
        let mut paper = Mesh::with_texture(atlas.tex.id());
        let mut quad =
            |c: [f32; 2], size: [f32; 2], angle: f32, uv: Rect, alpha: f32, shade: f32| {
                let (sa, ca) = angle.sin_cos();
                let (hw, hh) = (size[0] / 2.0, size[1] / 2.0);
                let a = (alpha.clamp(0.0, 1.0) * 255.0) as u8;
                let g = (shade.clamp(0.0, 1.0) * a as f32) as u8;
                let col = Color32::from_rgba_premultiplied(g, g, g, a);
                let base = paper.vertices.len() as u32;
                for (u, v) in [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)] {
                    let (x, y) = ((u * 2.0 - 1.0) * hw, (v * 2.0 - 1.0) * hh);
                    paper.vertices.push(Vertex {
                        pos: to_pt([c[0] + x * ca - y * sa, c[1] + x * sa + y * ca]),
                        uv: pos2(uv.min.x + u * uv.width(), uv.min.y + v * uv.height()),
                        color: col,
                    });
                }
                paper.add_triangle(base, base + 1, base + 2);
                paper.add_triangle(base, base + 2, base + 3);
            };
        for p in &self.shards {
            let face = atlas.cards[p.card];
            let uv = Rect::from_min_max(
                pos2(
                    face.min.x + p.part.min.x * face.width(),
                    face.min.y + p.part.min.y * face.height(),
                ),
                pos2(
                    face.min.x + p.part.max.x * face.width(),
                    face.min.y + p.part.max.y * face.height(),
                ),
            );
            let flip = p.tumble.cos();
            let size = [
                p.card_size[0] * p.part.width() * flip.abs().max(0.08),
                p.card_size[1] * p.part.height(),
            ];
            let fade = 1.0 - smooth((p.age / p.life - 0.5) * 2.0);
            quad(p.pos, size, p.angle, uv, fade, 0.6 + 0.4 * flip.abs());
        }
        for r in &self.rockets {
            if r.stage == Stage::Climbing {
                let size = [card[0] * r.scale, card[1] * r.scale];
                quad(r.pos, size, r.angle, atlas.cards[r.card], 1.0, 1.0);
            }
        }
        painter.add(Shape::mesh(paper));
    }
}

/// A soft round dot: a bright core in a wide, faint halo.
fn glow_image(n: usize) -> ColorImage {
    let mut px = Vec::with_capacity(n * n);
    for y in 0..n {
        for x in 0..n {
            let dx = (x as f32 + 0.5) / n as f32 * 2.0 - 1.0;
            let dy = (y as f32 + 0.5) / n as f32 * 2.0 - 1.0;
            let r2 = dx * dx + dy * dy;
            let v = (-(r2 / 0.03)).exp() + 0.45 * (-(r2 / 0.18)).exp();
            let edge = (1.0 - r2).clamp(0.0, 1.0);
            let v = (v * edge * 255.0).min(255.0) as u8;
            px.push(Color32::from_rgba_premultiplied(v, v, v, v));
        }
    }
    ColorImage::new([n, n], px)
}
