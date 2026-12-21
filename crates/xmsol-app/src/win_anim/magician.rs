//! The card magician: the whole deck goes through a routine of flourishes. A fan, a ribbon
//! spread that turns over in a wave and back, an arc from hand to hand, a turning rosette, and
//! a neat square-up.

use std::f32::consts::{PI, TAU};

use egui::{Mesh, Painter, Shape};

use super::origami::add;
use super::scene::{self, Pose, Props, Rot, Show, View, smooth};
use super::{AnimState, PaintEnv, Rng, WinAnimInfo, WinAnimation, WinSetup};

pub const INFO: WinAnimInfo = WinAnimInfo {
    id: "magician",
    name_key: "app-win-magician",
    name: "Card magician",
    description_key: "app-win-magician-desc",
    description: "the deck performs a routine: a wide fan, a ribbon that turns over in a wave, \
                  an arc from hand to hand, a spinning rosette, and a neat square-up",
    wins: 25,
    make,
};

fn make() -> Box<dyn WinAnimation> {
    Box::new(Magician::default())
}

/// Where the deck ends up, as a share of the board below its middle.
const CLOSE: f32 = 0.31;

/// How the deck is laid out.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Form {
    /// On the piles of the board.
    Piles,
    /// Squared up; the position is a share of the board, from its middle.
    Deck(f32, f32),
    Fan,
    /// Spread across the board, face up or turned over.
    Ribbon {
        over: bool,
    },
    /// Fanned all the way round, turning.
    Rosette,
}

/// How the cards get from one form to the next.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Way {
    /// Straight, rising a little.
    Slide,
    /// Turning over about the long edge.
    Turn,
    /// Flying in a high arc, spinning.
    Arc,
}

#[derive(Clone, Copy, Debug)]
struct Act {
    to: Form,
    way: Way,
    start: f32,
    /// Seconds per card, and over which the cards set off one after another.
    each: f32,
    spread: f32,
    /// The last card goes first.
    last_first: bool,
}

#[derive(Default)]
pub struct Magician {
    props: Option<Props>,
    view: Option<View>,
    acts: Vec<Act>,
    /// By place in the gathered deck, the lowest first (see `card_at`).
    poses: Vec<Pose>,
    /// Size of the cards during the routine.
    size: f32,
    time: f32,
    /// Seconds the rosette takes for its one turn, until it closes.
    rosette_time: f32,
    end: f32,
}

impl Magician {
    /// Simulated seconds since the start.
    pub fn time(&self) -> f32 {
        self.time
    }

    /// The forms of the routine in order (tests).
    pub fn forms(&self) -> Vec<Form> {
        self.acts.iter().map(|a| a.to).collect()
    }

    /// The card at a place of the deck. The cards come from the top of the piles down, and the
    /// lowest ones are gathered first: so every card lies on those that left before it, on the
    /// piles, on the way and in the deck.
    fn card_at(&self, place: usize) -> usize {
        self.poses.len() - 1 - place
    }

    /// Where the card at place `i` of the deck is in a form.
    fn pose_in(&self, form: Form, i: usize) -> Pose {
        let (props, view) = (self.props.as_ref().unwrap(), self.view.as_ref().unwrap());
        let (n, canvas) = (props.len(), props.canvas());
        let [cw, ch] = props.card().map(|v| v * self.size);
        // -0.5 ..= 0.5 along the deck
        let f = if n > 1 {
            i as f32 / (n - 1) as f32 - 0.5
        } else {
            0.0
        };
        let turned = |a: f32| Rot::about([0.0, 0.0, 1.0], a);
        // each card a hair above the one before
        let z = |k: usize| k as f32 * (0.12 * ch / n as f32).min(0.4);
        match form {
            Form::Piles => {
                let mut p = view.flat(props.home(self.card_at(i)));
                p.pos[2] = z(i);
                p
            }
            Form::Deck(x, y) => {
                let up = z(i);
                Pose {
                    pos: [x * canvas[0] - up * 0.7, y * canvas[1] - up * 0.7, up],
                    rot: Rot::NONE,
                    scale: self.size,
                }
            }
            Form::Fan => {
                let a = f * 2.5;
                let r = (canvas[0] * 0.3)
                    .min(canvas[1] * 0.72 - ch * 0.6)
                    .max(ch * 0.8);
                Pose {
                    pos: [r * a.sin(), canvas[1] * 0.36 - r * a.cos(), z(i)],
                    rot: turned(a),
                    scale: self.size,
                }
            }
            Form::Ribbon { over } => {
                let w = canvas[0] * 0.86 - cw;
                let x = f * w;
                // a gentle curve, like a spread by hand
                let y = canvas[1] * 0.05 * (1.0 - 4.0 * f * f);
                let lean = turned(-0.12 * f);
                Pose {
                    // turned over, the first card lies on top
                    pos: [x, y, z(if over { n - 1 - i } else { i })],
                    rot: if over {
                        lean.after(Rot::about([0.0, 1.0, 0.0], PI))
                    } else {
                        lean
                    },
                    scale: self.size,
                }
            }
            Form::Rosette => {
                let t = self.rosette_age(self.time);
                let a = self.rosette_angle(i, self.time);
                let r = (0.5 * canvas[1] - 0.55 * ch)
                    .min(canvas[0] * 0.4)
                    .min(ch * 1.6);
                let breathe = r * (0.86 + 0.14 * (t * 2.2).sin());
                Pose {
                    pos: [breathe * a.sin(), -breathe * a.cos(), z(i)],
                    rot: turned(a),
                    scale: self.size,
                }
            }
        }
    }

    fn rosette_age(&self, time: f32) -> f32 {
        let act = self.acts.iter().find(|a| a.to == Form::Rosette);
        (time - act.map_or(0.0, |a| a.start)).max(0.0)
    }

    /// How far card `i` of the rosette is turned: from half a turn left to half a turn right,
    /// and on as the rosette turns.
    fn rosette_angle(&self, i: usize, time: f32) -> f32 {
        let f = i as f32 / self.poses.len().max(1) as f32;
        // evenly from the first card to the last, so that the deck opens in one sweep
        (f - 0.5) * TAU + TAU * self.rosette_age(time) / self.rosette_time
    }

    fn pose_of(&self, i: usize) -> Pose {
        let n = self.props.as_ref().map_or(1, Props::len);
        let mut from = Form::Piles;
        let mut pose = self.pose_in(Form::Piles, i);
        for act in &self.acts {
            let k = if act.last_first { n - 1 - i } else { i };
            let off = act.start + act.spread * k as f32 / n as f32;
            let t = (self.time - off) / act.each;
            if t <= 0.0 {
                break;
            }
            let to = self.pose_in(act.to, i);
            if t >= 1.0 {
                pose = to;
            } else {
                let start = if from == Form::Piles {
                    pose
                } else {
                    self.pose_in(from, i)
                };
                pose = self.on_the_way(from, act.way, &start, &to, t);
                // The rosette turns while cards join and leave it. Follow its angle: the
                // shortest way there changes sides on the way.
                let turned = |a: f32| Rot::about([0.0, 0.0, 1.0], a);
                if act.to == Form::Rosette {
                    pose.rot = turned(self.rosette_angle(i, self.time) * smooth(t));
                } else if from == Form::Rosette {
                    // it has made one whole turn, so no card has more than half a turn to go
                    let left = self.rosette_angle(i, self.time) - TAU;
                    pose.rot = turned(left * (1.0 - smooth(t)));
                }
            }
            from = act.to;
        }
        pose
    }

    /// The order to draw the cards in, the lowest first.
    pub fn draw_order(&self) -> Vec<usize> {
        let (Some(props), Some(view)) = (&self.props, &self.view) else {
            return vec![];
        };
        let act = self.acts.iter().rev().find(|a| self.time >= a.start);
        // sliding cards keep the order of the deck, however high they rise
        if act.is_none_or(|a| a.way == Way::Slide) {
            return (0..self.poses.len()).collect();
        }
        let Some(Act {
            to: Form::Ribbon { over },
            way: Way::Turn,
            ..
        }) = act
        else {
            return scene::paint_order(view, props.card(), &self.poses);
        };
        // A turning ribbon: face up each card lies on the one to its left, face down on the one
        // to its right. The cards already turned lean over those that are not.
        let n = self.poses.len();
        let up = |i: &usize| props.faces_viewer(view, &self.poses[*i]);
        let faces = (0..n).filter(up);
        let backs = (0..n).rev().filter(|i| !up(i));
        if *over {
            faces.chain(backs).collect()
        } else {
            backs.chain(faces).collect()
        }
    }

    fn on_the_way(&self, from: Form, way: Way, a: &Pose, b: &Pose, t: f32) -> Pose {
        let props = self.props.as_ref().unwrap();
        let [cw, ch] = props.card().map(|v| v * self.size);
        let up = [0.0, 0.0, 1.0];
        match way {
            // cards of the deck keep their order: only those from the piles rise on the way
            Way::Slide => a.fly(b, t, up, if from == Form::Piles { 0.3 * ch } else { 0.0 }),
            Way::Turn => {
                let e = smooth(t);
                let mut p = a.blend(b, e);
                // about the card's own long side, so it ends exactly as it will lie; the edge
                // that no neighbour covers comes up first
                let way = if from == (Form::Ribbon { over: true }) {
                    -PI
                } else {
                    PI
                };
                p.rot = a.rot.after(Rot::about([0.0, 1.0, 0.0], way * e));
                p.pos = add(p.pos, [0.0, 0.0, 0.5 * cw * (e * PI).sin()]);
                p
            }
            Way::Arc => {
                let canvas = props.canvas();
                let mut p = a.blend(b, t);
                let high = 4.0 * t * (1.0 - t);
                p.pos[1] -= canvas[1] * 0.42 * high;
                p.pos[2] += 0.5 * ch * high;
                p.rot = Rot::about([0.0, 0.0, 1.0], TAU * smooth(t))
                    .after(Rot::about([0.0, 1.0, 0.0], TAU * t));
                p
            }
        }
    }
}

impl Show for Magician {
    fn poses(&self) -> Vec<Pose> {
        self.poses.clone()
    }

    fn cap(&self) -> f32 {
        self.end + 0.5
    }
}

impl WinAnimation for Magician {
    fn id(&self) -> &'static str {
        INFO.id
    }

    fn start(&mut self, setup: WinSetup) {
        let mut rng = Rng::new(u64::from(setup.seed) ^ 0x3a_91c0);
        let length = setup.options.length;
        let props = Props::new(setup);
        let (canvas, card) = (props.canvas(), props.card());
        self.size = (canvas[1] * 0.3 / card[1])
            .min(canvas[0] * 0.2 / card[0])
            .min(1.15);
        // the arc goes from one side to the other
        let side = if rng.unit() < 0.5 { -0.33 } else { 0.33 };
        let mut t = 0.0;
        let mut acts = Vec::new();
        let mut act = |to, way, each: f32, spread: f32, last_first, hold: f32| {
            acts.push(Act {
                to,
                way,
                start: t,
                each,
                spread,
                last_first,
            });
            t += each + spread + hold;
        };
        act(Form::Deck(0.0, 0.1), Way::Slide, 0.7, 1.1, false, 0.25);
        act(Form::Fan, Way::Slide, 0.7, 0.6, true, 0.8);
        act(Form::Deck(-0.38, 0.0), Way::Slide, 0.5, 0.4, false, 0.15);
        act(
            Form::Ribbon { over: false },
            Way::Slide,
            0.45,
            0.6,
            true,
            0.4,
        );
        act(
            Form::Ribbon { over: true },
            Way::Turn,
            0.55,
            1.0,
            false,
            0.25,
        );
        act(
            Form::Ribbon { over: false },
            Way::Turn,
            0.55,
            1.0,
            true,
            0.35,
        );
        act(Form::Deck(side, 0.2), Way::Slide, 0.5, 0.5, side > 0.0, 0.2);
        act(Form::Deck(-side, 0.2), Way::Arc, 0.8, 1.9, false, 0.15);
        if length > 1.2 {
            act(Form::Deck(side, 0.2), Way::Arc, 0.7, 1.5, false, 0.15);
        }
        let (each, spread, hold) = (0.7, 0.8, 1.9 * length);
        act(Form::Rosette, Way::Slide, each, spread, false, hold);
        self.rosette_time = each + spread + hold;
        // below the prompt that follows
        act(Form::Deck(0.0, CLOSE), Way::Slide, 0.55, 0.5, true, 1.0);
        self.end = t;
        self.acts = acts;
        self.view = Some(View::top(canvas, 7.0 * card[1]));
        self.props = Some(props);
        self.time = 0.0;
        let n = self.props.as_ref().map_or(0, Props::len);
        self.poses = vec![
            Pose {
                pos: [0.0; 3],
                rot: Rot::NONE,
                scale: 1.0,
            };
            n
        ];
        self.poses = (0..n).map(|i| self.pose_in(Form::Piles, i)).collect();
    }

    fn step(&mut self, dt: f32) -> AnimState {
        if self.props.is_none() || self.time >= self.end {
            return AnimState::Finished;
        }
        self.time += dt;
        self.poses = (0..self.poses.len()).map(|i| self.pose_of(i)).collect();
        if self.time >= self.end {
            AnimState::Finished
        } else {
            AnimState::Running
        }
    }

    fn launched(&self) -> usize {
        // the first act takes the lowest cards of the piles first; the board can only hide them
        // from the top, so all are drawn here from the start
        if self.time > 0.0 { self.poses.len() } else { 0 }
    }

    fn paint(&mut self, painter: &Painter, env: &PaintEnv<'_>) {
        let Some(props) = &mut self.props else { return };
        props.load(env, "xmsol-win-magician");
        let mut lights = props.lights(env);
        let (Some(props), Some(view)) = (&self.props, &self.view) else {
            return;
        };
        let order = self.draw_order();
        // the squared-up deck shimmers at the end
        let last = self
            .acts
            .last()
            .map_or(0.0, |a| a.start + a.each + a.spread);
        let shine = ((self.time - last) / 0.9).clamp(0.0, 1.0);
        if shine > 0.0 && shine < 1.0 {
            let c = view.project([0.0, CLOSE * props.canvas()[1], 0.0]);
            let size = props.card()[1] * self.size;
            lights.dot(
                c,
                size * (2.0 + 2.5 * shine),
                [255, 205, 95],
                0.8 * (1.0 - shine),
            );
            for k in 0..28 {
                let a = k as f32 / 28.0 * TAU;
                let r = size * (0.5 + 1.5 * smooth(shine)) * (1.0 + 0.12 * (k % 3) as f32);
                let d = [a.cos(), a.sin()];
                lights.streak(
                    [c[0] + d[0] * r, c[1] + d[1] * r],
                    d,
                    size * 0.22,
                    size * 0.07,
                    [255, 230, 160],
                    1.0 - shine,
                );
            }
        }
        lights.paint(painter);
        let mut shadows = Mesh::default();
        let mut shapes = Vec::new();
        for &i in &order {
            // squared-up cards share one shadow
            if i % 4 == 0 || self.poses[i].pos[2] > 0.1 * props.card()[1] {
                props.shadow(&mut shadows, env, view, &self.poses[i]);
            }
            // among so many cards, one seen exactly from the edge is only a broken line
            if props.shows(view, &self.poses[i]) > 0.035 {
                props.draw(&mut shapes, env, view, self.card_at(i), &self.poses[i]);
            }
        }
        painter.add(Shape::mesh(shadows));
        painter.extend(shapes);
    }
}
