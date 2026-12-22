//! The bouncing card cascade: cards leave the foundations one by one, fall, bounce along the
//! bottom of the board and fly off the side, leaving a trail of stamped copies behind them.
//! They are launched evenly so that the last one leaves after about [`PLAY_TIME`], the closer
//! together the more cards there are; when the board is empty the next one goes at once.
//! A card makes at least one whole arch between two bounces off the floor: if it reaches a side
//! edge before that it bounces back, otherwise it leaves the screen there. Its bounces
//! get lower, but never lower than [`MIN_BOUNCE_CH`].

use egui::{Color32, Painter, Rect, pos2, vec2};

use super::canvas::TrailCanvas;
use super::{AnimState, FIXED_DT, PaintEnv, Rng, WinAnimInfo, WinAnimation, WinSetup};

pub const INFO: WinAnimInfo = WinAnimInfo {
    id: "cascade",
    name_key: "app-win-cascade",
    name: "Bouncing cards",
    description_key: "app-win-cascade-desc",
    description: "triggers a bouncing card-cascade animation across the green felt board, \
                  painting overlapping trails until the screen fills and prompts you to deal again",
    make,
};

fn make() -> Box<dyn WinAnimation> {
    Box::new(Cascade::default())
}

/// How long the whole cascade aims to last, in seconds, however many cards there are.
pub const PLAY_TIME: f32 = 60.0;
/// A single card that has not left after this many seconds is removed, or after this many of the
/// slowest trips across the board if that is longer: a safety net only.
const CARD_CAP: f32 = 12.0;
const CARD_CAP_TRIPS: f32 = 5.0;
/// Seconds between two stamps of a flying card.
const STAMP_DT: f32 = 1.0 / 60.0;
// The motion is that of the classic cascade: cards of 71x96 pixels at 60 frames a second, with
// a gravity of 0.98 pixels per frame, 2 to 6 pixels sideways and up to 16 upward.
/// Gravity in card heights per second squared.
pub const GRAVITY_CH: f32 = 0.98 * 3600.0 / 96.0;
/// Horizontal launch speed range in card widths per second.
pub const VX_CW: (f32, f32) = (2.0 * 60.0 / 71.0, 6.0 * 60.0 / 71.0);
/// Largest initial upward speed in card heights per second.
const VY0_CH: f32 = 16.0 * 60.0 / 96.0;
/// Share of its speed a card keeps when it bounces off the floor.
const RESTITUTION: f32 = 0.85;
/// No bounce off the floor is lower than this many card heights, so that a card keeps hopping
/// instead of sliding along the floor.
pub const MIN_BOUNCE_CH: f32 = 0.5;
/// Every card bounces off the floor at least this many times before it may leave: two make a
/// whole arch.
pub const MIN_FLOOR_BOUNCES: u32 = 2;

#[derive(Clone, Copy, Debug)]
pub struct Flyer {
    pub card: usize,
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub age: f32,
    /// How often it has bounced off the floor.
    pub floor_bounces: u32,
    stamp: f32,
}

impl Flyer {
    /// One step of the flight over a board of `size` with cards of `card`; `false` once it left.
    fn step(&mut self, dt: f32, size: [f32; 2], card: [f32; 2]) -> bool {
        let ([w, h], [cw, ch]) = (size, card);
        self.age += dt;
        self.vy += GRAVITY_CH * ch * dt;
        self.y += self.vy * dt;
        self.x += self.vx * dt;
        if self.y + ch >= h {
            self.y = h - ch;
            let least = (2.0 * GRAVITY_CH * MIN_BOUNCE_CH).sqrt() * ch;
            self.vy = -(self.vy * RESTITUTION).max(least);
            self.floor_bounces += 1;
        }
        // side edges: it only bounces back while its arch is still to come
        if self.floor_bounces < MIN_FLOOR_BOUNCES {
            if self.vx < 0.0 && self.x <= 0.0 {
                self.x = -self.x;
                self.vx = -self.vx;
            } else if self.vx > 0.0 && self.x + cw >= w {
                self.x = 2.0 * (w - cw) - self.x;
                self.vx = -self.vx;
            }
        }
        self.x < w && self.x + cw > 0.0
    }
}

#[derive(Default)]
pub struct Cascade {
    setup: Option<WinSetup>,
    canvas: Option<TrailCanvas>,
    /// All cards as they are launched.
    flights: Vec<Flyer>,
    /// Seconds between two launches.
    gap: f32,
    next: usize,
    active: Vec<Flyer>,
    /// When the next card is due.
    due: f32,
    time: f32,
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

    /// Longest time one card may take, in seconds.
    fn card_cap(&self) -> f32 {
        let trip = self.setup.as_ref().map_or(0.0, |s| {
            (s.canvas_px[0] as f32 / s.card_px[0] as f32 + 1.0) / VX_CW.0
        });
        CARD_CAP.max(CARD_CAP_TRIPS * trip)
    }

    /// Seconds after which the cascade is ended regardless; enough for every card.
    pub fn cap(&self) -> f32 {
        PLAY_TIME + self.card_cap()
    }

    /// How each card is launched, and the time between two launches with which the last of them
    /// has left after [`PLAY_TIME`]: found by flying them all once.
    fn plan(&mut self) {
        let Some(setup) = &self.setup else {
            return;
        };
        let mut rng = Rng::new(u64::from(setup.seed));
        let card = setup.card_px.map(|c| c as f32);
        let size = setup.canvas_px.map(|c| c as f32);
        let cap = self.card_cap();
        self.flights.clear();
        self.gap = f32::MAX;
        for (i, c) in setup.cards.iter().enumerate() {
            let [x, y] = c.pos_px;
            let away = if x + card[0] / 2.0 < size[0] / 2.0 {
                -1.0
            } else {
                1.0
            };
            let dir = if rng.unit() < 0.65 { away } else { -away };
            let flight = Flyer {
                card: i,
                x,
                y,
                vx: dir * rng.range(VX_CW.0, VX_CW.1) * card[0],
                vy: -rng.range(0.0, VY0_CH) * card[1],
                age: 0.0,
                floor_bounces: 0,
                stamp: STAMP_DT,
            };
            let mut f = flight;
            while f.step(FIXED_DT, size, card) && f.age <= cap {}
            if i > 0 {
                self.gap = self.gap.min((PLAY_TIME - f.age).max(0.0) / i as f32);
            }
            self.flights.push(flight);
        }
    }
}

impl WinAnimation for Cascade {
    fn id(&self) -> &'static str {
        "cascade"
    }

    fn start(&mut self, setup: WinSetup) {
        self.canvas = Some(TrailCanvas::new(setup.canvas_px));
        self.setup = Some(setup);
        self.plan();
        self.next = 0;
        self.active.clear();
        self.time = 0.0;
        self.due = 0.0;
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

        if self.next < n && (self.active.is_empty() || self.time >= self.due) {
            self.active.push(self.flights[self.next]);
            self.next += 1;
            // counted from when it was due, so that rounding to steps does not add up
            self.due = self.due.min(self.time) + self.gap;
        }

        let (card_cap, cap) = (self.card_cap(), self.cap());
        let setup = self.setup.as_ref().expect("started");
        let canvas = self.canvas.as_mut().expect("started");
        self.active.retain_mut(|f| {
            let here = f.step(dt, [w, h], [cw, ch]);
            f.stamp += dt;
            if f.stamp >= STAMP_DT {
                f.stamp -= STAMP_DT;
                canvas.stamp(
                    &setup.cards[f.card].bitmap,
                    f.x.round() as i32,
                    f.y.round() as i32,
                );
            }
            here && f.age <= card_cap
        });

        if (self.next >= n && self.active.is_empty()) || self.time >= cap {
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
