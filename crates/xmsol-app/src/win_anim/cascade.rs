//! The bouncing card cascade: cards leave the foundations one at a time, fall, bounce along the
//! bottom of the board and fly off the side, leaving a trail of stamped copies behind them.
//! A card that reaches a side edge while it is in the upper third of the board bounces back
//! the other way instead; lower down it leaves the screen.

use egui::{Color32, Painter, Rect, pos2, vec2};

use super::canvas::TrailCanvas;
use super::{AnimState, PaintEnv, Rng, WinAnimInfo, WinAnimation, WinSetup};

pub const INFO: WinAnimInfo = WinAnimInfo {
    id: "cascade",
    name_key: "app-win-cascade",
    name: "Bouncing cards",
    description_key: "app-win-cascade-desc",
    description: "triggers a bouncing card-cascade animation across the green felt board, \
                  painting overlapping trails until the screen fills and prompts you to deal again",
    wins: 0,
    make,
};

fn make() -> Box<dyn WinAnimation> {
    Box::new(Cascade::default())
}

/// How many cards may be in flight at once; the next one is launched when fewer are.
/// `1` is the classic "next card when the previous has left".
pub const MAX_ACTIVE: usize = 1;
/// Minimum seconds between two launches.
pub const LAUNCH_GAP: f32 = 0.0;
/// Minimum safety cap for the whole animation, in seconds.
pub const TOTAL_CAP: f32 = 90.0;
/// Safety allowance per card, in seconds: well above a card's usual time on screen (about
/// 1.5–3 s, longer when it bounces back off a side), so the cap only stops a runaway animation
/// and two- and four-deck games still launch every card.
const SECONDS_PER_CARD_CAP: f32 = 4.0;

/// Seconds after which an `n`-card cascade is ended regardless.
pub fn total_cap(n: usize) -> f32 {
    TOTAL_CAP.max(SECONDS_PER_CARD_CAP * n as f32)
}
/// A single card that has not left after this many seconds is removed.
const CARD_CAP: f32 = 12.0;
/// Seconds between two stamps of a flying card.
const STAMP_DT: f32 = 1.0 / 75.0;
/// Gravity in card heights per second squared.
const GRAVITY_CH: f32 = 16.0;
/// Horizontal speed range in card widths per second.
const VX_CW: (f32, f32) = (6.0, 13.0);
/// Largest initial upward speed in card heights per second.
const VY0_CH: f32 = 3.0;
/// Bounce restitution range.
const RESTITUTION: (f32, f32) = (0.75, 0.85);
/// A bounce slower than this (card heights per second) is replaced by a push.
const MIN_BOUNCE_CH: f32 = 1.5;
/// A card whose centre is above this fraction of the board height when it reaches a side edge
/// bounces back; below it, the card flies off the screen.
pub const SIDE_BOUNCE_ZONE: f32 = 1.0 / 3.0;

#[derive(Clone, Copy, Debug)]
pub struct Flyer {
    pub card: usize,
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub restitution: f32,
    pub age: f32,
    stamp: f32,
}

#[derive(Default)]
pub struct Cascade {
    setup: Option<WinSetup>,
    canvas: Option<TrailCanvas>,
    rng: Option<Rng>,
    next: usize,
    active: Vec<Flyer>,
    time: f32,
    last_launch: f32,
    state: Option<AnimState>,
}

impl Cascade {
    pub fn flyers(&self) -> &[Flyer] {
        &self.active
    }

    pub fn canvas(&self) -> Option<&TrailCanvas> {
        self.canvas.as_ref()
    }

    /// Pixels the last upload would send (for measurements).
    pub fn canvas_mut(&mut self) -> Option<&mut TrailCanvas> {
        self.canvas.as_mut()
    }

    fn launch(&mut self) {
        let (Some(setup), Some(rng)) = (&self.setup, &mut self.rng) else {
            return;
        };
        let card = &setup.cards[self.next];
        let [cw, ch] = [setup.card_px[0] as f32, setup.card_px[1] as f32];
        let w = setup.canvas_px[0] as f32;
        let (x, y) = (card.pos_px[0], card.pos_px[1]);
        let away = if x + cw / 2.0 < w / 2.0 { -1.0 } else { 1.0 };
        let dir = if rng.unit() < 0.65 { away } else { -away };
        let vx = dir * rng.range(VX_CW.0, VX_CW.1) * cw;
        let vy = -rng.range(0.0, VY0_CH) * ch;
        let restitution = rng.range(RESTITUTION.0, RESTITUTION.1);
        self.active.push(Flyer {
            card: self.next,
            x,
            y,
            vx,
            vy,
            restitution,
            age: 0.0,
            stamp: STAMP_DT,
        });
        self.next += 1;
        self.last_launch = self.time;
    }
}

impl WinAnimation for Cascade {
    fn id(&self) -> &'static str {
        "cascade"
    }

    fn start(&mut self, setup: WinSetup) {
        self.canvas = Some(TrailCanvas::new(setup.canvas_px));
        self.rng = Some(Rng::new(u64::from(setup.seed)));
        self.setup = Some(setup);
        self.next = 0;
        self.active.clear();
        self.time = 0.0;
        self.last_launch = f32::NEG_INFINITY;
        self.state = Some(AnimState::Running);
    }

    fn step(&mut self, dt: f32) -> AnimState {
        let Some(setup) = &self.setup else {
            return AnimState::Finished;
        };
        if self.state == Some(AnimState::Finished) {
            return AnimState::Finished;
        }
        let n = setup.cards.len();
        let [cw, ch] = [setup.card_px[0] as f32, setup.card_px[1] as f32];
        let [w, h] = [setup.canvas_px[0] as f32, setup.canvas_px[1] as f32];
        self.time += dt;

        while self.next < n
            && self.active.len() < MAX_ACTIVE
            && self.time - self.last_launch >= LAUNCH_GAP
        {
            self.launch();
        }

        let g = GRAVITY_CH * ch;
        let setup = self.setup.as_ref().expect("started");
        let canvas = self.canvas.as_mut().expect("started");
        let rng = self.rng.as_mut().expect("started");
        self.active.retain_mut(|f| {
            f.age += dt;
            f.vy += g * dt;
            f.y += f.vy * dt;
            f.x += f.vx * dt;
            if f.y + ch >= h {
                f.y = h - ch;
                f.vy = -f.vy * f.restitution;
                if f.vy.abs() < MIN_BOUNCE_CH * ch {
                    // it would stop bouncing: give it a push so it keeps going
                    f.vy = -rng.range(3.0, 5.0) * ch;
                }
            }
            // side edges: in the upper third the card bounces back the other way
            if f.y + ch / 2.0 < h * SIDE_BOUNCE_ZONE {
                if f.vx < 0.0 && f.x <= 0.0 {
                    f.x = -f.x;
                    f.vx = -f.vx;
                } else if f.vx > 0.0 && f.x + cw >= w {
                    f.x = 2.0 * (w - cw) - f.x;
                    f.vx = -f.vx;
                }
            }
            f.stamp += dt;
            if f.stamp >= STAMP_DT {
                f.stamp -= STAMP_DT;
                canvas.stamp(
                    &setup.cards[f.card].bitmap,
                    f.x.round() as i32,
                    f.y.round() as i32,
                );
            }
            let gone = f.x >= w || f.x + cw <= 0.0 || f.age > CARD_CAP;
            !gone
        });

        if (self.next >= n && self.active.is_empty()) || self.time >= total_cap(n) {
            self.active.clear();
            self.state = Some(AnimState::Finished);
        }
        self.state.unwrap_or(AnimState::Running)
    }

    fn launched(&self) -> usize {
        self.next
    }

    fn paint(&mut self, painter: &Painter, env: &PaintEnv<'_>) {
        let (Some(setup), Some(canvas)) = (&self.setup, &mut self.canvas) else {
            return;
        };
        let tex = canvas.upload(env.ctx);
        let size = vec2(setup.canvas_px[0] as f32, setup.canvas_px[1] as f32) / env.ppp;
        painter.image(
            tex,
            Rect::from_min_size(env.origin, size),
            Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
            Color32::WHITE,
        );
        let card = vec2(setup.card_px[0] as f32, setup.card_px[1] as f32) / env.ppp;
        for f in &self.active {
            let at = env.origin + vec2(f.x.round(), f.y.round()) / env.ppp;
            env.cp.paint_face(
                painter,
                Rect::from_min_size(at, card),
                setup.cards[f.card].face,
            );
        }
    }
}
