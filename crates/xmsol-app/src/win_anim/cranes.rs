//! A flock of origami cranes: each card folds into a crane and joins a skein. The skeins sweep
//! around the board in formation, wings beating in a wave, and leave one after another.

use std::f32::consts::TAU;

use egui::{Mesh, Painter, Shape};

use super::butterfly::flight_scale;
use super::origami::normalize;
use super::paper::{self, Crane, Tri};
use super::scene::{Pose, Props, Rot, Show, View, mix, smooth};
use super::soft_shadow::SoftShadow;
use super::{AnimState, PaintEnv, Rng, WinAnimInfo, WinAnimation, WinSetup};

pub const INFO: WinAnimInfo = WinAnimInfo {
    id: "cranes",
    name_key: "app-win-cranes",
    name: "Flock of cranes",
    description_key: "app-win-cranes-desc",
    description: "each card folds into an origami crane; the cranes sweep around the board in \
                  formation, then fly away",
    wins: 35,
    make,
};

fn make() -> Box<dyn WinAnimation> {
    Box::new(Cranes::default())
}

const LIFT: f32 = 0.35;
const FOLD: f32 = 1.4;
/// Seconds a folded crane takes to find its place in the skein.
const JOIN: f32 = 1.8;
const GAP: f32 = 0.07;
const SPAN: f32 = 3.2;
/// Cranes in a skein.
const SKEIN: usize = 13;
/// Seconds between two skeins leaving, and the acceleration on the way out (board widths).
const LEAVE_GAP: f32 = 0.7;
const LEAVE_PULL: f32 = 0.55;
const EXIT_CAP: f32 = 7.0;
/// Seconds between two rows of a skein, and the sideways step (wing spans).
const ROW_LAG: f32 = 0.2;
const ROW_STEP: f32 = 0.5;

/// The path the leader of a skein follows.
#[derive(Clone, Copy, Debug)]
struct Course {
    speed: f32,
    phase: [f32; 2],
    waves: f32,
    wide: [f32; 2],
    height: f32,
    leave_at: f32,
    away: [f32; 2],
}

#[derive(Clone, Copy, Debug)]
struct Bird {
    launch: f32,
    skein: usize,
    row: f32,
    side: f32,
    beat: f32,
}

#[derive(Default)]
pub struct Cranes {
    props: Option<Props>,
    shadows: SoftShadow,
    view: Option<View>,
    birds: Vec<Bird>,
    courses: Vec<Course>,
    poses: Vec<Pose>,
    /// Fold progress and wing angle of each.
    shapes: Vec<Crane>,
    gone: Vec<bool>,
    tris: Vec<Tri>,
    size: f32,
    time: f32,
    pub flight_end: f32,
}

impl Cranes {
    pub fn gone(&self) -> usize {
        self.gone.iter().filter(|g| **g).count()
    }

    /// Where the leader's path is at time `t`.
    fn lead(&self, c: &Course, t: f32) -> [f32; 2] {
        let canvas = self.props.as_ref().unwrap().canvas();
        let a = t * c.speed;
        let mut p = [
            canvas[0] * (0.5 + c.wide[0] * (a + c.phase[0]).sin()),
            canvas[1] * (0.5 + c.wide[1] * (a * c.waves + c.phase[1]).sin()),
        ];
        let out = (t - c.leave_at).max(0.0);
        let pull = LEAVE_PULL * canvas[0] * out * out;
        p[0] += c.away[0] * pull;
        p[1] += c.away[1] * pull;
        p
    }

    /// Place in formation: position, heading and how sharply it turns.
    fn slot(&self, b: &Bird, t: f32) -> ([f32; 2], f32, f32) {
        let c = &self.courses[b.skein];
        let t = t - b.row * ROW_LAG;
        let heading = |t: f32| {
            let (p, q) = (self.lead(c, t - 0.02), self.lead(c, t + 0.02));
            (q[0] - p[0]).atan2(p[1] - q[1])
        };
        let h = heading(t);
        let turn = (heading(t + 0.1) - h + TAU * 0.5).rem_euclid(TAU) - TAU * 0.5;
        let p = self.lead(c, t);
        let span = self.props.as_ref().unwrap().card()[0] * self.size * 1.25;
        let off = b.side * b.row * ROW_STEP * span;
        ([p[0] + h.cos() * off, p[1] + h.sin() * off], h, turn / 0.1)
    }

    fn update(&mut self, i: usize) {
        let props = self.props.as_ref().unwrap();
        let (canvas, card) = (props.canvas(), props.card());
        let mid = [canvas[0] / 2.0, canvas[1] / 2.0];
        let b = self.birds[i];
        let age = self.time - b.launch;
        let home = props.home(i);
        let home = [home[0] - mid[0], home[1] - mid[1]];
        if age <= 0.0 {
            self.poses[i] = Pose {
                pos: [home[0], home[1], 0.0],
                rot: Rot::NONE,
                scale: 1.0,
            };
            return;
        }
        let f = ((age - LIFT) / FOLD).clamp(0.0, 1.0);
        let course = self.courses[b.skein];
        let (p, h, turn) = self.slot(&b, self.time);
        let up = Rot::about([0.0, 0.0, 1.0], h);
        // tail toward the player: seen a little from behind, banked into turns
        let bank = Rot::about([0.0, 1.0, 0.0], (turn * 0.35).clamp(-0.6, 0.6));
        let pitch = Rot::about([1.0, 0.0, 0.0], 0.25);
        let joined = smooth((age - LIFT - FOLD * 0.6) / JOIN);
        let rise = smooth(age / (LIFT + FOLD));
        // leaves its pile toward the middle of the board while it folds
        let drift = 0.35 * smooth((age - LIFT) / FOLD);
        let from = [home[0] * (1.0 - drift), home[1] * (1.0 - drift)];
        let fold_tip = Rot::about([1.0, 0.0, 0.0], 0.5 * (f * std::f32::consts::PI).sin());
        self.poses[i] = Pose {
            pos: [
                mix(from[0], p[0] - mid[0], joined),
                mix(from[1], p[1] - mid[1], joined),
                card[1] * (0.6 + course.height) * rise + 0.02 * b.row * card[1],
            ],
            rot: fold_tip.slerp(up.after(pitch).after(bank), joined),
            scale: mix(1.0, self.size, smooth(f)),
        };
        // the wings beat in a wave down the skein, gliding now and then
        let beat = TAU * (1.35 * self.time) - b.row * 0.55 + b.beat;
        let glide = smooth(2.5 * (self.time * 0.55 + b.skein as f32).sin() - 0.8);
        let start = smooth((age - LIFT - FOLD) / 0.5);
        self.shapes[i] = Crane {
            f,
            wing: 0.12 * smooth(f * 2.0 - 1.0)
                + start * (0.22 + 0.62 * beat.sin() * (1.0 - 0.85 * glide)),
        };
        let far = 1.2 * card[1];
        self.gone[i] = self.time > course.leave_at
            && joined >= 1.0
            && (p[0] < -far || p[0] > canvas[0] + far || p[1] < -far || p[1] > canvas[1] + far);
    }
}

impl Show for Cranes {
    fn poses(&self) -> Vec<Pose> {
        self.poses.clone()
    }

    fn cap(&self) -> f32 {
        self.flight_end + self.courses.len() as f32 * LEAVE_GAP + EXIT_CAP
    }
}

impl WinAnimation for Cranes {
    fn id(&self) -> &'static str {
        INFO.id
    }

    fn start(&mut self, setup: WinSetup) {
        let mut rng = Rng::new(u64::from(setup.seed) ^ 0xc4a_7e50);
        let flight = setup.options.flight_seconds.max(0.0);
        let props = Props::new(setup);
        let (n, canvas, card) = (props.len(), props.canvas(), props.card());
        self.size = (flight_scale(n, canvas, card) * 1.1).min(0.62);
        let gap = GAP.min(SPAN / n as f32);
        self.flight_end = gap * n as f32 + LIFT + FOLD + JOIN + flight;
        let skeins = n.div_ceil(SKEIN);
        let first = rng.range(0.0, TAU);
        self.courses = (0..skeins)
            .map(|k| {
                // the skeins follow each other around, each on its own height and curve
                let share = k as f32 / skeins as f32;
                let away = normalize([rng.range(-1.0, 1.0), -0.7, 0.0]);
                Course {
                    speed: rng.range(0.55, 0.66),
                    phase: [first + share * TAU, first * 1.7 + share * TAU * 2.0],
                    waves: if k % 2 == 0 { 2.0 } else { 1.0 },
                    wide: [rng.range(0.28, 0.34), rng.range(0.2, 0.27)],
                    height: 0.25 * k as f32,
                    leave_at: self.flight_end + k as f32 * LEAVE_GAP,
                    away: [away[0], away[1]],
                }
            })
            .collect();
        self.birds = (0..n)
            .map(|i| {
                let k = i % SKEIN;
                Bird {
                    launch: i as f32 * gap,
                    skein: i / SKEIN,
                    row: k.div_ceil(2) as f32,
                    side: if k.is_multiple_of(2) { 1.0 } else { -1.0 },
                    beat: rng.range(-0.3, 0.3),
                }
            })
            .collect();
        self.tris = paper::triangles(&Crane::default());
        self.poses = vec![
            Pose {
                pos: [0.0; 3],
                rot: Rot::NONE,
                scale: 1.0
            };
            n
        ];
        self.shapes = vec![Crane::default(); n];
        self.gone = vec![false; n];
        self.view = Some(View::top(canvas, 9.0 * card[1]));
        self.props = Some(props);
        self.time = 0.0;
        for i in 0..n {
            self.update(i);
        }
    }

    fn step(&mut self, dt: f32) -> AnimState {
        if self.props.is_none() {
            return AnimState::Finished;
        }
        self.time += dt;
        for i in 0..self.birds.len() {
            if !self.gone[i] {
                self.update(i);
            }
        }
        if self.gone.iter().all(|g| *g) || self.time >= self.cap() {
            self.gone.fill(true);
            AnimState::Finished
        } else {
            AnimState::Running
        }
    }

    fn launched(&self) -> usize {
        self.birds.iter().filter(|b| self.time > b.launch).count()
    }

    fn paint(&mut self, painter: &Painter, env: &PaintEnv<'_>) {
        let Some(props) = &mut self.props else { return };
        props.load(env, "xmsol-win-cranes");
        let (Some(props), Some(view)) = (&self.props, &self.view) else {
            return;
        };
        let mut live: Vec<usize> = (0..self.birds.len())
            .filter(|&i| self.time > self.birds[i].launch && !self.gone[i])
            .collect();
        live.sort_by(|&a, &b| {
            self.poses[a].pos[2]
                .total_cmp(&self.poses[b].pos[2])
                .then(b.cmp(&a))
        });
        let mut cranes = Mesh::with_texture(props.atlas().tex.id());
        paper::begin_shadows(&mut self.shadows, props);
        for i in live {
            paper::draw(
                props,
                &mut cranes,
                &mut self.shadows,
                env,
                view,
                i,
                &self.shapes[i],
                &self.tris,
                &self.poses[i],
            );
        }
        self.shadows.paint(painter, env);
        painter.add(Shape::mesh(cranes));
    }
}
