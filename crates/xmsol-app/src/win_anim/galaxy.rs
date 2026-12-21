//! Galaxy: night falls and the cards spiral into a slowly turning galaxy with glowing trails.
//! It draws together to a point, and bursts out as stars.

use std::f32::consts::TAU;

use egui::{Painter, Shape};

use super::fireworks::hue;
use super::origami::V3;
use super::scene::{Lights, Pose, Props, Rot, Show, View, mix, night, smooth};
use super::{AnimState, PaintEnv, Rng, WinAnimInfo, WinAnimation, WinSetup};

pub const INFO: WinAnimInfo = WinAnimInfo {
    id: "galaxy",
    name_key: "app-win-galaxy",
    name: "Galaxy",
    description_key: "app-win-galaxy-desc",
    description: "night falls and the cards spiral into a turning galaxy with glowing trails, \
                  which draws together to a point and bursts into stars",
    wins: 50,
    make,
};

fn make() -> Box<dyn WinAnimation> {
    Box::new(Galaxy::default())
}

const TILT: f32 = 0.85;
const YAW: f32 = 0.35;
/// Seconds a card takes to join the galaxy; all set off within the span.
const JOIN: f32 = 2.2;
const JOIN_SPAN: f32 = 2.8;
const JOIN_GAP: f32 = 0.09;
/// Seconds the finished galaxy turns.
const TURN: f32 = 4.5;
/// Seconds it takes to draw together, and the burst lasts.
const COLLAPSE: f32 = 1.5;
const BURST: f32 = 2.6;
/// Turns per second of the galaxy.
const SPIN: f32 = 0.11;
const ARMS: usize = 3;
/// How far an arm winds round from the core to the rim (radians).
const WIND: f32 = 3.6;
const DUST: usize = 620;
const STARS: usize = 420;

#[derive(Clone, Copy, Debug)]
struct Orbit {
    /// Distance from the core (share of the galaxy's radius) and angle on the disc.
    r: f32,
    angle: f32,
    z: f32,
}

#[derive(Clone, Copy, Debug)]
struct Star {
    dir: V3,
    speed: f32,
    size: f32,
    color: [u8; 3],
    twinkle: f32,
}

#[derive(Default)]
pub struct Galaxy {
    props: Option<Props>,
    view: Option<View>,
    orbits: Vec<Orbit>,
    dust: Vec<(Orbit, [u8; 3], f32)>,
    stars: Vec<Star>,
    poses: Vec<Pose>,
    radius: f32,
    size: f32,
    gap: f32,
    time: f32,
    /// When it starts to draw together.
    pub collapse: f32,
}

fn on_arm(rng: &mut Rng, r: f32, arm: usize, loose: f32) -> Orbit {
    Orbit {
        r,
        angle: arm as f32 / ARMS as f32 * TAU + r * WIND + rng.range(-loose, loose),
        z: rng.range(-0.05, 0.05) * (1.0 - r * 0.6),
    }
}

impl Galaxy {
    fn burst_at(&self) -> f32 {
        self.collapse + COLLAPSE
    }

    /// How far the disc has turned by `t`, and how large it is.
    fn disc(&self, t: f32) -> (f32, f32) {
        let k = ((t - self.collapse) / COLLAPSE).clamp(0.0, 1.0);
        // faster and faster as it shrinks
        (
            TAU * (SPIN * t + 1.3 * k * k * k),
            1.0 - k * k * (3.0 - 2.0 * k),
        )
    }

    /// A point of the disc in the world at time `t`.
    fn place(&self, o: &Orbit, t: f32) -> V3 {
        let (turn, size) = self.disc(t);
        let a = o.angle - turn;
        let r = o.r * self.radius * size;
        [r * a.cos(), r * a.sin(), o.z * self.radius * size]
    }

    fn pose_of(&self, i: usize, t: f32) -> Pose {
        let (props, view) = (self.props.as_ref().unwrap(), self.view.as_ref().unwrap());
        let home = view.flat(props.home(i));
        let k = (t - i as f32 * self.gap) / JOIN;
        if k <= 0.0 {
            return home;
        }
        let o = &self.orbits[i];
        let burst = t - self.burst_at();
        if burst >= 0.0 {
            // thrown out past the viewer
            let s = &self.stars[i % self.stars.len()];
            let e = smooth(burst / (BURST * 0.55));
            let far = self.radius * 2.6 * e;
            let v = view.undir([s.dir[0], s.dir[1], 0.55 + 0.3 * s.dir[2].abs()]);
            return Pose {
                pos: v.map(|c| c * far),
                rot: Rot::about(s.dir, 7.0 * burst).after(home.rot),
                scale: self.size * (0.15 + 1.9 * e),
            };
        }
        let p = self.place(o, t);
        let a = o.angle - self.disc(t).0;
        // lying along its orbit, on the disc
        let place = Pose {
            pos: p,
            rot: Rot::about([0.0, 0.0, 1.0], a),
            scale: self.size * mix(0.1, 1.0, self.disc(t).1),
        };
        if k >= 1.0 {
            return place;
        }
        // spiral in: swing round the middle while closing on the orbit
        let e = smooth(k);
        let mut pose = home.blend(&place, e);
        let away = (1.0 - e) * e * 2.4;
        let swing = Rot::about([0.0, 0.0, 1.0], 1.5 * away);
        pose.pos = swing.apply(pose.pos);
        pose.pos[2] += 0.25 * self.radius * (e * std::f32::consts::PI).sin();
        pose.rot = Rot::about([0.3, 1.0, 0.0], TAU * e).after(pose.rot);
        pose
    }

    /// How dark it is.
    fn dark(&self) -> f32 {
        let end = self.burst_at() + BURST;
        smooth(self.time / 1.4) * smooth((end - self.time) / 0.8)
    }

    fn paint_sky(&self, lights: &mut Lights, view: &View) {
        let t = self.time;
        let here = smooth((t - 0.8) / 2.5);
        let (_, size) = self.disc(t);
        let burst = t - self.burst_at();
        let mid = view.project([0.0; 3]);
        let unit = self.radius;
        if burst < 0.0 {
            for (o, color, bright) in &self.dust {
                let p = view.project(self.place(o, t));
                let tw = 0.75 + 0.25 * (t * 3.0 + o.angle * 9.0).sin();
                lights.dot(p, unit * 0.034 * (0.6 + bright), *color, here * bright * tw);
            }
            // the core, brighter as it draws together
            let hot = 1.0 - size;
            let c = unit * (0.95 - 0.6 * hot);
            lights.dot(mid, c * 1.6, [120, 110, 255], 0.35 * here);
            lights.dot(mid, c, [255, 225, 170], (0.6 + 0.4 * hot) * here);
            return;
        }
        // the flash and its ring
        let f = (1.0 - burst / 0.7).clamp(0.0, 1.0);
        lights.dot(mid, unit * (1.2 + 5.0 * (1.0 - f)), [255, 245, 225], f * f);
        let ring = unit * 2.6 * smooth(burst / 1.1);
        let fade = (1.0 - burst / 1.1).clamp(0.0, 1.0);
        if fade > 0.0 {
            for i in 0..72 {
                let a = i as f32 / 72.0 * TAU;
                let (s, c) = a.sin_cos();
                lights.streak(
                    [mid[0] + ring * c, mid[1] + ring * s],
                    [-s, c],
                    ring * 0.11 + 8.0,
                    unit * 0.07,
                    [150, 190, 255],
                    0.55 * fade,
                );
            }
        }
        let life = BURST;
        let k = burst / life;
        for s in &self.stars {
            // slowing down as they spread
            let d = unit * s.speed * (1.0 - (-2.6 * burst).exp());
            let v = unit * s.speed * 2.6 * (-2.6 * burst).exp();
            let p = [mid[0] + s.dir[0] * d, mid[1] + s.dir[1] * d];
            let l = s.dir[0].hypot(s.dir[1]).max(1e-3);
            let tw = 0.6 + 0.4 * (burst * 14.0 + s.twinkle).sin();
            lights.streak(
                p,
                [s.dir[0] / l, s.dir[1] / l],
                s.size + v * 0.05,
                s.size,
                s.color,
                (1.0 - k * k) * tw,
            );
        }
    }
}

impl Show for Galaxy {
    fn poses(&self) -> Vec<Pose> {
        self.poses.clone()
    }

    fn cap(&self) -> f32 {
        self.burst_at() + BURST + 0.5
    }
}

impl WinAnimation for Galaxy {
    fn id(&self) -> &'static str {
        INFO.id
    }

    fn start(&mut self, setup: WinSetup) {
        let mut rng = Rng::new(u64::from(setup.seed) ^ 0x6a1a_c5e1);
        let length = setup.options.length;
        let props = Props::new(setup);
        let (n, canvas, card) = (props.len(), props.canvas(), props.card());
        self.radius = (canvas[0] * 0.42).min(canvas[1] * 0.44 / TILT.sin());
        let view = View::new(
            [canvas[0] / 2.0, canvas[1] / 2.0],
            YAW,
            TILT,
            5.0 * self.radius,
        );
        // small enough for the arms to show
        let area = std::f32::consts::PI * self.radius * self.radius;
        self.size = (0.32 * area / (n as f32 * card[0] * card[1]))
            .sqrt()
            .clamp(0.16, 0.5);
        self.gap = JOIN_GAP.min(JOIN_SPAN / n as f32);
        self.orbits = (0..n)
            .map(|i| {
                // evenly by area, so the middle is not crowded
                let r = 0.2 + 0.78 * ((i as f32 + 0.5) / n as f32).sqrt();
                on_arm(&mut rng, r, i % ARMS, 0.22)
            })
            .collect();
        self.dust = (0..DUST)
            .map(|i| {
                let r = rng.unit().powf(0.7);
                let color = match rng.below(4) {
                    0 => [255, 215, 170],
                    1 => [170, 190, 255],
                    2 => [255, 170, 215],
                    _ => [225, 230, 255],
                };
                (
                    on_arm(&mut rng, r, i % ARMS, 0.55),
                    color,
                    rng.range(0.25, 1.0),
                )
            })
            .collect();
        self.stars = (0..STARS)
            .map(|_| {
                let a = rng.range(0.0, TAU);
                let z = rng.range(-1.0, 1.0);
                let q = (1.0 - z * z).sqrt().max(0.15);
                Star {
                    dir: [q * a.cos(), q * a.sin(), z],
                    speed: rng.range(0.4, 2.4),
                    size: self.radius * rng.range(0.035, 0.085),
                    color: hue(rng.unit()),
                    twinkle: rng.range(0.0, TAU),
                }
            })
            .collect();
        self.collapse = self.gap * n as f32 + JOIN + TURN * length;
        self.poses = (0..n).map(|i| view.flat(props.home(i))).collect();
        self.view = Some(view);
        self.props = Some(props);
        self.time = 0.0;
    }

    fn step(&mut self, dt: f32) -> AnimState {
        if self.props.is_none() {
            return AnimState::Finished;
        }
        self.time += dt;
        self.poses = (0..self.poses.len())
            .map(|i| self.pose_of(i, self.time))
            .collect();
        if self.time >= self.burst_at() + BURST {
            AnimState::Finished
        } else {
            AnimState::Running
        }
    }

    fn launched(&self) -> usize {
        (0..self.poses.len())
            .filter(|&i| self.time > i as f32 * self.gap)
            .count()
    }

    fn paint(&mut self, painter: &Painter, env: &PaintEnv<'_>) {
        let Some(props) = &mut self.props else { return };
        props.load(env, "xmsol-win-galaxy");
        let mut lights = props.lights(env);
        let (Some(props), Some(view)) = (&self.props, &self.view) else {
            return;
        };
        night(painter, env, props.canvas(), self.dark());
        self.paint_sky(&mut lights, view);
        let burst = self.time - self.burst_at();
        // trails: where each card was a moment ago
        if burst < 0.0 {
            for i in 0..self.poses.len() {
                let age = self.time - i as f32 * self.gap;
                if age <= 0.0 {
                    continue;
                }
                let color = hue(i as f32 / self.poses.len() as f32);
                let w = props.card()[1] * self.poses[i].scale;
                let mut last = view.project(self.poses[i].pos);
                for k in 1..=9 {
                    let back = k as f32 * 0.09;
                    if back > age {
                        break;
                    }
                    let p = view.project(self.pose_of(i, self.time - back).pos);
                    let d = [last[0] - p[0], last[1] - p[1]];
                    let l = d[0].hypot(d[1]);
                    if l > 0.01 {
                        let fade = 1.0 - k as f32 / 10.0;
                        lights.streak(
                            [(last[0] + p[0]) / 2.0, (last[1] + p[1]) / 2.0],
                            [d[0] / l, d[1] / l],
                            l * 1.8 + w * 0.2,
                            w * 0.55 * fade,
                            color,
                            0.55 * fade,
                        );
                    }
                    last = p;
                }
            }
        }
        lights.paint(painter);
        let mut shapes: Vec<Shape> = Vec::new();
        let mut order: Vec<usize> = (0..self.poses.len())
            .filter(|&i| self.time > i as f32 * self.gap)
            .collect();
        order.sort_by(|&a, &b| {
            view.depth(self.poses[a].pos)
                .total_cmp(&view.depth(self.poses[b].pos))
        });
        if burst < BURST * 0.6 {
            for i in order {
                props.draw(&mut shapes, env, view, i, &self.poses[i]);
            }
        }
        painter.extend(shapes);
    }
}
