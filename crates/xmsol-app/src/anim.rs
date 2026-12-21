//! Replays the engine's `CardsMoved` / `Revealed` events as animation steps on a [`Display`].

use std::collections::VecDeque;

use xmsol_core::{AnimKind, Card, Event};
use xmsol_store::{AnimSetting, Animations};

use crate::display::Display;

/// Each further card of a highlighted autoplay chain plays this much faster than the one
/// before, for the first [`CHAIN_RAMP_STEPS`] cards; the rest keep the last speed.
pub const CHAIN_RAMP: f32 = 1.5;
pub const CHAIN_RAMP_STEPS: i32 = 3;

/// Speed factor of card `k` (from 0) of a highlighted autoplay chain.
pub fn chain_speed(k: usize) -> f32 {
    CHAIN_RAMP.powi((k as i32).min(CHAIN_RAMP_STEPS))
}

#[derive(Clone, Copy, Debug)]
pub struct AnimConfig {
    pub right_click: AnimSetting,
    pub autoplay: AnimSetting,
    pub undo: AnimSetting,
    pub stock: AnimSetting,
    /// Flip cards when they are turned up.
    pub flips: bool,
    /// Pulse and move seconds for auto-played cards; `None` = the plain autoplay animation.
    pub highlight: Option<(f32, f32)>,
}

impl AnimConfig {
    pub fn from_settings(a: &Animations, flips: bool) -> AnimConfig {
        AnimConfig {
            right_click: a.right_click,
            autoplay: a.autoplay,
            undo: a.undo,
            stock: a.stock,
            flips,
            highlight: a.autoplay_highlight.enabled.then(|| {
                let h = &a.autoplay_highlight;
                (
                    h.pulse_ms.clamp(0, 2000) as f32 / 1000.0,
                    h.move_ms.clamp(10, 3000) as f32 / 1000.0,
                )
            }),
        }
    }

    pub fn disabled() -> AnimConfig {
        let off = AnimSetting {
            enabled: false,
            speed: 100,
        };
        AnimConfig {
            right_click: off,
            autoplay: off,
            undo: off,
            stock: off,
            flips: false,
            highlight: None,
        }
    }

    /// Duration in seconds of a move of this kind, `None` if it is not animated. The original
    /// takes `speed` as milliseconds.
    fn duration(&self, kind: AnimKind) -> Option<f32> {
        let s = match kind {
            AnimKind::Drop => return None,
            AnimKind::RightClick => self.right_click,
            AnimKind::Autoplay => self.autoplay,
            AnimKind::Undo => self.undo,
            AnimKind::Stock => self.stock,
        };
        s.enabled.then(|| s.speed.clamp(10, 1000) as f32 / 1000.0)
    }
}

#[derive(Clone, Copy, Debug)]
enum Op {
    Move {
        src: usize,
        dest: usize,
        ind: usize,
        count: usize,
    },
    Reveal {
        cell: usize,
        ind: usize,
    },
    Hide {
        cell: usize,
        ind: usize,
    },
    /// Highlight cards where they lie (before autoplay moves them).
    Pulse {
        cell: usize,
        ind: usize,
        count: usize,
    },
}

#[derive(Clone, Copy, Debug)]
struct Step {
    op: Op,
    /// Seconds; 0 = apply at once.
    dur: f32,
    /// Keeps its length when a long chain is sped up (the user set it).
    fixed: bool,
}

enum Run {
    Move {
        cards: Vec<(Card, bool)>,
        src: usize,
        ind: usize,
        dest: usize,
    },
    Flip {
        cell: usize,
        ind: usize,
        to_face: bool,
    },
    Pulse {
        cell: usize,
        ind: usize,
        count: usize,
    },
}

struct Running {
    run: Run,
    start: f64,
    dur: f32,
    /// From a step with user-set timing (highlighted autoplay).
    fixed: bool,
}

/// Cards in flight, for painting.
pub struct Flight<'a> {
    pub cards: &'a [(Card, bool)],
    pub src: usize,
    pub src_ind: usize,
    pub dest: usize,
    /// Eased progress 0..=1.
    pub t: f32,
}

/// Cards being highlighted before autoplay moves them, for painting.
#[derive(Clone, Copy, Debug)]
pub struct Pulse {
    pub cell: usize,
    pub ind: usize,
    pub count: usize,
    /// 0..=1 over the whole pulse.
    pub t: f32,
}

/// A card being turned over, for painting.
#[derive(Clone, Copy, Debug)]
pub struct Flip {
    pub cell: usize,
    pub ind: usize,
    /// 0..=1 over the whole turn.
    pub t: f32,
    pub to_face: bool,
}

#[derive(Default)]
pub struct Animator {
    display: Display,
    queue: VecDeque<Step>,
    running: Option<Running>,
    /// Per cell: whether it is a stock (cards moved there stay face down).
    stock: Vec<bool>,
    /// Seconds to turn over a card that lands face up; 0 = at once.
    flip_dur: f32,
}

fn ease(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

impl Animator {
    pub fn new() -> Animator {
        Animator::default()
    }

    pub fn display(&self) -> &Display {
        &self.display
    }

    pub fn busy(&self) -> bool {
        self.running.is_some() || !self.queue.is_empty()
    }

    /// A highlighted autoplay chain is playing (or still queued): clicks wait for it rather
    /// than cutting it short.
    pub fn holds_input(&self) -> bool {
        self.running.as_ref().is_some_and(|r| r.fixed) || self.queue.iter().any(|s| s.fixed)
    }

    /// Drop everything in flight and show the engine state.
    pub fn sync(&mut self, board: &xmsol_core::Board) {
        self.queue.clear();
        self.running = None;
        self.display = Display::from_board(board);
    }

    /// Jump to the end of the animation.
    pub fn finish(&mut self, board: &xmsol_core::Board) {
        if self.busy() {
            self.sync(board);
        }
    }

    /// Queue the steps for `events`; `pre` is the display before the action. Moves are applied
    /// to the display in event order, so it ends up equal to the engine state.
    pub fn start(
        &mut self,
        pre: Display,
        events: &[Event],
        cfg: &AnimConfig,
        board: &xmsol_core::Board,
        now: f64,
    ) {
        self.display = pre;
        self.queue.clear();
        self.running = None;
        self.stock = board
            .cells()
            .iter()
            .map(|c| c.kind() == xmsol_core::rules::legacy::c::CELL_STOCK)
            .collect();
        self.flip_dur = if cfg.flips { 0.1 } else { 0.0 };
        let mut steps = Vec::new();
        // cards of a highlighted autoplay chain so far
        let mut chain = 0;
        for e in events {
            match *e {
                Event::CardsMoved {
                    src,
                    dest,
                    ind,
                    count,
                    anim,
                    animate,
                    ..
                } => {
                    if src == dest || count == 0 {
                        continue;
                    }
                    let highlight = cfg
                        .highlight
                        .filter(|_| animate && anim == AnimKind::Autoplay)
                        .map(|(pulse, mv)| {
                            let k = chain_speed(chain);
                            chain += 1;
                            (pulse / k, mv / k)
                        });
                    if let Some((pulse, _)) = highlight
                        && pulse > 0.0
                    {
                        steps.push(Step {
                            op: Op::Pulse {
                                cell: src,
                                ind,
                                count,
                            },
                            dur: pulse,
                            fixed: true,
                        });
                    }
                    let dur = match highlight {
                        Some((_, mv)) => mv,
                        None if animate => cfg.duration(anim).unwrap_or(0.0),
                        None => 0.0,
                    };
                    steps.push(Step {
                        op: Op::Move {
                            src,
                            dest,
                            ind,
                            count,
                        },
                        dur,
                        fixed: highlight.is_some(),
                    });
                }
                Event::Revealed { cell, ind } => steps.push(Step {
                    op: Op::Reveal { cell, ind },
                    dur: if cfg.flips { 0.1 } else { 0.0 },
                    fixed: false,
                }),
                Event::Hidden { cell, ind } => steps.push(Step {
                    op: Op::Hide { cell, ind },
                    dur: 0.0,
                    fixed: false,
                }),
                _ => {}
            }
        }
        // Long chains (autoplay of a whole suit) are sped up, except timings the user set for
        // highlighted autoplay.
        let timed = steps.iter().filter(|s| s.dur > 0.0 && !s.fixed).count();
        if timed > 8 {
            let k = 8.0 / timed as f32;
            for s in &mut steps {
                if s.dur > 0.0 && !s.fixed {
                    s.dur = (s.dur * k).max(0.03);
                }
            }
        }
        if !steps.iter().any(|s| s.dur > 0.0) {
            self.sync(board);
            return;
        }
        self.queue = steps.into();
        self.tick(now, board);
    }

    /// Advance to `now`; returns whether an animation is still running.
    pub fn tick(&mut self, now: f64, board: &xmsol_core::Board) -> bool {
        loop {
            if let Some(r) = &self.running {
                if now - r.start < r.dur as f64 {
                    return true;
                }
                let r = self.running.take().unwrap();
                // the next step starts when this one ended, not when we noticed
                let end = r.start + r.dur as f64;
                self.land(r.run);
                if let Some(step) = self.queue.pop_front() {
                    self.begin(step, end.max(now - 0.05));
                    continue;
                }
            }
            match self.queue.pop_front() {
                Some(step) => self.begin(step, now),
                None => {
                    if self.running.is_none() {
                        self.sync(board);
                        return false;
                    }
                }
            }
        }
    }

    fn begin(&mut self, step: Step, now: f64) {
        match step.op {
            Op::Move {
                src,
                dest,
                ind,
                count,
            } => {
                let ncells = self.display.cells.len();
                let Some(d) = self.display.cells.get_mut(src) else {
                    return;
                };
                if ind + count > d.cards.len() || dest >= ncells {
                    return;
                }
                let cards: Vec<(Card, bool)> = d
                    .cards
                    .drain(ind..ind + count)
                    .zip(d.hidden.drain(ind..ind + count))
                    .collect();
                if step.dur <= 0.0 {
                    self.land(Run::Move {
                        cards,
                        src,
                        ind,
                        dest,
                    });
                } else {
                    self.running = Some(Running {
                        run: Run::Move {
                            cards,
                            src,
                            ind,
                            dest,
                        },
                        start: now,
                        dur: step.dur,
                        fixed: step.fixed,
                    });
                }
            }
            Op::Reveal { cell, ind } => {
                let valid = self
                    .display
                    .cells
                    .get(cell)
                    .is_some_and(|c| ind < c.cards.len());
                if !valid {
                    return;
                }
                if step.dur <= 0.0 {
                    self.display.cells[cell].hidden[ind] = false;
                } else {
                    self.running = Some(Running {
                        run: Run::Flip {
                            cell,
                            ind,
                            to_face: true,
                        },
                        start: now,
                        dur: step.dur,
                        fixed: step.fixed,
                    });
                }
            }
            Op::Hide { cell, ind } => {
                if let Some(h) = self
                    .display
                    .cells
                    .get_mut(cell)
                    .and_then(|c| c.hidden.get_mut(ind))
                {
                    *h = true;
                }
            }
            Op::Pulse { cell, ind, count } => {
                let valid = self
                    .display
                    .cells
                    .get(cell)
                    .is_some_and(|c| ind + count <= c.cards.len());
                if valid && step.dur > 0.0 {
                    self.running = Some(Running {
                        run: Run::Pulse { cell, ind, count },
                        start: now,
                        dur: step.dur,
                        fixed: step.fixed,
                    });
                }
            }
        }
    }

    fn land(&mut self, run: Run) {
        match run {
            Run::Move { cards, dest, .. } => {
                let d = &mut self.display.cells[dest];
                let first = d.cards.len();
                for (c, h) in cards {
                    d.cards.push(c);
                    d.hidden.push(h);
                }
                // The engine puts moved cards face up anywhere but a stock (a stock deal to the
                // waste sends no `Revealed`): turn them over now, before anything else (such as
                // the autoplay pulse) shows them.
                if !self.stock.get(dest).copied().unwrap_or(false) {
                    for ind in (first..d.cards.len()).rev() {
                        if !d.hidden[ind] {
                            continue;
                        }
                        if self.flip_dur > 0.0 {
                            self.queue.push_front(Step {
                                op: Op::Reveal { cell: dest, ind },
                                dur: self.flip_dur,
                                fixed: false,
                            });
                        } else {
                            d.hidden[ind] = false;
                        }
                    }
                }
            }
            Run::Pulse { .. } => {}
            Run::Flip { cell, ind, to_face } => {
                if let Some(h) = self
                    .display
                    .cells
                    .get_mut(cell)
                    .and_then(|c| c.hidden.get_mut(ind))
                {
                    *h = !to_face;
                }
            }
        }
    }

    pub fn flight(&self, now: f64) -> Option<Flight<'_>> {
        let r = self.running.as_ref()?;
        match &r.run {
            Run::Move {
                cards,
                src,
                ind,
                dest,
            } => Some(Flight {
                cards,
                src: *src,
                src_ind: *ind,
                dest: *dest,
                t: ease(((now - r.start) / r.dur as f64) as f32),
            }),
            _ => None,
        }
    }

    pub fn flip(&self, now: f64) -> Option<Flip> {
        let r = self.running.as_ref()?;
        match r.run {
            Run::Flip { cell, ind, to_face } => Some(Flip {
                cell,
                ind,
                to_face,
                t: (((now - r.start) / r.dur as f64) as f32).clamp(0.0, 1.0),
            }),
            _ => None,
        }
    }

    pub fn pulse(&self, now: f64) -> Option<Pulse> {
        let r = self.running.as_ref()?;
        match r.run {
            Run::Pulse { cell, ind, count } => Some(Pulse {
                cell,
                ind,
                count,
                t: (((now - r.start) / r.dur as f64) as f32).clamp(0.0, 1.0),
            }),
            _ => None,
        }
    }
}
