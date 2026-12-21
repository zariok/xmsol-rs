//! Win animations: what plays over the board when a game is won.
//!
//! An animation implements [`WinAnimation`]. It is simulated in fixed time steps
//! ([`FIXED_DT`]), independent of the frame rate, from a seeded random generator, so the same win
//! always plays the same way. It never touches the engine (the board is already final); it only
//! gets the cards that are on the table and where they are.
//!
//! To add an animation: write a file next to `cascade.rs`, add its [`WinAnimInfo`] to
//! [`WIN_ANIMATIONS`]. The `win_animation` setting is `random`, `none` or an animation id.

pub mod atlas;
pub mod burst;
pub mod butterfly;
pub mod canvas;
pub mod card_bitmap;
pub mod cascade;
pub mod cranes;
pub mod dominoes;
pub mod fireworks;
pub mod galaxy;
pub mod house;
pub mod leaves;
pub mod magician;
pub mod origami;
pub mod paper;
pub mod planes;
pub mod scene;
pub mod soft_shadow;

use std::sync::Arc;

use egui::{Context, Painter, Pos2, Vec2};
use xmsol_core::Board;
use xmsol_core::rules::legacy::c::CELL_FOUNDATION;
use xmsol_store::WinGrade;

use crate::board_view::Geometry;
use crate::display::Display;
use crate::theme::{CardFace, CardPainter};
use card_bitmap::{CardBitmap, CardBitmaps};

/// Length of one simulation step in seconds.
pub const FIXED_DT: f32 = 1.0 / 120.0;
/// Longest time one frame may advance the simulation (a stalled window does not skip ahead).
const MAX_FRAME_DT: f32 = 0.1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnimState {
    Running,
    Finished,
}

/// One card to launch.
pub struct LaunchCard {
    pub face: CardFace,
    /// Top-left on the board, in physical pixels from the board's top-left corner.
    pub pos_px: [f32; 2],
    pub bitmap: Arc<CardBitmap>,
    /// Where it lay (pile and index), so the board can stop drawing it once launched.
    pub cell: usize,
    pub ind: usize,
}

/// Everything an animation needs, in physical pixels.
pub struct WinSetup {
    /// Size of the board area.
    pub canvas_px: [usize; 2],
    /// Size of a card.
    pub card_px: [u32; 2],
    pub ppp: f32,
    /// Seed of the random generator (the game number).
    pub seed: u32,
    /// The cards in launch order.
    pub cards: Vec<LaunchCard>,
    /// The card back at the card size (the other side of folded paper).
    pub back: Arc<CardBitmap>,
    pub options: WinOptions,
}

/// User choices that animations may use.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WinOptions {
    /// How long butterflies, cranes and planes fly around before leaving, in seconds.
    pub flight_seconds: f32,
    /// How long the show runs relative to its normal length (grand wins run longer).
    pub length: f32,
}

impl Default for WinOptions {
    fn default() -> Self {
        WinOptions {
            flight_seconds: xmsol_store::WIN_FLIGHT_SECONDS_DEFAULT as f32,
            length: 1.0,
        }
    }
}

impl WinOptions {
    /// Adjust the length of the show to the win: ordinary wins get a short one, grand wins a
    /// long one. The chosen flight time is never cut.
    pub fn graded(mut self, grade: WinGrade) -> WinOptions {
        self.length = match grade {
            WinGrade::Ordinary => 0.8,
            WinGrade::Good => 1.0,
            WinGrade::Grand => 1.4,
        };
        self.flight_seconds *= self.length.max(1.0);
        self
    }

    pub fn from_settings(s: &xmsol_store::Settings) -> WinOptions {
        let r = xmsol_store::WIN_FLIGHT_SECONDS_RANGE;
        WinOptions {
            flight_seconds: s.win_flight_seconds.clamp(*r.start(), *r.end()) as f32,
            length: 1.0,
        }
    }
}

/// What `paint` draws with.
pub struct PaintEnv<'a> {
    pub ctx: &'a Context,
    pub cp: &'a CardPainter,
    /// Top-left of the board area in points, aligned to a physical pixel.
    pub origin: Pos2,
    pub ppp: f32,
}

pub trait WinAnimation {
    fn id(&self) -> &'static str;
    fn start(&mut self, setup: WinSetup);
    /// Advance by one fixed time step.
    fn step(&mut self, dt: f32) -> AnimState;
    /// How many cards of the setup have left their pile so far (the board hides them).
    fn launched(&self) -> usize;
    /// Draw the animation over the (already painted) board. May upload textures.
    fn paint(&mut self, painter: &Painter, env: &PaintEnv<'_>);
}

pub struct WinAnimInfo {
    pub id: &'static str,
    pub name_key: &'static str,
    pub name: &'static str,
    pub description_key: &'static str,
    pub description: &'static str,
    /// Wins (of any game) after which it is offered; 0 is from the start.
    pub wins: usize,
    pub make: fn() -> Box<dyn WinAnimation>,
}

/// Which animations are open to a player.
#[derive(Clone, Copy, Debug)]
pub struct Unlocks {
    pub wins: usize,
    /// Everything is open, whatever the number of wins.
    pub all: bool,
}

impl Unlocks {
    pub const ALL: Unlocks = Unlocks { wins: 0, all: true };

    pub fn open(&self, a: &WinAnimInfo) -> bool {
        self.all || self.wins >= a.wins
    }

    /// The animation opened by exactly this win.
    pub fn just_opened(&self) -> Option<&'static WinAnimInfo> {
        WIN_ANIMATIONS
            .iter()
            .find(|a| !self.all && a.wins > 0 && a.wins == self.wins)
    }

    /// The next animation to open.
    pub fn next(&self) -> Option<&'static WinAnimInfo> {
        WIN_ANIMATIONS
            .iter()
            .filter(|a| !self.open(a))
            .min_by_key(|a| a.wins)
    }
}

pub static WIN_ANIMATIONS: &[WinAnimInfo] = &[
    cascade::INFO,
    butterfly::INFO,
    fireworks::INFO,
    leaves::INFO,
    dominoes::INFO,
    house::INFO,
    magician::INFO,
    galaxy::INFO,
    cranes::INFO,
    planes::INFO,
];

pub fn find(id: &str) -> Option<&'static WinAnimInfo> {
    WIN_ANIMATIONS.iter().find(|a| a.id == id)
}

/// The animation for the `win_animation` setting. `none` gives `None`; `random` (and an unknown
/// or locked id) picks an open one with the seeded generator, or the one this win has opened.
pub fn choose(setting: &str, seed: u32, unlocks: Unlocks) -> Option<&'static WinAnimInfo> {
    match setting {
        "none" => None,
        s => find(s).filter(|a| unlocks.open(a)).or_else(|| {
            unlocks.just_opened().or_else(|| {
                let open: Vec<_> = WIN_ANIMATIONS.iter().filter(|a| unlocks.open(a)).collect();
                let mut rng = Rng::new(u64::from(seed) ^ 0x57_494e);
                open.get(rng.below(open.len())).copied()
            })
        }),
    }
}

/// Small seeded generator (splitmix64) so a win replays identically.
#[derive(Clone, Debug)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Rng {
        Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0xD1B5_4A32_D192_ED03)
    }

    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// `0.0..1.0`
    pub fn unit(&mut self) -> f32 {
        (self.next_u64() >> 40) as f32 / (1u64 << 24) as f32
    }

    pub fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.unit()
    }

    pub fn below(&mut self, n: usize) -> usize {
        if n == 0 {
            0
        } else {
            (self.next_u64() % n as u64) as usize
        }
    }
}

/// The order cards leave the table: the top card of each foundation in turn, then the next
/// layer, and so on; whatever is left on other piles follows the same way. When there is no
/// foundation with cards, all non-empty piles are cycled. `piles` is `(is_foundation, count)`;
/// the result is `(pile, index)`.
pub fn launch_order(piles: &[(bool, usize)]) -> Vec<(usize, usize)> {
    let cycle = |which: Vec<usize>, out: &mut Vec<(usize, usize)>| {
        let depth = which.iter().map(|&i| piles[i].1).max().unwrap_or(0);
        for layer in 0..depth {
            for &i in &which {
                let n = piles[i].1;
                if n > layer {
                    out.push((i, n - 1 - layer));
                }
            }
        }
    };
    let mut out = Vec::new();
    let found: Vec<usize> = (0..piles.len())
        .filter(|&i| piles[i].0 && piles[i].1 > 0)
        .collect();
    let rest: Vec<usize> = (0..piles.len())
        .filter(|&i| !piles[i].0 && piles[i].1 > 0)
        .collect();
    cycle(found, &mut out);
    cycle(rest, &mut out);
    out
}

/// A won-looking position for screenshots and tests: every card of the board on the foundations
/// (grouped by suit and deck, ascending), whether or not the engine could reach it.
pub fn demo_display(board: &Board) -> Display {
    let n = board.cells().len();
    let mut d = Display {
        cells: vec![Default::default(); n],
    };
    let foundations: Vec<usize> = (0..n)
        .filter(|&i| board.cell(i).kind() == CELL_FOUNDATION)
        .collect();
    let mut counts = [[0usize; 14]; 4];
    for c in board.cells() {
        for card in &c.cards {
            if let Some(f) = CardFace::from_byte(card.0) {
                counts[f.suit as usize][f.rank as usize] += 1;
            }
        }
    }
    let mut group = 0;
    for (suit, ranks) in counts.iter().enumerate() {
        let decks = ranks.iter().copied().max().unwrap_or(0);
        for copy in 0..decks {
            let target = if foundations.is_empty() {
                0
            } else {
                foundations[group % foundations.len()]
            };
            group += 1;
            for (rank, &c) in ranks.iter().enumerate() {
                if c > copy && n > 0 {
                    d.cells[target]
                        .cards
                        .push(xmsol_core::Card((rank | (suit << 4)) as u8));
                    d.cells[target].hidden.push(false);
                }
            }
        }
    }
    d
}

/// A running animation together with the board picture it plays over.
pub struct WinRunner {
    anim: Box<dyn WinAnimation>,
    order: Vec<(usize, usize)>,
    base: Display,
    acc: f32,
    state: AnimState,
    steps: u64,
    /// Top-left of the board area, points, aligned to a physical pixel.
    pub origin: Pos2,
    /// Size of the board area the animation was set up for, points.
    pub board_size: Vec2,
    pub ppp: f32,
}

impl WinRunner {
    /// Prepare `info` for the cards of `display` laid out by `geo`. `None` if there is nothing
    /// to launch or the board is too large for a texture.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        info: &WinAnimInfo,
        display: &Display,
        board: &Board,
        geo: &Geometry,
        ctx: &Context,
        cp: &CardPainter,
        bitmaps: &mut CardBitmaps,
        seed: u32,
        options: WinOptions,
    ) -> Option<WinRunner> {
        // The whole board: `fit_layout` may pack the piles into the top (`params.height`) and
        // leave the rest as `fan_room`, but the cards must bounce off the board's real bottom.
        let canvas = [
            geo.params.width.max(1) as usize,
            (geo.params.height + geo.params.fan_room).max(1) as usize,
        ];
        let max_side = ctx.input(|i| i.max_texture_side).max(2048);
        if canvas[0] > max_side || canvas[1] > max_side {
            return None;
        }
        let card_px = [
            geo.params.card_w.max(1) as u32,
            geo.params.card_h.max(1) as u32,
        ];
        let piles: Vec<(bool, usize)> = display
            .cells
            .iter()
            .enumerate()
            .map(|(i, c)| (board.cell(i).kind() == CELL_FOUNDATION, c.cards.len()))
            .collect();
        let order = launch_order(&piles);
        let mut cards = Vec::new();
        let mut kept = Vec::new();
        for &(cell, ind) in &order {
            let Some(face) = CardFace::from_byte(display.cells[cell].cards[ind].0) else {
                continue;
            };
            let (x, y) = display.column_coord(&geo.params, board, cell, ind);
            cards.push(LaunchCard {
                face,
                pos_px: [x as f32, y as f32],
                bitmap: bitmaps.face(ctx, cp, face, card_px, geo.ppp),
                cell,
                ind,
            });
            kept.push((cell, ind));
        }
        if cards.is_empty() {
            return None;
        }
        let back = bitmaps.back(ctx, cp, card_px, geo.ppp);
        let mut anim = (info.make)();
        anim.start(WinSetup {
            canvas_px: canvas,
            card_px,
            ppp: geo.ppp,
            seed,
            cards,
            back,
            options,
        });
        Some(WinRunner {
            anim,
            order: kept,
            base: display.clone(),
            acc: 0.0,
            state: AnimState::Running,
            steps: 0,
            origin: aligned(geo.rect.min, geo.ppp),
            board_size: geo.rect.size(),
            ppp: geo.ppp,
        })
    }

    pub fn id(&self) -> &'static str {
        self.anim.id()
    }

    pub fn finished(&self) -> bool {
        self.state == AnimState::Finished
    }

    /// Simulated seconds so far.
    pub fn time(&self) -> f32 {
        self.steps as f32 * FIXED_DT
    }

    /// Advance by real elapsed time (whole fixed steps).
    pub fn advance(&mut self, real_dt: f32) {
        self.acc += real_dt.clamp(0.0, MAX_FRAME_DT);
        while self.acc >= FIXED_DT && !self.finished() {
            self.acc -= FIXED_DT;
            self.step_once();
        }
    }

    /// Simulate up to `t` seconds from the start (screenshots, tests).
    pub fn advance_to(&mut self, t: f32) {
        while self.time() < t && !self.finished() {
            self.step_once();
        }
    }

    fn step_once(&mut self) {
        self.steps += 1;
        self.state = self.anim.step(FIXED_DT);
    }

    /// The table without the cards that have left it.
    pub fn visible_display(&self) -> Display {
        let mut d = self.base.clone();
        for &(cell, ind) in &self.order[..self.anim.launched().min(self.order.len())] {
            let c = &mut d.cells[cell];
            c.cards.truncate(ind);
            c.hidden.truncate(ind);
        }
        d
    }

    pub fn paint(&mut self, painter: &Painter, ctx: &Context, cp: &CardPainter) {
        let env = PaintEnv {
            ctx,
            cp,
            origin: self.origin,
            ppp: self.ppp,
        };
        self.anim.paint(painter, &env);
    }
}

/// Round a point position to the physical pixel grid.
pub fn aligned(p: Pos2, ppp: f32) -> Pos2 {
    Pos2::new((p.x * ppp).round() / ppp, (p.y * ppp).round() / ppp)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn foundations_are_cycled_top_cards_first() {
        // pile 0 is a tableau; piles 1..=3 are foundations with 3, 2, 3 cards
        let order = launch_order(&[(false, 0), (true, 3), (true, 2), (true, 3)]);
        assert_eq!(
            order,
            vec![
                (1, 2),
                (2, 1),
                (3, 2),
                (1, 1),
                (2, 0),
                (3, 1),
                (1, 0),
                (3, 0)
            ]
        );
    }

    #[test]
    fn without_foundation_cards_all_piles_are_cycled() {
        let order = launch_order(&[(true, 0), (false, 2), (false, 1)]);
        assert_eq!(order, vec![(1, 1), (2, 0), (1, 0)]);
    }

    #[test]
    fn leftovers_follow_the_foundations() {
        let order = launch_order(&[(false, 1), (true, 1)]);
        assert_eq!(order, vec![(1, 0), (0, 0)]);
    }

    #[test]
    fn choosing() {
        assert!(choose("none", 1, Unlocks::ALL).is_none());
        assert_eq!(choose("cascade", 1, Unlocks::ALL).unwrap().id, "cascade");
        assert_eq!(
            choose("random", 7, Unlocks::ALL).unwrap().id,
            choose("random", 7, Unlocks::ALL).unwrap().id
        );
        assert!(choose("no-such-animation", 3, Unlocks::ALL).is_some());
        for a in WIN_ANIMATIONS {
            assert!(!a.name.is_empty() && !a.description.is_empty());
            assert_eq!((a.make)().id(), a.id);
        }
    }

    #[test]
    fn animations_open_with_the_number_of_wins() {
        let at = |wins| Unlocks { wins, all: false };
        // the original four are always there
        assert_eq!(WIN_ANIMATIONS.iter().filter(|a| at(0).open(a)).count(), 4);
        assert!(WIN_ANIMATIONS.iter().all(|a| at(50).open(a)));
        assert!(WIN_ANIMATIONS.iter().all(|a| Unlocks::ALL.open(a)));
        assert_eq!(at(0).next().unwrap().id, "dominoes");
        assert!(at(50).next().is_none() && Unlocks::ALL.next().is_none());
        for seed in 0..200 {
            let a = choose("random", seed, at(12)).unwrap();
            assert!(a.wins <= 12, "{} is still locked", a.id);
            // a locked choice falls back to an open one
            assert!(choose("galaxy", seed, at(12)).unwrap().wins <= 12);
        }
        assert_eq!(choose("galaxy", 1, at(50)).unwrap().id, "galaxy");
    }

    #[test]
    fn the_win_that_opens_an_animation_plays_it() {
        for a in WIN_ANIMATIONS.iter().filter(|a| a.wins > 0) {
            let u = Unlocks {
                wins: a.wins,
                all: false,
            };
            assert_eq!(u.just_opened().unwrap().id, a.id);
            assert_eq!(choose("random", 3, u).unwrap().id, a.id);
            // but not over an animation the player has chosen
            assert_eq!(choose("cascade", 3, u).unwrap().id, "cascade");
        }
    }

    #[test]
    fn grand_wins_run_longer_and_never_cut_the_flight_time() {
        let o = WinOptions::default();
        let g = |g| o.graded(g);
        assert!(g(WinGrade::Ordinary).length < g(WinGrade::Good).length);
        assert!(g(WinGrade::Good).length < g(WinGrade::Grand).length);
        assert_eq!(g(WinGrade::Ordinary).flight_seconds, o.flight_seconds);
        assert!(g(WinGrade::Grand).flight_seconds > o.flight_seconds);
    }

    #[test]
    fn rng_is_deterministic_and_spread() {
        let mut a = Rng::new(5);
        let mut b = Rng::new(5);
        for _ in 0..100 {
            assert_eq!(a.next_u64(), b.next_u64());
        }
        let mut c = Rng::new(6);
        assert_ne!(Rng::new(5).next_u64(), c.next_u64());
        let mut r = Rng::new(1);
        let v: Vec<f32> = (0..1000).map(|_| r.unit()).collect();
        assert!(v.iter().all(|x| (0.0..1.0).contains(x)));
        let mean = v.iter().sum::<f32>() / 1000.0;
        assert!((0.45..0.55).contains(&mean));
    }
}
