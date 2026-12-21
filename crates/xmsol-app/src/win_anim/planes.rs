//! Paper planes: each card folds into a plane and glides around the board. Now and then one
//! loops the loop, and two that meet tumble before they catch themselves. When the time is up
//! they sail off.

use std::f32::consts::{PI, TAU};

use egui::{Mesh, Painter, Shape};

use super::butterfly::flight_scale;
use super::origami::{V3, cross, normalize};
use super::paper::{self, Plane, Tri};
use super::scene::{Pose, Props, Rot, Show, View, mix, smooth};
use super::soft_shadow::SoftShadow;
use super::{AnimState, PaintEnv, Rng, WinAnimInfo, WinAnimation, WinSetup};

pub const INFO: WinAnimInfo = WinAnimInfo {
    id: "planes",
    name_key: "app-win-planes",
    name: "Paper planes",
    description_key: "app-win-planes-desc",
    description: "each card folds into a paper plane that glides, loops and sometimes bumps \
                  into another, then sails away",
    wins: 10,
    make,
};

fn make() -> Box<dyn WinAnimation> {
    Box::new(Planes::default())
}

const LIFT: f32 = 0.3;
const FOLD: f32 = 1.2;
const GAP: f32 = 0.08;
const SPAN: f32 = 3.5;
/// Cruising speed, card widths per second.
const SPEED: (f32, f32) = (2.4, 3.6);
/// Loop: radians per second.
const LOOP_RATE: f32 = 4.2;
/// Seconds between two loops of one plane.
const LOOP_EVERY: (f32, f32) = (2.5, 8.0);
const TUMBLE: f32 = 0.9;
/// No second bump for this long.
const CALM: f32 = 3.0;
const LEAVE_SPREAD: f32 = 2.0;
const EXIT_CAP: f32 = 8.0;
/// How far the wings are turned to the viewer in level flight.
const SHOW: f32 = 0.85;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Waiting,
    Folding,
    Gliding,
    Looping,
    Tumbling,
    Gone,
}

#[derive(Clone, Debug)]
pub struct Flyer {
    pub stage: Stage,
    launch: f32,
    /// Position on the board, from its middle.
    pub pos: [f32; 2],
    /// Way it flies (0 is to the right, growing clockwise) and its speed.
    heading: f32,
    speed: f32,
    /// Which side is up: the loop goes that way.
    side: f32,
    target: [f32; 2],
    until: f32,
    next_loop: f32,
    turned: f32,
    calm_until: f32,
    tumble: (V3, f32),
    height: f32,
    leave_at: f32,
    rng: Rng,
}

#[derive(Default)]
pub struct Planes {
    props: Option<Props>,
    shadows: SoftShadow,
    view: Option<View>,
    flyers: Vec<Flyer>,
    poses: Vec<Pose>,
    folded: Vec<f32>,
    tris: Vec<Tri>,
    size: f32,
    time: f32,
    pub flight_end: f32,
    /// Loops flown and bumps so far.
    pub loops: usize,
    pub bumps: usize,
}

fn wrap(a: f32) -> f32 {
    (a + PI).rem_euclid(TAU) - PI
}

fn aim(rng: &mut Rng, canvas: [f32; 2]) -> [f32; 2] {
    [
        canvas[0] * rng.range(-0.4, 0.4),
        canvas[1] * rng.range(-0.36, 0.36),
    ]
}

/// The pose of a plane flying along `heading`, its top turned to the side `side` of the path
/// and, by `show`, to the viewer.
fn attitude(heading: f32, side: f32, show: f32) -> Rot {
    let (s, c) = heading.sin_cos();
    let ahead = [c, s, 0.0];
    let (sv, cv) = show.sin_cos();
    // up the screen when flying to the right
    let up = normalize([s * side * cv, -c * side * cv, sv]);
    let tail = [-ahead[0], -ahead[1], 0.0];
    Rot::from_axes(cross(tail, up), tail)
}

impl Planes {
    pub fn flyers(&self) -> &[Flyer] {
        &self.flyers
    }

    fn bump(&mut self) {
        let props = self.props.as_ref().unwrap();
        let near = props.card()[0] * self.size * 0.55;
        let t = self.time;
        for i in 0..self.flyers.len() {
            for j in i + 1..self.flyers.len() {
                let free =
                    |f: &Flyer| f.stage == Stage::Gliding && t > f.calm_until && t < f.leave_at;
                let (a, b) = (&self.flyers[i], &self.flyers[j]);
                if !free(a) || !free(b) {
                    continue;
                }
                let d = [a.pos[0] - b.pos[0], a.pos[1] - b.pos[1]];
                // only when they really meet, not when flying side by side
                if d[0].hypot(d[1]) > near || wrap(a.heading - b.heading).abs() < 1.0 {
                    continue;
                }
                self.bumps += 1;
                for k in [i, j] {
                    let f = &mut self.flyers[k];
                    f.stage = Stage::Tumbling;
                    f.until = t + TUMBLE;
                    f.calm_until = t + TUMBLE + CALM;
                    f.tumble = (
                        [f.rng.range(-1.0, 1.0), f.rng.range(-1.0, 1.0), 0.6],
                        f.rng.range(8.0, 13.0),
                    );
                }
            }
        }
    }

    fn fly(&mut self, i: usize, dt: f32) {
        let props = self.props.as_ref().unwrap();
        let (canvas, card) = (props.canvas(), props.card());
        let t = self.time;
        let f = &mut self.flyers[i];
        let age = t - f.launch;
        if age <= 0.0 || f.stage == Stage::Gone {
            return;
        }
        let k = ((age - LIFT) / FOLD).clamp(0.0, 1.0);
        self.folded[i] = k;
        let high = card[1] * (0.5 + f.height) * smooth(age / (LIFT + FOLD));
        let scale = mix(1.0, self.size, smooth(k));
        if k < 1.0 {
            f.stage = Stage::Folding;
            // slides off the pile while it folds, turning the way it will fly
            let go = smooth((k - 0.35) / 0.65);
            f.pos[0] += f.heading.cos() * f.speed * go * dt;
            f.pos[1] += f.heading.sin() * f.speed * go * dt;
            let tip = Rot::about([1.0, 0.0, 0.0], 0.45 * (k * PI).sin());
            let turn = smooth((k - 0.7) / 0.3);
            self.poses[i] = Pose {
                pos: [f.pos[0], f.pos[1], high],
                rot: tip.slerp(attitude(f.heading, f.side, SHOW), turn),
                scale,
            };
            return;
        }
        let leaving = t >= f.leave_at;
        match f.stage {
            Stage::Folding => {
                f.stage = Stage::Gliding;
                f.next_loop = t + f.rng.range(0.6, LOOP_EVERY.1);
            }
            Stage::Tumbling if t >= f.until => {
                f.stage = Stage::Gliding;
                f.target = aim(&mut f.rng, canvas);
            }
            Stage::Looping if f.turned >= TAU => {
                f.stage = Stage::Gliding;
                f.next_loop = t + f.rng.range(LOOP_EVERY.0, LOOP_EVERY.1);
            }
            _ => {}
        }
        let mut speed = f.speed;
        match f.stage {
            Stage::Gliding => {
                let to = [f.target[0] - f.pos[0], f.target[1] - f.pos[1]];
                let inside = f.pos[0].abs() < canvas[0] * 0.36 && f.pos[1].abs() < canvas[1] * 0.3;
                if leaving {
                    // straight on, the nearer way out to the left or right
                    let out = if f.heading.cos() >= 0.0 {
                        -0.25
                    } else {
                        PI + 0.25
                    };
                    f.heading += wrap(out - f.heading).clamp(-1.6 * dt, 1.6 * dt);
                    speed *= 1.0 + 0.9 * smooth((t - f.leave_at) / 1.5);
                } else {
                    if to[0].hypot(to[1]) < card[0] {
                        f.target = aim(&mut f.rng, canvas);
                    }
                    let want = wrap(to[1].atan2(to[0]) - f.heading);
                    f.heading += want.clamp(-1.5 * dt, 1.5 * dt);
                    if t >= f.next_loop && inside {
                        f.stage = Stage::Looping;
                        f.turned = 0.0;
                        self.loops += 1;
                    }
                }
                // faster downhill
                speed *= 1.0 + 0.25 * f.heading.sin();
                // keep the top of the plane up the screen
                let want = if f.heading.cos() >= 0.0 { 1.0 } else { -1.0 };
                f.side += (want - f.side) * (1.0 - (-3.0 * dt).exp());
            }
            Stage::Looping => {
                let side = if f.side >= 0.0 { 1.0 } else { -1.0 };
                f.side = side;
                f.heading = wrap(f.heading - side * LOOP_RATE * dt);
                f.turned += LOOP_RATE * dt;
                speed *= 1.25;
            }
            Stage::Tumbling => {
                speed *= 0.35;
                f.pos[1] += 0.7 * card[1] * dt * (1.0 - (f.until - t) / TUMBLE);
            }
            _ => {}
        }
        f.pos[0] += f.heading.cos() * speed * dt;
        f.pos[1] += f.heading.sin() * speed * dt;
        // stays on the board until it is time to go
        if !leaving {
            for a in 0..2 {
                let lim = canvas[a] / 2.0 - 0.3 * card[0];
                f.pos[a] = f.pos[a].clamp(-lim, lim);
            }
        }
        let rot = if f.stage == Stage::Tumbling {
            // ends the way it will fly on
            let left = ((f.until - t) / TUMBLE).clamp(0.0, 1.0);
            Rot::about(f.tumble.0, f.tumble.1 * left * left)
                .after(attitude(f.heading, f.side, SHOW))
        } else {
            // changing sides it rolls over with its top to the viewer
            attitude(f.heading, f.side, SHOW)
        };
        self.poses[i] = Pose {
            pos: [f.pos[0], f.pos[1], high],
            rot,
            scale,
        };
        let far = card[1];
        if leaving
            && (f.pos[0].abs() > canvas[0] / 2.0 + far || f.pos[1].abs() > canvas[1] / 2.0 + far)
        {
            f.stage = Stage::Gone;
        }
    }
}

impl Show for Planes {
    fn poses(&self) -> Vec<Pose> {
        self.poses.clone()
    }

    fn cap(&self) -> f32 {
        self.flight_end + LEAVE_SPREAD + EXIT_CAP
    }
}

impl WinAnimation for Planes {
    fn id(&self) -> &'static str {
        INFO.id
    }

    fn start(&mut self, setup: WinSetup) {
        let mut master = Rng::new(u64::from(setup.seed) ^ 0x9_1a4e5);
        let flight = setup.options.flight_seconds.max(0.0);
        let props = Props::new(setup);
        let (n, canvas, card) = (props.len(), props.canvas(), props.card());
        self.size = (flight_scale(n, canvas, card) * 1.35).min(0.85);
        let gap = GAP.min(SPAN / n as f32);
        self.flight_end = gap * n as f32 + LIFT + FOLD + flight;
        self.flyers = (0..n)
            .map(|i| {
                let mut rng = Rng::new(master.next_u64());
                let home = props.home(i);
                let pos = [home[0] - canvas[0] / 2.0, home[1] - canvas[1] / 2.0];
                let target = aim(&mut rng, canvas);
                let heading = (target[1] - pos[1]).atan2(target[0] - pos[0]);
                Flyer {
                    stage: Stage::Waiting,
                    launch: i as f32 * gap,
                    pos,
                    heading,
                    speed: card[0] * rng.range(SPEED.0, SPEED.1),
                    side: if heading.cos() >= 0.0 { 1.0 } else { -1.0 },
                    target,
                    until: 0.0,
                    next_loop: 0.0,
                    turned: 0.0,
                    calm_until: i as f32 * gap + LIFT + FOLD + CALM,
                    tumble: ([0.0, 0.0, 1.0], 0.0),
                    height: rng.range(0.0, 0.8),
                    leave_at: self.flight_end + rng.range(0.0, LEAVE_SPREAD),
                    rng,
                }
            })
            .collect();
        self.poses = self
            .flyers
            .iter()
            .map(|f| Pose {
                pos: [f.pos[0], f.pos[1], 0.0],
                rot: Rot::NONE,
                scale: 1.0,
            })
            .collect();
        self.folded = vec![0.0; n];
        self.tris = paper::triangles(&Plane {
            f: 0.0,
            aspect: card[0] / card[1],
        });
        self.view = Some(View::top(canvas, 8.0 * card[1]));
        self.props = Some(props);
        self.time = 0.0;
        self.loops = 0;
        self.bumps = 0;
    }

    fn step(&mut self, dt: f32) -> AnimState {
        if self.props.is_none() {
            return AnimState::Finished;
        }
        self.time += dt;
        for i in 0..self.flyers.len() {
            self.fly(i, dt);
        }
        self.bump();
        if self.flyers.iter().all(|f| f.stage == Stage::Gone) || self.time >= self.cap() {
            for f in &mut self.flyers {
                f.stage = Stage::Gone;
            }
            AnimState::Finished
        } else {
            AnimState::Running
        }
    }

    fn launched(&self) -> usize {
        self.flyers.iter().filter(|f| self.time > f.launch).count()
    }

    fn paint(&mut self, painter: &Painter, env: &PaintEnv<'_>) {
        let Some(props) = &mut self.props else { return };
        props.load(env, "xmsol-win-planes");
        let (Some(props), Some(view)) = (&self.props, &self.view) else {
            return;
        };
        let mut live: Vec<usize> = (0..self.flyers.len())
            .filter(|&i| self.time > self.flyers[i].launch && self.flyers[i].stage != Stage::Gone)
            .collect();
        live.sort_by(|&a, &b| {
            self.poses[a].pos[2]
                .total_cmp(&self.poses[b].pos[2])
                .then(b.cmp(&a))
        });
        let mut planes = Mesh::with_texture(props.atlas().tex.id());
        paper::begin_shadows(&mut self.shadows, props);
        let card = props.card();
        for i in live {
            let shape = Plane {
                f: self.folded[i],
                aspect: card[0] / card[1],
            };
            paper::draw(
                props,
                &mut planes,
                &mut self.shadows,
                env,
                view,
                i,
                &shape,
                &self.tris,
                &self.poses[i],
            );
        }
        self.shadows.paint(painter, env);
        painter.add(Shape::mesh(planes));
    }
}
