//! Domino run: the cards stand up on edge along the outline of a suit or the word WIN. The
//! first one tips and the wave runs through all of them; then a light runs along the shape the
//! fallen cards have made.

use egui::{Mesh, Painter, Shape};

use super::fireworks::outline_runs;
use super::origami::{V3, add, cross, dot, scale};
use super::scene::{Pose, Props, Rot, Show, View, smooth};
use super::{AnimState, PaintEnv, Rng, WinAnimInfo, WinAnimation, WinSetup};
use crate::theme::Suit;

pub const INFO: WinAnimInfo = WinAnimInfo {
    id: "dominoes",
    name_key: "app-win-dominoes",
    name: "Domino run",
    description_key: "app-win-dominoes-desc",
    description: "the cards stand on edge in a long line, the first one tips, and the wave runs \
                  through them all until the fallen cards show a suit or the word WIN",
    wins: 5,
    make,
};

fn make() -> Box<dyn WinAnimation> {
    Box::new(Dominoes::default())
}

/// Camera angle above the table.
const TILT: f32 = 0.95;
/// Seconds a card takes to fly to its place, and in which all of them set off.
const DEAL: f32 = 0.75;
const DEAL_SPAN: f32 = 3.2;
const DEAL_GAP: f32 = 0.12;
/// Pause before the first card tips.
const PAUSE: f32 = 0.7;
/// Seconds the wave takes, whatever the number of cards; and the longest step between two.
const WAVE: f32 = 4.2;
const WAVE_GAP: f32 = 0.16;
/// Height of a standing card relative to the gap to the next one, and its least value.
const TALL: f32 = 2.2;
const LEAST_TALL: f32 = 1.5;
/// Angle at which a card rests on the next one.
const REST: f32 = 1.5;
/// Seconds one lap of the light takes, and the hold after it.
const LAP: f32 = 1.7;
const HOLD: f32 = 1.0;
/// Fewer cards than this just stand in an arc.
const FEW: usize = 16;

#[derive(Clone, Copy, Debug)]
pub struct Domino {
    /// Where its lower edge stands, and the way it falls.
    pub base: V3,
    pub ahead: V3,
    pub deal_at: f32,
    pub tip_at: f32,
    fall: f32,
    rest: f32,
    /// The next card stands in the same line.
    linked: bool,
    /// How far it has tipped (0 stands upright).
    pub angle: f32,
    pub pose: Pose,
}

#[derive(Default)]
pub struct Dominoes {
    props: Option<Props>,
    view: Option<View>,
    cards: Vec<Domino>,
    size: f32,
    time: f32,
    fallen_at: f32,
    laps: f32,
}

/// The strokes of the shape to lay out, `y` down, any scale.
fn strokes(n: usize, rng: &mut Rng) -> Vec<Vec<[f32; 2]>> {
    if n < FEW {
        return vec![
            (0..=40)
                .map(|i| {
                    let x = i as f32 / 20.0 - 1.0;
                    [x, 0.35 * x * x]
                })
                .collect(),
        ];
    }
    match rng.below(6) {
        0 => outline_runs(Suit::Heart),
        1 => outline_runs(Suit::Diamond),
        2 => outline_runs(Suit::Spade),
        3 => outline_runs(Suit::Club),
        _ => vec![
            vec![
                [0.0, 0.0],
                [0.28, 1.0],
                [0.56, 0.3],
                [0.84, 1.0],
                [1.12, 0.0],
            ],
            vec![[1.5, 0.0], [1.5, 1.0]],
            vec![[1.9, 1.0], [1.9, 0.0], [2.6, 1.0], [2.6, 0.0]],
        ],
    }
}

fn length(path: &[[f32; 2]]) -> f32 {
    path.windows(2)
        .map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]))
        .sum()
}

/// The point `d` along `path`.
fn along(path: &[[f32; 2]], mut d: f32) -> [f32; 2] {
    for w in path.windows(2) {
        let l = (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]);
        if d <= l && l > 0.0 {
            let k = d / l;
            return [
                w[0][0] + (w[1][0] - w[0][0]) * k,
                w[0][1] + (w[1][1] - w[0][1]) * k,
            ];
        }
        d -= l;
    }
    *path.last().unwrap_or(&[0.0, 0.0])
}

/// Share `n` cards among strokes by length, at least one each.
fn share(n: usize, lengths: &[f32]) -> Vec<usize> {
    let total: f32 = lengths.iter().sum();
    let mut k: Vec<usize> = lengths
        .iter()
        .map(|l| ((n as f32 * l / total).round() as usize).max(1))
        .collect();
    let longest = (0..k.len())
        .max_by(|&a, &b| lengths[a].total_cmp(&lengths[b]))
        .unwrap_or(0);
    let rest: usize = k.iter().sum::<usize>() - k[longest];
    k[longest] = n.saturating_sub(rest).max(1);
    k
}

impl Domino {
    /// The card tipped by `angle` about its lower edge.
    fn at(&self, angle: f32, size: f32, height: f32) -> Pose {
        let (s, c) = angle.sin_cos();
        let up = add(scale([0.0, 0.0, 1.0], c), scale(self.ahead, s));
        let face = add(scale(self.ahead, -c), scale([0.0, 0.0, 1.0], s));
        let down = scale(up, -1.0);
        Pose {
            pos: add(self.base, scale(up, height / 2.0)),
            rot: Rot::from_axes(cross(down, face), down),
            scale: size,
        }
    }
}

impl Dominoes {
    /// The board pixels the cards cover: top left and bottom right.
    pub fn seen(&self) -> ([f32; 2], [f32; 2]) {
        let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]);
        let (Some(props), Some(view)) = (&self.props, &self.view) else {
            return (lo, hi);
        };
        let [w, h] = props.card();
        for c in &self.cards {
            for (x, y) in [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)] {
                let s = c.pose.scale;
                let d = c.pose.rot.apply([x * w * s, y * h * s, 0.0]);
                let q = view.project(add(c.pose.pos, d));
                for a in 0..2 {
                    lo[a] = lo[a].min(q[a]);
                    hi[a] = hi[a].max(q[a]);
                }
            }
        }
        (lo, hi)
    }

    pub fn dominoes(&self) -> &[Domino] {
        &self.cards
    }

    /// When the last card has fallen.
    pub fn fallen_at(&self) -> f32 {
        self.fallen_at
    }

    fn end(&self) -> f32 {
        self.fallen_at + 0.3 + LAP * self.laps + HOLD
    }

    /// Position of the light along the cards (index), if it is running.
    fn light(&self) -> Option<f32> {
        let t = (self.time - self.fallen_at - 0.3) / LAP;
        (t > 0.0 && t < self.laps).then(|| t.fract() * self.cards.len() as f32)
    }

    /// Drawing order: back to front, except that neighbours in the line follow which of them
    /// lies over the other.
    fn order(&self, view: &View) -> Vec<usize> {
        let n = self.cards.len();
        let eye = view.toward_viewer();
        let depth: Vec<f32> = self.cards.iter().map(|c| view.depth(c.pose.pos)).collect();
        // after[i]: cards that must wait for i; waits[i]: how many i waits for
        let mut after = vec![Vec::new(); n];
        let mut waits = vec![0u32; n];
        for i in 0..n.saturating_sub(1) {
            if !self.cards[i].linked {
                continue;
            }
            // card i is on the face side of card i + 1
            let (first, then) = if dot(self.cards[i + 1].pose.normal(), eye) > 0.0 {
                (i + 1, i)
            } else {
                (i, i + 1)
            };
            after[first].push(then);
            waits[then] += 1;
        }
        let mut ready: Vec<usize> = (0..n).filter(|&i| waits[i] == 0).collect();
        let mut out = Vec::with_capacity(n);
        while let Some(at) = (0..ready.len()).min_by(|&a, &b| {
            depth[ready[a]]
                .total_cmp(&depth[ready[b]])
                .then(ready[a].cmp(&ready[b]))
        }) {
            let i = ready.swap_remove(at);
            out.push(i);
            for &j in &after[i] {
                waits[j] -= 1;
                if waits[j] == 0 {
                    ready.push(j);
                }
            }
        }
        out
    }
}

impl Show for Dominoes {
    fn poses(&self) -> Vec<Pose> {
        self.cards.iter().map(|c| c.pose).collect()
    }

    fn cap(&self) -> f32 {
        self.end() + 1.0
    }
}

impl WinAnimation for Dominoes {
    fn id(&self) -> &'static str {
        INFO.id
    }

    fn start(&mut self, setup: WinSetup) {
        let mut rng = Rng::new(u64::from(setup.seed) ^ 0xd0_317e);
        self.laps = if setup.options.length > 1.2 { 2.0 } else { 1.0 };
        let props = Props::new(setup);
        let (n, canvas, card) = (props.len(), props.canvas(), props.card());
        let paths = strokes(n, &mut rng);
        // on the table a path is stretched so that it looks right from the camera
        let lie = |p: [f32; 2]| [p[0], p[1] / TILT.sin()];
        let paths: Vec<Vec<[f32; 2]>> = paths
            .iter()
            .map(|p| p.iter().map(|&q| lie(q)).collect())
            .collect();
        let all = paths.iter().flatten();
        let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]);
        for p in all {
            for a in 0..2 {
                lo[a] = lo[a].min(p[a]);
                hi[a] = hi[a].max(p[a]);
            }
        }
        let lengths: Vec<f32> = paths.iter().map(|p| length(p)).collect();
        let total: f32 = lengths.iter().sum();
        // as large as fits, with room for the cards themselves
        let mut fit = (canvas[0] * 0.8 / (hi[0] - lo[0]).max(0.1))
            .min(canvas[1] * 0.72 / ((hi[1] - lo[1]) * TILT.sin()).max(0.1));
        // few cards on a large board: a smaller shape, so each still reaches the next
        fit *= (card[1] / (LEAST_TALL * total * fit / n as f32)).min(1.0);
        let mid = [(lo[0] + hi[0]) / 2.0, (lo[1] + hi[1]) / 2.0];
        let view_at = |o| View::new(o, 0.0, TILT, 5.0 * canvas[0].max(canvas[1]));
        // the camera makes the near side larger and the cards reach past the path: measure
        // what is seen, make it smaller until it fits, and put it in the middle
        let (gap, height, view) = loop {
            let gap = total * fit / n as f32;
            let height = (TALL * gap).min(card[1]);
            let flat = view_at([0.0, 0.0]);
            let (mut top, mut end) = ([f32::MAX; 2], [f32::MIN; 2]);
            for p in paths.iter().flatten() {
                for (x, y) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                    let q = flat.project([
                        (p[0] - mid[0]) * fit + x * height * 0.7,
                        (p[1] - mid[1]) * fit + y * height * 0.7,
                        0.0,
                    ]);
                    for a in 0..2 {
                        top[a] = top[a].min(q[a]);
                        end[a] = end[a].max(q[a]);
                    }
                }
            }
            let fits = (0..2).all(|a| end[a] - top[a] <= canvas[a] * 0.97);
            if fits || fit < 1.0 {
                let o = |a: usize| (canvas[a] - top[a] - end[a]) / 2.0;
                break (gap, height, view_at([o(0), o(1)]));
            }
            fit *= 0.97;
        };
        self.size = height / card[1];
        let mut cards: Vec<Domino> = Vec::with_capacity(n);
        for (path, (&len, k)) in paths.iter().zip(lengths.iter().zip(share(n, &lengths))) {
            let closed = path.len() > 2 && path[0] == path[path.len() - 1];
            let step = len / if closed { k } else { k.max(2) - 1 } as f32;
            for j in 0..k {
                if cards.len() == n {
                    break;
                }
                let d = j as f32 * step;
                let p = along(path, d);
                let (a, b) = (
                    along(path, (d - step * 0.6).max(0.0)),
                    along(path, (d + step * 0.6).min(len)),
                );
                let l = (b[0] - a[0]).hypot(b[1] - a[1]).max(1e-6);
                let ahead = if l > 1e-5 {
                    [(b[0] - a[0]) / l, (b[1] - a[1]) / l, 0.0]
                } else {
                    [1.0, 0.0, 0.0]
                };
                let i = cards.len();
                cards.push(Domino {
                    base: [(p[0] - mid[0]) * fit, (p[1] - mid[1]) * fit, 0.0],
                    ahead,
                    deal_at: 0.0,
                    tip_at: 0.0,
                    fall: 0.0,
                    rest: if j + 1 == k {
                        std::f32::consts::FRAC_PI_2
                    } else {
                        REST
                    },
                    linked: j + 1 < k,
                    angle: 0.0,
                    pose: view.flat(props.home(i)),
                });
            }
        }
        let gap_t = DEAL_GAP.min(DEAL_SPAN / n as f32);
        let first = gap_t * n as f32 + DEAL + PAUSE;
        let step = WAVE_GAP.min(WAVE / n as f32);
        // the card reaches the next one after `step` seconds of falling
        let reach = (gap / height).min(0.95).asin();
        let fall = step * (REST / reach).sqrt();
        let mut t = first;
        for (i, c) in cards.iter_mut().enumerate() {
            c.deal_at = i as f32 * gap_t;
            c.tip_at = t;
            c.fall = fall.max(0.12);
            // slow at first, then faster
            t += step * (1.35 - 0.6 * i as f32 / n as f32);
        }
        self.fallen_at = cards.last().map_or(0.0, |c| c.tip_at + c.fall);
        self.cards = cards;
        self.view = Some(view);
        self.props = Some(props);
        self.time = 0.0;
    }

    fn step(&mut self, dt: f32) -> AnimState {
        let (Some(props), Some(view)) = (&self.props, &self.view) else {
            return AnimState::Finished;
        };
        self.time += dt;
        let t = self.time;
        let height = props.card()[1] * self.size;
        let light = self.light();
        let n = self.cards.len() as f32;
        for (i, c) in self.cards.iter_mut().enumerate() {
            let x = (t - c.tip_at) / c.fall;
            c.angle = if x <= 0.0 {
                0.0
            } else if x < 1.0 {
                c.rest * x * x
            } else {
                // a small bounce
                let y = (x - 1.0) * c.fall;
                c.rest - 0.1 * (-9.0 * y).exp() * (22.0 * y).sin().abs()
            };
            let mut pose = c.at(c.angle, self.size, height);
            let d = (t - c.deal_at) / DEAL;
            if d < 1.0 {
                let home = view.flat(props.home(i));
                pose = if d <= 0.0 {
                    home
                } else {
                    home.fly(&pose, d, view.toward_viewer(), height)
                };
            }
            if let Some(l) = light {
                // the cards hop as the light passes
                let off = (l - i as f32 + n * 0.5).rem_euclid(n) - n * 0.5;
                pose.pos[2] += 0.22 * height * (-(off / 2.2).powi(2)).exp();
            }
            c.pose = pose;
        }
        if t >= self.end() {
            AnimState::Finished
        } else {
            AnimState::Running
        }
    }

    fn launched(&self) -> usize {
        self.cards.iter().filter(|c| self.time > c.deal_at).count()
    }

    fn paint(&mut self, painter: &Painter, env: &PaintEnv<'_>) {
        let Some(props) = &mut self.props else { return };
        props.load(env, "xmsol-win-dominoes");
        let mut lights = props.lights(env);
        let (Some(props), Some(view)) = (&self.props, &self.view) else {
            return;
        };
        let mut shadows = Mesh::default();
        let mut shapes = Vec::new();
        let mut flying = Vec::new();
        for i in self.order(view) {
            let c = &self.cards[i];
            if self.time <= c.deal_at {
                continue;
            }
            if self.time < c.deal_at + DEAL {
                flying.push(i);
                continue;
            }
            props.shadow(&mut shadows, env, view, &c.pose);
            props.draw(&mut shapes, env, view, i, &c.pose);
        }
        for i in flying {
            props.draw(&mut shapes, env, view, i, &self.cards[i].pose);
        }
        painter.add(Shape::mesh(shadows));
        painter.extend(shapes);

        // the light and its tail
        if let Some(l) = self.light() {
            let n = self.cards.len();
            let size = props.card()[1] * self.size;
            for k in 0..14 {
                let at = l - k as f32 * 0.6;
                if at < 0.0 {
                    break;
                }
                let i = (at as usize).min(n - 1);
                let j = if self.cards[i].linked { i + 1 } else { i };
                let p = add(
                    scale(self.cards[i].pose.pos, 1.0 - at.fract()),
                    scale(self.cards[j].pose.pos, at.fract()),
                );
                let fade = 1.0 - k as f32 / 14.0;
                lights.dot(
                    view.project(p),
                    size * (0.5 + 1.1 * fade),
                    [255, 205, 95],
                    0.75 * fade * smooth(l),
                );
            }
        }
        lights.paint(painter);
    }
}
