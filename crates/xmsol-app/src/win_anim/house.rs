//! House of cards: the cards build a tower level by level. One more card lands on top, the
//! tower sways, and comes down.

use std::f32::consts::FRAC_PI_2;

use egui::{Mesh, Painter, Shape};

use super::origami::{V3, add, scale};
use super::scene::{Pose, Props, Rot, Show, View, half_height, smooth};
use super::{AnimState, PaintEnv, Rng, WinAnimInfo, WinAnimation, WinSetup};

pub const INFO: WinAnimInfo = WinAnimInfo {
    id: "house",
    name_key: "app-win-house",
    name: "House of cards",
    description_key: "app-win-house-desc",
    description: "the cards build a tower, level by level, until one card too many makes it sway \
                  and tumble down",
    wins: 15,
    make,
};

fn make() -> Box<dyn WinAnimation> {
    Box::new(House::default())
}

/// Camera: turned a little to the side and looking slightly down.
const YAW: f32 = 0.5;
const TILT: f32 = 0.33;
/// How far the cards of a pair lean.
const LEAN: f32 = 0.42;
/// Seconds a card takes to fly to its place; all set off within the span.
const FLY: f32 = 0.8;
const BUILD_GAP: f32 = 0.15;
const BUILD_SPAN: f32 = 7.0;
/// Seconds between the finished tower and the last card, and of swaying after it lands.
const ADMIRE: f32 = 0.7;
const SWAY: f32 = 1.5;
/// Seconds a card takes to lie down once it has hit the table.
const SETTLE: f32 = 0.35;
const HOLD: f32 = 1.4;
/// The collapse is over after this long, whatever happens.
const FALL_CAP: f32 = 6.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Waiting,
    Flying,
    Standing,
    Falling,
    Lying,
}

#[derive(Clone, Copy, Debug)]
pub struct Card {
    /// Its place in the tower (or on the table).
    pub place: Pose,
    pub level: usize,
    pub stage: Stage,
    pub pose: Pose,
    pub fly_at: f32,
    fall_at: f32,
    vel: V3,
    spin: (V3, f32),
    hit: Option<(f32, Rot)>,
    rest: Rot,
}

#[derive(Default)]
pub struct House {
    props: Option<Props>,
    view: Option<View>,
    cards: Vec<Card>,
    time: f32,
    /// Size of a card in the tower, pixels.
    size: [f32; 2],
    top: f32,
    pub levels: usize,
    /// When the last card lands and when the tower gives way.
    pub last_lands: f32,
    pub collapse: f32,
    done_at: Option<f32>,
}

/// Cards in a tower of `levels` levels: pairs leaning together, and flat cards between levels.
pub fn tower_cards(levels: usize) -> usize {
    (3 * levels * levels + levels) / 2
}

/// The highest tower `n` cards can build.
pub fn tower_levels(n: usize) -> usize {
    (0..)
        .take_while(|&l| tower_cards(l) <= n)
        .last()
        .unwrap_or(0)
}

/// Poses of the tower's cards, bottom up, for cards `h` high; the foot of the
/// tower is centred on the origin.
fn tower(levels: usize, h: f32) -> Vec<(usize, Pose)> {
    let (s, c) = LEAN.sin_cos();
    let foot = 2.0 * h * s * 1.02;
    let storey = h * c + 0.02 * h;
    let pose = |pos: V3, x: V3, y: V3| Pose {
        pos,
        rot: Rot::from_axes(x, y),
        scale: 1.0,
    };
    let mut out = Vec::new();
    for l in 0..levels {
        let pairs = levels - l;
        let z = l as f32 * storey;
        let x0 = -(pairs as f32 - 1.0) / 2.0 * foot;
        for i in 0..pairs {
            let x = x0 + i as f32 * foot;
            // faces outward on both sides
            out.push((
                l,
                pose(
                    [x - h * s / 2.0, 0.0, z + h * c / 2.0],
                    [0.0, 1.0, 0.0],
                    [-s, 0.0, -c],
                ),
            ));
            out.push((
                l,
                pose(
                    [x + h * s / 2.0, 0.0, z + h * c / 2.0],
                    [0.0, -1.0, 0.0],
                    [s, 0.0, -c],
                ),
            ));
        }
        for i in 0..pairs - 1 {
            out.push((
                l,
                pose(
                    [x0 + (i as f32 + 0.5) * foot, 0.0, z + h * c + 0.01 * h],
                    [0.0, 1.0, 0.0],
                    [-1.0, 0.0, 0.0],
                ),
            ));
        }
    }
    out
}

impl House {
    pub fn cards(&self) -> &[Card] {
        &self.cards
    }

    /// How far the tower leans sideways at height `z`.
    fn sway(&self, z: f32) -> f32 {
        let t = self.time - self.last_lands;
        if t <= 0.0 || self.top <= 0.0 {
            return 0.0;
        }
        let grow = (t / SWAY).min(1.2);
        let k = (z / self.top).max(0.0);
        0.07 * self.top * grow * grow * k * k * (t * 7.5).sin()
    }
}

impl Show for House {
    fn poses(&self) -> Vec<Pose> {
        self.cards.iter().map(|c| c.pose).collect()
    }

    fn cap(&self) -> f32 {
        self.collapse + FALL_CAP + HOLD + 1.0
    }
}

impl WinAnimation for House {
    fn id(&self) -> &'static str {
        INFO.id
    }

    fn start(&mut self, setup: WinSetup) {
        let mut rng = Rng::new(u64::from(setup.seed) ^ 0x40_05e0);
        let hold = setup.options.length;
        let props = Props::new(setup);
        let (n, canvas, card) = (props.len(), props.canvas(), props.card());
        // one card is kept back to land on top
        let levels = tower_levels(n.saturating_sub(1).max(1)).max(usize::from(n >= 2));
        let used = tower_cards(levels).min(n);
        self.levels = levels;

        // fit the tower to the board, no larger than the cards are
        let ratio = card[0] / card[1];
        let view0 = View::new([0.0, 0.0], YAW, TILT, 1.0e6);
        let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]);
        for (_, p) in tower(levels.max(1), 1.0) {
            for (u, v) in [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)] {
                let q = view0.project(add(p.pos, p.rot.apply([u * ratio, v, 0.0])));
                for a in 0..2 {
                    lo[a] = lo[a].min(q[a]);
                    hi[a] = hi[a].max(q[a]);
                }
            }
        }
        let h = (canvas[0] * 0.8 / (hi[0] - lo[0]))
            .min(canvas[1] * 0.72 / (hi[1] - lo[1]))
            .min(card[1] * 1.1);
        let w = h * ratio;
        self.size = [w, h];
        // cards the tower has no use for lie in a row in front of it
        let spare = n.saturating_sub(used + 1);
        let row = if spare > 0 { 0.42 * h } else { 0.0 };
        let view = View::new(
            [canvas[0] / 2.0, canvas[1] * 0.96 - row - hi[1] * h],
            YAW,
            TILT,
            6.0 * canvas[0].max(canvas[1]),
        );
        let size = h / card[1];
        let mut places: Vec<(usize, Pose)> = tower(levels, h).into_iter().take(used).collect();
        self.top = places
            .iter()
            .map(|p| p.1.pos[2] + h / 2.0)
            .fold(0.0, f32::max);
        let spread = canvas[0] * 0.7;
        for i in 0..spare {
            let f = (i as f32 + 0.5) / spare as f32 - 0.5;
            // across the screen, whichever way the tower is turned
            let across = view.undir([1.0, 0.0, 0.0]);
            let near = [-across[1], across[0], 0.0];
            places.insert(
                i,
                (
                    0,
                    Pose {
                        pos: add(
                            add(
                                scale(across, f * spread),
                                scale(near, (hi[1] + 0.22) * h / TILT.sin()),
                            ),
                            [0.0, 0.0, 0.3 + i as f32 * 0.25],
                        ),
                        rot: Rot::from_axes(across, near),
                        scale: 1.0,
                    },
                ),
            );
        }
        if n > used {
            // the one too many, flat on the very top
            places.push((
                levels,
                Pose {
                    pos: [0.0, 0.0, self.top + 0.01 * h],
                    rot: Rot::from_axes([0.0, 1.0, 0.0], [-1.0, 0.0, 0.0]),
                    scale: 1.0,
                },
            ));
        }
        let gap = BUILD_GAP.min(BUILD_SPAN / n as f32);
        let built = gap * n.saturating_sub(1) as f32 + FLY;
        self.last_lands = built + ADMIRE + FLY;
        self.collapse = self.last_lands + SWAY * hold.clamp(0.8, 1.5);
        let side = if rng.unit() < 0.5 { -1.0 } else { 1.0 };
        let last = places.len() - 1;
        self.cards = places
            .into_iter()
            .enumerate()
            .map(|(i, (level, mut place))| {
                place.scale = size;
                let home = view.flat(props.home(i));
                let high = place.pos[2] / self.top.max(1.0);
                Card {
                    place,
                    level,
                    stage: Stage::Waiting,
                    pose: home,
                    fly_at: if i == last && n > 1 {
                        built + ADMIRE
                    } else {
                        gap * i as f32
                    },
                    // the bottom gives way first, on one side
                    fall_at: 0.12 * high + rng.range(0.0, 0.12),
                    vel: [
                        side * h * rng.range(0.4, 2.2) * (0.3 + high) + h * rng.range(-0.9, 0.9),
                        h * rng.range(-1.3, 1.7),
                        h * rng.range(0.0, 1.2),
                    ],
                    spin: (
                        [
                            rng.range(-1.0, 1.0),
                            rng.range(-1.0, 1.0),
                            rng.range(-0.6, 0.6),
                        ],
                        rng.range(2.0, 8.0),
                    ),
                    hit: None,
                    rest: Rot::NONE,
                }
            })
            .collect();
        self.view = Some(view);
        self.props = Some(props);
        self.time = 0.0;
        self.done_at = None;
    }

    fn step(&mut self, dt: f32) -> AnimState {
        let (Some(props), Some(view)) = (&self.props, &self.view) else {
            return AnimState::Finished;
        };
        self.time += dt;
        let t = self.time;
        let up = view.toward_viewer();
        let [w, h] = self.size;
        let gravity = 9.0 * h;
        let sways: Vec<f32> = self
            .cards
            .iter()
            .map(|c| self.sway(c.place.pos[2]))
            .collect();
        let mut lying = 0;
        for (i, c) in self.cards.iter_mut().enumerate() {
            let falls = self.collapse + c.fall_at;
            if t <= c.fly_at {
                continue;
            }
            if t < c.fly_at + FLY {
                c.stage = Stage::Flying;
                c.pose = view
                    .flat(props.home(i))
                    .fly(&c.place, (t - c.fly_at) / FLY, up, 1.5 * h);
                continue;
            }
            // cards on the table have nothing to fall from
            let on_table = c.place.pos[2] < 0.12 * h && c.place.normal()[2] > 0.99;
            if t < falls || on_table {
                c.stage = if on_table && t >= self.collapse {
                    lying += 1;
                    Stage::Lying
                } else {
                    Stage::Standing
                };
                c.pose = c.place;
                if !on_table {
                    c.pose.pos[0] += sways[i];
                }
                continue;
            }
            if c.stage == Stage::Standing {
                c.stage = Stage::Falling;
            }
            let ground = 0.4 + i as f32 * 0.05;
            match c.hit {
                None => {
                    c.vel[2] -= gravity * dt;
                    c.pose.pos = add(c.pose.pos, scale(c.vel, dt));
                    c.pose.rot = Rot::about(c.spin.0, c.spin.1 * dt).after(c.pose.rot);
                    if c.pose.pos[2] - half_height(c.pose.rot, [w, h]) * 0.8 <= ground {
                        // lie down on whichever side is nearer
                        let x = c.pose.rot.apply([1.0, 0.0, 0.0]);
                        let y = c.pose.rot.apply([0.0, 1.0, 0.0]);
                        let face_up = c.pose.normal()[2] >= 0.0;
                        // the longer of the two edges on the table keeps its direction
                        let flat = |v: V3| [v[0], v[1], 0.0];
                        let long = |v: V3| v[0].hypot(v[1]);
                        let turn = if face_up { FRAC_PI_2 } else { -FRAC_PI_2 };
                        let quarter = |v: V3, a: f32| Rot::about([0.0, 0.0, 1.0], a).apply(v);
                        c.rest = if long(x) >= long(y) {
                            Rot::from_axes(flat(x), quarter(flat(x), turn))
                        } else {
                            Rot::from_axes(quarter(flat(y), -turn), flat(y))
                        };
                        c.hit = Some((t, c.pose.rot));
                        c.vel[2] = 0.0;
                    }
                }
                Some((at, from)) => {
                    let k = smooth((t - at) / SETTLE);
                    c.pose.rot = from.slerp(c.rest, k);
                    let slow = (-5.0 * dt).exp();
                    c.vel = [c.vel[0] * slow, c.vel[1] * slow, 0.0];
                    c.pose.pos = add(c.pose.pos, scale(c.vel, dt));
                    c.pose.pos[2] = ground + half_height(c.pose.rot, [w, h]) * 0.8 * (1.0 - k);
                    if k >= 1.0 {
                        c.stage = Stage::Lying;
                        lying += 1;
                    }
                }
            }
        }
        if self.done_at.is_none()
            && (lying == self.cards.len() && t > self.collapse || t > self.collapse + FALL_CAP)
        {
            self.done_at = Some(t);
        }
        if self.done_at.is_some_and(|d| t >= d + HOLD) {
            AnimState::Finished
        } else {
            AnimState::Running
        }
    }

    fn launched(&self) -> usize {
        self.cards.iter().filter(|c| self.time > c.fly_at).count()
    }

    fn paint(&mut self, painter: &Painter, env: &PaintEnv<'_>) {
        let Some(props) = &mut self.props else { return };
        props.load(env, "xmsol-win-house");
        let (Some(props), Some(view)) = (&self.props, &self.view) else {
            return;
        };
        let mut shadows = Mesh::default();
        let mut shapes = Vec::new();
        let h = self.size[1];
        let mut order: Vec<(u8, f32, usize)> = self
            .cards
            .iter()
            .enumerate()
            .filter(|(_, c)| c.stage != Stage::Waiting)
            .map(|(i, c)| {
                let d = view.depth(c.pose.pos);
                match c.stage {
                    // lying cards are under all others, in the order they are stacked
                    Stage::Lying => (0, c.pose.pos[2], i),
                    // the tower: level by level, the flat cards above the pairs they rest on
                    Stage::Standing => {
                        let flat = c.pose.normal()[2] > 0.99;
                        let storey = c.level as f32 * 2.0 + if flat { 1.0 } else { 0.0 };
                        (1, storey * 100.0 * h + d, i)
                    }
                    Stage::Falling => (2, d, i),
                    _ => (3, d, i),
                }
            })
            .collect();
        order.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
        for (_, _, i) in order {
            let c = &self.cards[i];
            if c.stage != Stage::Flying {
                props.shadow(&mut shadows, env, view, &c.pose);
            }
            props.draw(&mut shapes, env, view, i, &c.pose);
        }
        painter.add(Shape::mesh(shadows));
        painter.extend(shapes);
    }
}
