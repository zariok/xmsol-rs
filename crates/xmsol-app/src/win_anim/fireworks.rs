//! Fireworks: the board darkens like a night sky and the cards are fired as shells. While night
//! falls, all cards go from their piles to launch spots along the bottom of the board, fold into
//! paper rockets as they arrive, and wait there. From then on they only go up: each climbs slowly,
//! far off into the background, with sparks pouring from its tail, and bursts into the shape of its suit: outlined, filled, in nested rings, as streaking chrysanthemum stars, drooping willow, crackle or crossette, in
//! one colour, alternating colours, a colour change or a rainbow. The card itself breaks into
//! tumbling pieces.
//!
//! The show is built from sequences taken from real displays (opening shells, mirrored pairs,
//! a chase across the sky, a fan, a ladder, a willow curtain, a crackling front), starting
//! slowly with long pauses and coming faster as it goes, into a grand finale and a last salute.
//! When the last spark has faded the sky clears and the win prompt follows.
//!
//! Everything glowing is one additive mesh of soft dots (a colour with zero alpha in egui's
//! premultiplied blending adds light); the cards and their pieces are drawn from the card atlas.

use std::f32::consts::{PI, TAU};

use egui::epaint::Vertex;
use egui::{
    Color32, ColorImage, Mesh, Painter, Rect, Shape, TextureHandle, TextureOptions, pos2, vec2,
};

use super::atlas::Atlas;
use super::paper::{self, Facet};
use super::{AnimState, PaintEnv, Rng, WinAnimInfo, WinAnimation, WinSetup};
use crate::theme::Suit;

pub const INFO: WinAnimInfo = WinAnimInfo {
    id: "fireworks",
    name_key: "app-win-fireworks",
    name: "Fireworks",
    description_key: "app-win-fireworks-desc",
    description: "the board turns to night, the cards fold into paper rockets and are fired into \
                  the sky, bursting into their suits in every colour, faster and faster up to a \
                  grand finale",
    make,
};

fn make() -> Box<dyn WinAnimation> {
    Box::new(Fireworks::default())
}

/// Seconds a card takes to go from its pile to its launch spot.
pub const DROP: f32 = 0.8;
/// Seconds between the first and the last card leaving the piles.
const DROP_SPREAD: f32 = 0.6;
/// A card starts to fold this long after it left its pile, and takes this long.
const FOLD_AT: f32 = 0.5;
pub const FOLD: f32 = 0.9;
/// When the first shell is fired: all cards are down and folded, and it is night.
pub const GATHER: f32 = FOLD_AT + FOLD + DROP_SPREAD + 0.2;
/// Brightness of the cards waiting at the bottom in the dark.
const WAIT_SHADE: f32 = 0.5;
/// Seconds before its launch in which a card lights up.
const LIGHT_UP: f32 = 0.25;
/// Seconds a shell takes to climb from its launch spot to its burst.
pub const CLIMB: (f32, f32) = (1.6, 2.2);
/// Most cards used by the sequences before the finale; the rest go into the finale.
const MAIN_MAX: usize = 30;
/// Least share of the cards kept for the finale.
const FINALE_SHARE: f32 = 0.25;
/// Pause between two sequences at the start of the show and just before the finale.
pub const PAUSE: (f32, f32) = (2.0, 0.6);
/// Length of the finale for `n` of its shells: `base + per * n`, at most `max`.
const FINALE_LEN: (f32, f32, f32) = (2.5, 0.03, 8.0);
/// Shells fired together in the closing salute.
const SALUTE: usize = 5;
/// Size of a card at its launch spot and at the top of its climb, far away in the background.
pub const PAD_SCALE: f32 = 0.75;
pub const TOP_SCALE: f32 = 0.14;
/// Size of the card whose pieces fly out of a burst.
const SHARD_SCALE: f32 = 0.28;
/// The sparks of a tail get smaller with their rocket, but not below this share.
const TRAIL_MIN: f32 = 0.3;
/// Where the bursts are: a share of the board, from the top-left.
pub const SKY: Rect = Rect {
    min: pos2(0.12, 0.1),
    max: pos2(0.88, 0.58),
};
/// Slowing of the sparks (1/s), and their fall (shares of the board's shorter side per s²).
const DRAG: f32 = 1.6;
const GRAVITY: f32 = 0.3;
/// Sparks a climbing card pours out of its bottom edge per second.
const TRAIL_RATE: f32 = 130.0;
/// How dark the sky gets (alpha over the board), and how fast it darkens and clears.
const NIGHT: f32 = 215.0;
const DUSK: f32 = DROP + DROP_SPREAD;
pub const DAWN: f32 = 0.9;
/// No more sparks than this at once.
const MAX_SPARKS: usize = 40_000;
/// Rows and columns of pieces a card breaks into.
const SHARDS: (usize, usize) = (3, 2);
/// Seconds after the last burst by which the animation is ended regardless.
const CAP_AFTER: f32 = 9.0;

/// How a suit is drawn in sparks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Style {
    /// The outline of the suit.
    Outline,
    /// The whole suit filled with stars.
    Filled,
    /// The outline with a smaller one inside, in another colour.
    Double,
    /// The outline in long streaking stars that turn to glittering gold (chrysanthemum).
    Streak,
    /// The outline in gold stars that droop and hang (willow).
    Willow,
    /// The outline in stars that end in crackling pops.
    Crackle,
    /// The outline in a few bright stars that each split into four (crossette).
    Crossette,
    /// The outline round a bright ball in the middle (pistil).
    Pistil,
}

/// How a burst is coloured.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Colors {
    Solid,
    Alternating,
    Rainbow,
    /// One colour turning into another.
    Change,
    /// One colour with silver tips.
    SilverTips,
}

/// The kind of sequence a shell belongs to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Sequence {
    /// One big shell on its own.
    Opening,
    /// Two shells bursting together, mirrored about the middle.
    MirrorPair,
    /// A row of small shells bursting one after another across the sky.
    Chase,
    /// Shells from one launch spot bursting together in an arc.
    Fan,
    /// Shells from one launch spot bursting one above the other.
    Ladder,
    /// A row of willows hanging together.
    WillowCurtain,
    /// A row of crackling shells together.
    CracklingFront,
    /// The barrage at the end, faster and faster.
    Finale,
    /// The last shells, all together.
    Salute,
}

/// One shell of the show, before cards are given to them.
#[derive(Clone, Debug)]
pub struct Slot {
    pub launch: f32,
    pub burst_time: f32,
    /// Launch spot and burst point, in pixels.
    pub pad: [f32; 2],
    pub at: [f32; 2],
    pub style: Style,
    pub colors: Colors,
    pub palette: [[u8; 3]; 2],
    /// Starting hue of a rainbow, `0..1`.
    pub hue: f32,
    pub radius: f32,
    pub sequence: Sequence,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Waiting,
    Dropping,
    /// Waiting at its launch spot.
    Ready,
    Climbing,
    Burst,
}

pub struct Rocket {
    pub card: usize,
    pub slot: Slot,
    /// When the card leaves its pile.
    pub leaves: f32,
    pub stage: Stage,
    /// Centre of the card on the board, in pixels.
    pub pos: [f32; 2],
    pub angle: f32,
    pub scale: f32,
    pub suit: Suit,
    from: [f32; 2],
    climb_ctrl: [f32; 2],
    trail_due: f32,
}

impl Rocket {
    /// How far the card is folded, 0 to 1.
    pub fn folded(&self, time: f32) -> f32 {
        ((time - self.leaves - FOLD_AT) / FOLD).clamp(0.0, 1.0)
    }

    /// The way it points `x` (0 to 1) along its climb: up is 0, growing clockwise.
    fn pointing(&self, x: f32) -> f32 {
        let (a, c, b) = (self.slot.pad, self.climb_ctrl, self.slot.at);
        let d = [0, 1].map(|k| (c[k] - a[k]) * (1.0 - x) + (b[k] - c[k]) * x);
        d[0].atan2(-d[1])
    }

    /// Brightness of the card before it is fired.
    fn wait_shade(&self, time: f32) -> f32 {
        let dim = smooth((time - self.leaves) / DROP);
        let lit = smooth((time - self.slot.launch + LIGHT_UP) / LIGHT_UP);
        1.0 - (1.0 - WAIT_SHADE) * dim * (1.0 - lit)
    }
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

/// A flash of light where a shell burst.
struct Flash {
    pos: [f32; 2],
    age: f32,
    life: f32,
    size: f32,
    color: [u8; 3],
    strength: f32,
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

/// A bright colour of hue `h` (`0..1`, wrapping).
pub fn hue(h: f32) -> [u8; 3] {
    let h = h.rem_euclid(1.0) * 6.0;
    let x = 1.0 - (h % 2.0 - 1.0).abs();
    let (r, g, b) = match h as u32 {
        0 => (1.0, x, 0.0),
        1 => (x, 1.0, 0.0),
        2 => (0.0, 1.0, x),
        3 => (0.0, x, 1.0),
        4 => (x, 0.0, 1.0),
        _ => (1.0, 0.0, x),
    };
    // a little white in it, like burning stars
    [r, g, b].map(|c: f32| (255.0 * (0.25 + 0.75 * c)) as u8)
}

const STAR_COLORS: [[u8; 3]; 10] = [
    [255, 50, 50],
    [255, 140, 30],
    [255, 205, 60],
    [150, 255, 60],
    [40, 230, 120],
    [60, 220, 255],
    [80, 120, 255],
    [175, 85, 255],
    [255, 90, 190],
    [225, 232, 255],
];
const GOLD: [u8; 3] = [255, 200, 90];
const AMBER: [u8; 3] = [200, 95, 20];
const SILVER: [u8; 3] = [255, 252, 240];

fn pick<T: Copy>(w: &[(T, f32)], rng: &mut Rng) -> T {
    let total: f32 = w.iter().map(|x| x.1).sum();
    let mut r = rng.range(0.0, total);
    for &(t, x) in w {
        if r < x {
            return t;
        }
        r -= x;
    }
    w[0].0
}

fn pick_colors(rng: &mut Rng) -> Colors {
    const W: [(Colors, f32); 5] = [
        (Colors::Solid, 20.0),
        (Colors::Alternating, 25.0),
        (Colors::Rainbow, 25.0),
        (Colors::Change, 20.0),
        (Colors::SilverTips, 10.0),
    ];
    pick(&W, rng)
}

fn pick_style(rng: &mut Rng) -> Style {
    const W: [(Style, f32); 8] = [
        (Style::Outline, 18.0),
        (Style::Filled, 14.0),
        (Style::Double, 12.0),
        (Style::Streak, 14.0),
        (Style::Willow, 8.0),
        (Style::Crackle, 10.0),
        (Style::Crossette, 10.0),
        (Style::Pistil, 12.0),
    ];
    pick(&W, rng)
}

fn two_colors(rng: &mut Rng) -> [[u8; 3]; 2] {
    let a = rng.below(STAR_COLORS.len());
    let mut b = rng.below(STAR_COLORS.len() - 1);
    if b >= a {
        b += 1;
    }
    [STAR_COLORS[a], STAR_COLORS[b]]
}

/// The look of one sequence: its shells share it unless the sequence varies it.
#[derive(Clone, Copy)]
struct Look {
    style: Style,
    colors: Colors,
    palette: [[u8; 3]; 2],
    hue: f32,
}

impl Look {
    fn random(rng: &mut Rng) -> Look {
        Look {
            style: pick_style(rng),
            colors: pick_colors(rng),
            palette: two_colors(rng),
            hue: rng.unit(),
        }
    }
}

/// Collects the shells of a show.
struct Show<'a> {
    slots: Vec<Slot>,
    rng: &'a mut Rng,
    canvas: [f32; 2],
}

impl Show<'_> {
    fn short(&self) -> f32 {
        self.canvas[0].min(self.canvas[1])
    }

    /// A launch spot along the bottom, below `x`.
    fn pad_below(&mut self, x: f32) -> [f32; 2] {
        [
            x + self.rng.range(-0.05, 0.05) * self.canvas[0],
            self.canvas[1] * 0.96,
        ]
    }

    fn shell(
        &mut self,
        burst_time: f32,
        pad: [f32; 2],
        at: [f32; 2],
        look: Look,
        radius: f32,
        sequence: Sequence,
    ) {
        let climb = self.rng.range(CLIMB.0, CLIMB.1);
        self.slots.push(Slot {
            launch: burst_time - climb,
            burst_time,
            pad,
            at,
            style: look.style,
            colors: look.colors,
            palette: look.palette,
            hue: look.hue,
            radius,
            sequence,
        });
    }

    /// Fire one sequence of up to `left` shells bursting from `t`; gives the shells used and
    /// the time of its last burst.
    fn sequence(&mut self, seq: Sequence, t: f32, left: usize) -> (usize, f32) {
        let [w, h] = self.canvas;
        let short = self.short();
        let mut look = Look::random(self.rng);
        let rng_k = |rng: &mut Rng, lo: usize, extra: usize| lo + rng.below(extra + 1);
        let k = match seq {
            Sequence::Opening => 1,
            Sequence::MirrorPair => 2,
            Sequence::Chase => rng_k(self.rng, 4, 2),
            Sequence::Fan | Sequence::Ladder | Sequence::WillowCurtain => rng_k(self.rng, 3, 2),
            Sequence::CracklingFront => rng_k(self.rng, 4, 2),
            Sequence::Finale | Sequence::Salute => 1,
        }
        .min(left);
        let mut end = t;
        match seq {
            Sequence::Opening | Sequence::Finale | Sequence::Salute => {
                let at = [
                    w * self.rng.range(0.32, 0.68),
                    h * self.rng.range(SKY.min.y + 0.05, 0.35),
                ];
                let r = short * self.rng.range(0.26, 0.32);
                let pad = self.pad_below(at[0]);
                self.shell(t, pad, at, look, r, seq);
            }
            Sequence::MirrorPair => {
                let d = self.rng.range(0.16, 0.3) * w;
                let y = h * self.rng.range(SKY.min.y + 0.05, 0.4);
                let r = short * self.rng.range(0.18, 0.24);
                for i in 0..k {
                    let x = w / 2.0 + if i == 0 { -d } else { d };
                    self.shell(t, [x, h * 0.96], [x, y], look, r, seq);
                }
            }
            Sequence::Chase => {
                let rev = self.rng.unit() < 0.5;
                let (y0, y1) = (h * self.rng.range(0.2, 0.45), h * self.rng.range(0.2, 0.45));
                let r = short * self.rng.range(0.14, 0.19);
                let rainbow = self.rng.unit() < 0.5;
                for i in 0..k {
                    let f = i as f32 / (k - 1).max(1) as f32;
                    let fx = if rev { 1.0 - f } else { f };
                    let at = [w * (0.18 + 0.64 * fx), y0 + (y1 - y0) * f];
                    let mut l = look;
                    if rainbow {
                        // each shell a step further round the colour wheel
                        l.colors = Colors::Solid;
                        l.palette = [hue(look.hue + f * 0.8); 2];
                    }
                    end = t + 0.22 * i as f32;
                    let pad = self.pad_below(at[0]);
                    self.shell(end, pad, at, l, r, seq);
                }
            }
            Sequence::Fan => {
                let cx = w * self.rng.range(0.4, 0.6);
                let spread = self.rng.range(0.6, 1.0);
                let r = short * self.rng.range(0.14, 0.19);
                for i in 0..k {
                    let f = i as f32 / (k - 1).max(1) as f32 * 2.0 - 1.0;
                    let a = f * spread;
                    let at = [cx + a.sin() * w * 0.32, h * (0.5 - 0.32 * a.cos())];
                    let mut l = look;
                    if l.colors == Colors::Alternating {
                        // alternate between the shells, not within them
                        l.colors = Colors::Solid;
                        l.palette = [look.palette[i % 2]; 2];
                    }
                    self.shell(t, [cx, h * 0.96], at, l, r, seq);
                }
            }
            Sequence::Ladder => {
                let x = w * self.rng.range(0.3, 0.7);
                for i in 0..k {
                    let f = i as f32 / (k - 1).max(1) as f32;
                    let at = [x + self.rng.range(-0.03, 0.03) * w, h * (0.52 - 0.36 * f)];
                    let r = short * (0.13 + 0.07 * f);
                    end = t + 0.4 * i as f32;
                    self.shell(end, [x, h * 0.96], at, look, r, seq);
                }
            }
            Sequence::WillowCurtain | Sequence::CracklingFront => {
                look.style = if seq == Sequence::WillowCurtain {
                    Style::Willow
                } else {
                    Style::Crackle
                };
                let y = h * self.rng.range(0.16, 0.32);
                let r = short * self.rng.range(0.16, 0.21);
                for i in 0..k {
                    let f = (i as f32 + 0.5) / k as f32;
                    let at = [w * (0.14 + 0.72 * f), y + self.rng.range(-0.03, 0.03) * h];
                    let bt = t + self.rng.range(0.0, 0.2);
                    end = end.max(bt);
                    let pad = self.pad_below(at[0]);
                    self.shell(bt, pad, at, look, r, seq);
                }
            }
        }
        (k, end)
    }
}

/// The whole show for `n` cards on a `canvas`: the shells in launch order, the first launched
/// at 0. Starts slowly with single shells and long pauses, comes faster, and ends in a grand
/// finale and a salute.
pub fn schedule(n: usize, canvas: [f32; 2], rng: &mut Rng) -> Vec<Slot> {
    if n == 0 {
        return vec![];
    }
    let [w, h] = canvas;
    let finale = if n < 6 {
        0
    } else {
        ((n as f32 * FINALE_SHARE).ceil() as usize).max(n.saturating_sub(MAIN_MAX))
    };
    let main = n - finale;
    let mut show = Show {
        slots: Vec::with_capacity(n),
        rng,
        canvas,
    };
    const W: [(Sequence, f32); 7] = [
        (Sequence::Opening, 10.0),
        (Sequence::MirrorPair, 16.0),
        (Sequence::Chase, 16.0),
        (Sequence::Fan, 14.0),
        (Sequence::Ladder, 14.0),
        (Sequence::WillowCurtain, 10.0),
        (Sequence::CracklingFront, 10.0),
    ];
    let mut used = 0;
    let mut t = 0.0f32;
    let mut last = None;
    while used < main {
        let left = main - used;
        let seq = if used < 2 || left == 1 {
            Sequence::Opening
        } else {
            let mut s = pick(&W, show.rng);
            while Some(s) == last {
                s = pick(&W, show.rng);
            }
            s
        };
        last = Some(seq);
        let (k, end) = show.sequence(seq, t, left);
        used += k;
        // the pauses shorten as the show goes on
        let progress = used as f32 / main as f32;
        t = end + PAUSE.0 + (PAUSE.1 - PAUSE.0) * progress;
    }

    // the grand finale: faster and faster, then the salute
    if finale > 0 {
        if main == 0 {
            t = 0.0;
        }
        let short = w.min(h);
        let salute = SALUTE.min(finale);
        let barrage = finale - salute;
        let len = (FINALE_LEN.0 + FINALE_LEN.1 * barrage as f32).min(FINALE_LEN.2);
        for i in 0..barrage {
            let f = i as f32 / barrage as f32;
            let at = [
                w * show.rng.range(SKY.min.x, SKY.max.x),
                h * show.rng.range(SKY.min.y, SKY.max.y),
            ];
            let mut look = Look::random(show.rng);
            if show.rng.unit() < 0.3 {
                look.colors = Colors::Rainbow;
            }
            let r = short * show.rng.range(0.13, 0.22);
            let pad = show.pad_below(at[0]);
            show.shell(t + len * f.powf(0.6), pad, at, look, r, Sequence::Finale);
        }
        let st = t + len + 0.8;
        let look = Look {
            style: Style::Filled,
            colors: Colors::Rainbow,
            palette: two_colors(show.rng),
            hue: show.rng.unit(),
        };
        for i in 0..salute {
            let f = (i as f32 + 0.5) / salute as f32;
            let at = [w * (0.15 + 0.7 * f), h * show.rng.range(0.2, 0.34)];
            let mut l = look;
            l.style = if i % 2 == 0 {
                Style::Filled
            } else {
                Style::Double
            };
            l.hue = look.hue + f;
            let pad = show.pad_below(at[0]);
            show.shell(st, pad, at, l, short * 0.2, Sequence::Salute);
        }
    }
    let mut slots = show.slots;
    slots.sort_by(|a, b| a.launch.total_cmp(&b.launch));
    let t0 = slots[0].launch;
    for s in &mut slots {
        s.launch += GATHER - t0;
        s.burst_time += GATHER - t0;
    }
    slots
}

// ---- suit shapes ----------------------------------------------------------------------------

/// The heart curve, centred on the unit square (y down, lobes up).
fn heart(t: f32) -> [f32; 2] {
    let s = t.sin();
    [
        16.0 * s * s * s / 17.0,
        -(13.0 * t.cos() - 5.0 * (2.0 * t).cos() - 2.0 * (3.0 * t).cos() - (4.0 * t).cos()) / 17.0
            - 0.15,
    ]
}

const CLUB_LOBES: [[f32; 2]; 3] = [[0.0, -0.48], [-0.42, 0.08], [0.42, 0.08]];
const CLUB_R: f32 = 0.34;

fn spade_body(t: f32) -> [f32; 2] {
    let [x, y] = heart(t);
    [x * 0.85, -y * 0.85 - 0.1]
}

/// The stem of spades and clubs: a narrow foot widening to the bottom.
fn in_stem(p: [f32; 2]) -> bool {
    p[1] >= 0.3 && p[1] <= 0.95 && p[0].abs() <= 0.05 + 0.23 * (p[1] - 0.3) / 0.65
}

fn stem_path() -> Vec<[f32; 2]> {
    vec![[-0.06, 0.4], [-0.28, 0.95], [0.28, 0.95], [0.06, 0.4]]
}

/// The suit's outline as runs of points.
pub(super) fn outline_runs(suit: Suit) -> Vec<Vec<[f32; 2]>> {
    const N: usize = 240;
    let loop_of = |f: &dyn Fn(f32) -> [f32; 2]| {
        let mut v: Vec<[f32; 2]> = (0..N).map(|i| f(i as f32 / N as f32 * TAU)).collect();
        v.push(v[0]);
        v
    };
    match suit {
        Suit::Heart => vec![loop_of(&heart)],
        Suit::Diamond => vec![vec![
            [0.0, -1.0],
            [0.68, 0.0],
            [0.0, 1.0],
            [-0.68, 0.0],
            [0.0, -1.0],
        ]],
        Suit::Spade => vec![loop_of(&spade_body), stem_path()],
        Suit::Club => {
            let mut runs = Vec::new();
            for (i, c) in CLUB_LOBES.iter().enumerate() {
                let mut run = Vec::new();
                for j in 0..=N {
                    let a = j as f32 / N as f32 * TAU;
                    let p = [c[0] + CLUB_R * a.cos(), c[1] + CLUB_R * a.sin()];
                    let hidden =
                        CLUB_LOBES.iter().enumerate().any(|(k, o)| {
                            k != i && (p[0] - o[0]).hypot(p[1] - o[1]) < CLUB_R * 0.98
                        }) || (in_stem(p) && p[1] > 0.42);
                    if hidden {
                        if run.len() > 1 {
                            runs.push(std::mem::take(&mut run));
                        }
                        run.clear();
                    } else {
                        run.push(p);
                    }
                }
                if run.len() > 1 {
                    runs.push(run);
                }
            }
            runs.push(stem_path());
            runs
        }
    }
}

/// `n` points evenly along the outline of a suit, about the unit square (y down), each with how
/// far round the outline it is (`0..1`).
pub fn suit_outline(suit: Suit, n: usize) -> Vec<([f32; 2], f32)> {
    let runs = outline_runs(suit);
    let seg = |a: [f32; 2], b: [f32; 2]| (b[0] - a[0]).hypot(b[1] - a[1]);
    let total: f32 = runs
        .iter()
        .map(|r| r.windows(2).map(|w| seg(w[0], w[1])).sum::<f32>())
        .sum();
    let mut out = Vec::with_capacity(n);
    let step = total / n as f32;
    let mut next = step / 2.0;
    let mut walked = 0.0;
    for r in &runs {
        for w in r.windows(2) {
            let l = seg(w[0], w[1]);
            while next <= walked + l && out.len() < n {
                let f = if l > 0.0 { (next - walked) / l } else { 0.0 };
                out.push((lerp(w[0], w[1], f), next / total));
                next += step;
            }
            walked += l;
        }
    }
    while out.len() < n {
        out.push((runs[0][0], 1.0));
    }
    out
}

fn in_polygon(p: [f32; 2], poly: &[[f32; 2]]) -> bool {
    let mut inside = false;
    for w in poly.windows(2) {
        let (a, b) = (w[0], w[1]);
        if (a[1] > p[1]) != (b[1] > p[1]) {
            let x = a[0] + (p[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0]);
            if p[0] < x {
                inside = !inside;
            }
        }
    }
    inside
}

/// Whether a point (about the unit square, y down) is inside the suit symbol.
pub fn in_suit(suit: Suit, p: [f32; 2]) -> bool {
    match suit {
        Suit::Diamond => p[0].abs() / 0.68 + p[1].abs() <= 1.0,
        Suit::Club => {
            CLUB_LOBES
                .iter()
                .any(|c| (p[0] - c[0]).hypot(p[1] - c[1]) <= CLUB_R)
                || in_stem(p)
        }
        Suit::Heart | Suit::Spade => {
            let runs = outline_runs(suit);
            in_polygon(p, &runs[0]) || (suit == Suit::Spade && in_stem(p))
        }
    }
}

/// `n` points spread over the inside of a suit, each with its angle round the middle (`0..1`).
fn suit_fill(suit: Suit, n: usize, rng: &mut Rng) -> Vec<([f32; 2], f32)> {
    let mut out = Vec::with_capacity(n);
    let mut tries = 0;
    while out.len() < n && tries < n * 50 {
        tries += 1;
        let p = [rng.range(-1.0, 1.0), rng.range(-1.0, 1.0)];
        if in_suit(suit, p) {
            out.push((p, (p[1].atan2(p[0]) / TAU).rem_euclid(1.0)));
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
        self.rockets
            .iter()
            .map(|r| r.slot.burst_time)
            .fold(0.0, f32::max)
            + CAP_AFTER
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

    /// Burst rocket `i`: its suit in sparks, a flash and the card's pieces.
    fn burst(&mut self, i: usize) {
        let (canvas, card) = self.sizes();
        let short = canvas[0].min(canvas[1]);
        let mut rng = self.rng.take().expect("started");
        let r = &self.rockets[i];
        let (pos, suit, angle, card_i) = (r.pos, r.suit, r.angle, r.card);
        let slot = r.slot.clone();
        let radius = slot.radius;
        let v0 = radius * DRAG;
        let g = GRAVITY * short;
        let dot = (0.03 * short * (radius / (0.25 * short)).sqrt()).max(7.0);
        let base = Spark {
            pos,
            vel: [0.0, 0.0],
            age: 0.0,
            life: 1.6,
            size: dot,
            color: slot.palette[0],
            fade_to: slot.palette[0],
            drag: DRAG,
            // a gentle fall keeps the shape
            gravity: g * 0.35,
            streak: 0.03,
            kind: Kind::Plain,
            id: 0,
        };
        // colour of the k-th star at `frac` round the shape: (start, end)
        let paint = |k: usize, frac: f32| -> ([u8; 3], [u8; 3]) {
            let [a, b] = slot.palette;
            match slot.colors {
                Colors::Solid => (a, a),
                Colors::Alternating => {
                    let c = if k.is_multiple_of(2) { a } else { b };
                    (c, c)
                }
                Colors::Rainbow => {
                    let c = hue(slot.hue + frac);
                    (c, c)
                }
                Colors::Change => (a, b),
                Colors::SilverTips => {
                    if k.is_multiple_of(4) {
                        (SILVER, SILVER)
                    } else {
                        (a, SILVER)
                    }
                }
            }
        };
        let mut stars: Vec<Spark> = Vec::new();
        match slot.style {
            Style::Outline | Style::Streak | Style::Crackle | Style::Willow => {
                let n = if slot.style == Style::Willow { 80 } else { 96 };
                for (k, (p, frac)) in suit_outline(suit, n).into_iter().enumerate() {
                    let sp = v0 * rng.range(0.96, 1.04);
                    let life = rng.range(1.5, 1.8);
                    let s = star(&mut stars, base, p, sp, paint(k, frac));
                    s.life = life;
                    match slot.style {
                        Style::Streak => {
                            s.streak = 0.14;
                            s.kind = Kind::Glitter;
                            s.fade_to = GOLD;
                        }
                        Style::Crackle => {
                            s.kind = Kind::Crackle;
                            s.life = life * 0.75;
                        }
                        Style::Willow => {
                            s.color = GOLD;
                            s.fade_to = AMBER;
                            s.drag = DRAG * 1.3;
                            s.gravity = g * 1.4;
                            s.life = life * 1.65;
                            s.streak = 0.28;
                            s.size = dot * 0.8;
                            s.kind = Kind::Glitter;
                        }
                        _ => {}
                    }
                }
            }
            Style::Filled => {
                for (k, (p, frac)) in suit_fill(suit, 140, &mut rng).into_iter().enumerate() {
                    let sp = v0 * rng.range(0.96, 1.04);
                    let life = rng.range(1.4, 1.8);
                    let s = star(&mut stars, base, p, sp, paint(k, frac));
                    s.size = dot * 0.85;
                    s.life = life;
                }
            }
            Style::Double => {
                for (inner, scale, n) in [(false, 1.0, 90), (true, 0.55, 56)] {
                    for (k, (p, frac)) in suit_outline(suit, n).into_iter().enumerate() {
                        let sp = v0 * scale * rng.range(0.96, 1.04);
                        let life = rng.range(1.5, 1.8);
                        // the inner shape in the other colour
                        let c = if inner && slot.colors != Colors::Rainbow {
                            (slot.palette[1], slot.palette[1])
                        } else {
                            paint(k, frac)
                        };
                        star(&mut stars, base, p, sp, c).life = life;
                    }
                }
            }
            Style::Crossette => {
                for (k, (p, frac)) in suit_outline(suit, 16).into_iter().enumerate() {
                    let life = rng.range(0.6, 0.7);
                    let (c, _) = paint(k, frac);
                    let s = star(&mut stars, base, p, v0 * 0.7, (c, c));
                    s.life = life;
                    s.size = dot * 1.3;
                    s.streak = 0.1;
                    s.kind = Kind::Comet;
                }
            }
            Style::Pistil => {
                for (k, (p, frac)) in suit_outline(suit, 90).into_iter().enumerate() {
                    let sp = v0 * rng.range(0.96, 1.04);
                    let life = rng.range(1.5, 1.8);
                    star(&mut stars, base, p, sp, paint(k, frac)).life = life;
                }
                // the bright middle
                let core = if slot.colors == Colors::Rainbow {
                    SILVER
                } else {
                    slot.palette[1]
                };
                for _ in 0..30 {
                    let a = rng.range(0.0, TAU);
                    let d = rng.range(0.0, 0.3).sqrt() * 0.55;
                    let life = rng.range(0.9, 1.3);
                    let s = star(
                        &mut stars,
                        base,
                        [a.cos() * d, a.sin() * d],
                        v0,
                        (core, GOLD),
                    );
                    s.life = life;
                    s.kind = Kind::Glitter;
                }
            }
        }
        for s in stars {
            self.spark(s);
        }
        let salute = slot.sequence == Sequence::Salute;
        self.flashes.push(Flash {
            pos,
            age: 0.0,
            life: if salute { 0.7 } else { 0.45 },
            size: radius * if salute { 3.0 } else { 1.6 },
            color: slot.palette[0],
            strength: if salute { 0.8 } else { 0.55 },
        });
        // the card breaks into pieces that tumble away
        let size = card.map(|c| c * SHARD_SCALE);
        let (sa, ca) = angle.sin_cos();
        let (rows, cols) = SHARDS;
        for row in 0..rows {
            for col in 0..cols {
                let (u0, v0p) = (col as f32 / cols as f32, row as f32 / rows as f32);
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
                    let sp = (s.vel[0].hypot(s.vel[1]) * 1.2).max(s.size * 12.0);
                    for k in 0..4 {
                        let a = a0 + k as f32 * PI / 2.0;
                        born.push(Spark {
                            vel: [s.vel[0] * 0.3 + a.cos() * sp, s.vel[1] * 0.3 + a.sin() * sp],
                            age: 0.0,
                            life: rng.range(0.7, 1.0),
                            size: s.size * 0.7,
                            streak: 0.1,
                            kind: Kind::Glitter,
                            fade_to: SILVER,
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
            f.age < f.life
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
        let mut rng = Rng::new(u64::from(setup.seed) ^ 0xf12e_3047);
        let slots = schedule(setup.cards.len(), canvas, &mut rng);
        let last = setup.cards.len().saturating_sub(1).max(1) as f32;
        self.rockets = setup
            .cards
            .iter()
            .zip(slots)
            .enumerate()
            .map(|(i, (c, mut slot))| {
                let from = [c.pos_px[0] + cw / 2.0, c.pos_px[1] + ch / 2.0];
                // keep the card on the board at its launch spot
                slot.pad[1] = slot.pad[1].min(canvas[1] - ch * PAD_SCALE * 0.5);
                slot.pad[0] = slot.pad[0].clamp(cw * 0.5, (canvas[0] - cw * 0.5).max(cw * 0.5));
                let mid = lerp(slot.pad, slot.at, 0.5);
                let climb_ctrl = [mid[0] + rng.range(-0.08, 0.08) * canvas[0], mid[1]];
                Rocket {
                    card: i,
                    slot,
                    leaves: DROP_SPREAD * i as f32 / last,
                    stage: Stage::Waiting,
                    pos: from,
                    angle: 0.0,
                    scale: 1.0,
                    suit: c.face.suit,
                    from,
                    climb_ctrl,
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
        let (canvas, card) = self.sizes();
        let short = canvas[0].min(canvas[1]);
        let mut to_burst = Vec::new();
        // (centre, velocity, the card's downward axis, half width, half height, size of the sparks)
        let mut shed = Vec::new();
        for (i, r) in self.rockets.iter_mut().enumerate() {
            let t = self.time - r.leaves;
            if t < 0.0 || r.stage == Stage::Burst {
                continue;
            }
            if self.time < r.slot.launch {
                // down to the launch spot, then wait there
                r.stage = if t < DROP {
                    Stage::Dropping
                } else {
                    Stage::Ready
                };
                let x = smooth(t / DROP);
                let ctrl = [r.slot.pad[0], r.from[1].min(r.slot.pad[1])];
                r.pos = bezier(r.from, ctrl, r.slot.pad, x);
                r.scale = 1.0 + (PAD_SCALE - 1.0) * x;
                // takes aim as it lights up
                r.angle =
                    r.pointing(0.0) * smooth((self.time - r.slot.launch + LIGHT_UP) / LIGHT_UP);
                continue;
            }
            let climb = r.slot.burst_time - r.slot.launch;
            let x = ((self.time - r.slot.launch) / climb).clamp(0.0, 1.0);
            r.stage = Stage::Climbing;
            // fast off the launch spot, slowing as it nears the top, like a coasting shell
            let s = 1.0 - (1.0 - x).powf(2.2);
            let prev = r.pos;
            r.pos = bezier(r.slot.pad, r.climb_ctrl, r.slot.at, s);
            // the same share smaller for each stretch of the way: it flies off into the distance
            r.scale = PAD_SCALE * (TOP_SCALE / PAD_SCALE).powf(s);
            r.angle = r.pointing(s);
            if self.time >= r.slot.burst_time {
                r.stage = Stage::Burst;
                to_burst.push(i);
                continue;
            }
            // sparks pour from the tail of the climbing rocket
            r.trail_due += TRAIL_RATE * dt;
            let vel = [(r.pos[0] - prev[0]) / dt, (r.pos[1] - prev[1]) / dt];
            let (sa, ca) = r.angle.sin_cos();
            while r.trail_due >= 1.0 {
                r.trail_due -= 1.0;
                shed.push((
                    r.pos,
                    vel,
                    [-sa, ca],
                    card[0] * r.scale * 0.5,
                    card[1] * r.scale * 0.5,
                    (r.scale / PAD_SCALE).max(TRAIL_MIN),
                ));
            }
        }
        if !shed.is_empty() {
            let mut rng = self.rng.take().expect("started");
            let mut new = Vec::with_capacity(shed.len());
            for (pos, vel, down, hw, hh, far) in shed {
                let across = [down[1], -down[0]];
                // from the bottom of the body, in a narrow cone
                let x = rng.range(-0.25, 0.25) * hw;
                let out = rng.range(0.25, 0.5) * short * far;
                let fan = rng.range(-0.12, 0.12) * short * far;
                new.push(Spark {
                    pos: [
                        pos[0] + down[0] * hh + across[0] * x,
                        pos[1] + down[1] * hh + across[1] * x,
                    ],
                    vel: [
                        down[0] * out + across[0] * fan + vel[0] * 0.2,
                        down[1] * out + across[1] * fan + vel[1] * 0.2,
                    ],
                    age: 0.0,
                    life: rng.range(0.35, 0.8),
                    size: (0.022 * short).max(6.0) * far,
                    color: [255, 245, 215],
                    fade_to: [255, 130, 30],
                    drag: 2.6,
                    gravity: GRAVITY * short * 1.2 * far,
                    streak: 0.06,
                    kind: Kind::Glitter,
                    id: 0,
                });
            }
            self.rng = Some(rng);
            for s in new {
                self.spark(s);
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
            .filter(|r| self.time >= r.leaves)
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
            let k = 1.0 - f.age / f.life;
            let c = f.color.map(|v| ((v as u16 + 255) / 2) as u8);
            dot(f.pos, [1.0, 0.0], f.size, f.size, c, f.strength * k * k);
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
        let waiting_slot = painter.add(Shape::Noop);
        painter.add(Shape::mesh(light));

        // the cards and their pieces
        let mut paper = Mesh::with_texture(atlas.tex.id());
        let mut waiting = Mesh::with_texture(atlas.tex.id());
        let quad = |paper: &mut Mesh,
                    c: [f32; 2],
                    size: [f32; 2],
                    angle: f32,
                    uv: Rect,
                    alpha: f32,
                    shade: f32| {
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
            quad(
                &mut paper,
                p.pos,
                size,
                p.angle,
                uv,
                fade,
                0.6 + 0.4 * flip.abs(),
            );
        }
        // of the waiting cards the next to go lies on top; of the climbing ones the last fired,
        // which is the nearest
        let aspect = card[0] / card[1];
        let tris = paper::triangles(&paper::Rocket { f: 0.0, aspect });
        let facets = |f: f32| paper::facets(&paper::Rocket { f, aspect }, &tris, card);
        let ready = facets(1.0);
        let climbing = |r: &&Rocket| r.stage == Stage::Climbing;
        let waiting_first = self.rockets.iter().rev().filter(|r| !climbing(r));
        for r in waiting_first.chain(self.rockets.iter().filter(climbing)) {
            let size = [card[0] * r.scale, card[1] * r.scale];
            let (mesh, shade) = match r.stage {
                Stage::Dropping | Stage::Ready => (&mut waiting, r.wait_shade(self.time)),
                Stage::Climbing => (&mut paper, 1.0),
                _ => continue,
            };
            let f = r.folded(self.time);
            if f <= 0.0 {
                quad(mesh, r.pos, size, r.angle, atlas.cards[r.card], 1.0, shade);
                continue;
            }
            let folding: Vec<Facet>;
            let shape = if f < 1.0 {
                folding = facets(f);
                &folding
            } else {
                &ready
            };
            let (sa, ca) = r.angle.sin_cos();
            for t in shape {
                let uv = if t.face {
                    atlas.cards[r.card]
                } else {
                    atlas.back
                };
                let color = Color32::from_gray((255.0 * shade * t.shade) as u8);
                let base = mesh.vertices.len() as u32;
                for (p, [u, v]) in t.at.iter().zip(t.uv) {
                    let [x, y] = p.map(|c| c * r.scale);
                    mesh.vertices.push(Vertex {
                        pos: to_pt([r.pos[0] + x * ca - y * sa, r.pos[1] + x * sa + y * ca]),
                        uv: pos2(uv.min.x + u * uv.width(), uv.min.y + v * uv.height()),
                        color,
                    });
                }
                mesh.add_triangle(base, base + 1, base + 2);
            }
        }
        // the sparks shine in front of the waiting cards
        painter.set(waiting_slot, Shape::mesh(waiting));
        painter.add(Shape::mesh(paper));
    }
}

/// Add a star of `base` flying out towards `p` at `speed`, coloured `(start, end)`.
fn star(
    stars: &mut Vec<Spark>,
    base: Spark,
    p: [f32; 2],
    speed: f32,
    (color, fade_to): ([u8; 3], [u8; 3]),
) -> &mut Spark {
    stars.push(Spark {
        vel: [p[0] * speed, p[1] * speed],
        color,
        fade_to,
        ..base
    });
    stars.last_mut().expect("just pushed")
}

/// A soft round dot: a bright core in a wide, faint halo.
pub(super) fn glow_image(n: usize) -> ColorImage {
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
