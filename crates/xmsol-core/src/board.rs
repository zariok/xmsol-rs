//! Board state: the piles, the counters and the deal (`Tboard` of game.cpp).
//!
//! Everything here is a line-by-line port of the original engine; where the
//! original has quirks that influence results they are preserved and marked
//! with `C++ quirk`.

use crate::card::Card;
use crate::events::Event;
use crate::rng::{Rng, next_game_seed};
use crate::rules::GameDef;
use crate::rules::legacy::c::*;
use crate::rules::legacy::{LegacyCell, LegacyGame};
use crate::rules::previous_cell_indices;
use crate::score::ScoreParams;

/// `MOVE_FIRST`: indices above this are pseudo indices of special moves.
pub const MOVE_FIRST: i32 = 252;
/// `MOVE_UNHIDE`: turn the top card face up (`move(c, c, MOVE_UNHIDE)`).
pub const MOVE_UNHIDE: i32 = 253;
/// `MOVE_HIDE`: turn the top card face down.
pub const MOVE_HIDE: i32 = 254;
/// `MOVE_SHUFFLE`: shuffle a pile.
pub const MOVE_SHUFFLE: i32 = 255;

/// One pile (`Tcell`): its rules plus the cards currently in it.
#[derive(Clone, Debug)]
pub struct Cell {
    /// The rule fields (`Tcell0`) of the expanded cell. `redeal_count` is a
    /// runtime counter, `start_count` the number of cards dealt initially.
    pub def: LegacyCell,
    /// Cards bottom to top.
    pub cards: Vec<Card>,
    /// Face-down flag per card, parallel to `cards`.
    pub hidden: Vec<bool>,
    /// Index of the "previous" cell, `-1` if none (`prevInd`).
    pub prev_ind: i32,
    /// Scratch field of the original (`tmp`).
    pub(crate) tmp: i32,
}

impl Cell {
    pub(crate) fn new(def: LegacyCell) -> Cell {
        Cell {
            def,
            cards: Vec::new(),
            hidden: Vec::new(),
            prev_ind: -1,
            tmp: 0,
        }
    }

    /// `Ncards`.
    pub fn len(&self) -> i32 {
        self.cards.len() as i32
    }

    /// True if the pile has no cards.
    pub fn is_empty(&self) -> bool {
        self.cards.is_empty()
    }

    /// Cell type (`CELL_*`).
    pub fn kind(&self) -> i32 {
        self.def.kind
    }

    /// Hidden flag of card `i` (`false` outside the pile).
    pub fn is_hidden(&self, i: i32) -> bool {
        i >= 0 && self.hidden.get(i as usize).copied().unwrap_or(false)
    }

    /// Card `i` (a blank card outside the pile).
    pub fn card(&self, i: i32) -> Card {
        if i >= 0 {
            self.cards.get(i as usize).copied().unwrap_or_default()
        } else {
            Card(0)
        }
    }

    pub(crate) fn push(&mut self, card: Card, hidden: bool) {
        self.cards.push(card);
        self.hidden.push(hidden);
    }
}

/// An undo record (`TundoRec`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct UndoRec {
    /// Source cell of the move.
    pub src: i32,
    /// Destination cell of the move.
    pub dest: i32,
    /// Index of the first moved card in the source (or a `MOVE_*` code).
    pub ind: i32,
    /// Index in the destination where the cards landed (or the inverse
    /// `MOVE_*` code).
    pub dest_ind: i32,
    /// Group number: records with the same group are undone together.
    pub group: i32,
    /// True if a card of the source was turned up automatically.
    pub unhide: bool,
}

/// Which "game finished" test `newGame` selected.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FinishKind {
    /// `finishFoundation`: only foundations hold cards.
    Foundation,
    /// `finishFullFoundation`: all foundations are full.
    FullFoundation,
    /// `finishFan`: every non-empty pile is a finished sequence.
    Fan,
}

/// The game being played: the rules plus what `newGame` derived from them.
#[derive(Clone, Debug)]
pub struct GameInfo {
    /// The raw rules (after `Tgame::check`).
    pub rules: LegacyGame,
    /// The finish test (`Tgame::checkFinish`).
    pub finish: FinishKind,
}

/// User options that influence the engine.
#[derive(Clone, Copy, Debug)]
pub struct Options {
    /// Automatic play to the foundations (`globalAutoplay`).
    pub global_autoplay: bool,
    /// Score constants.
    pub score: ScoreParams,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            global_autoplay: true,
            score: ScoreParams::default(),
        }
    }
}

/// The 12-integer state vector used by the golden dumps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StateVector {
    /// `score`
    pub score: i32,
    /// `scoreWrongMove`
    pub score_wrong_move: i32,
    /// `scoreUndo`
    pub score_undo: i32,
    /// `scoreUnhide`
    pub score_unhide: i32,
    /// `scoreRedeal`
    pub score_redeal: i32,
    /// `moves`
    pub moves: i32,
    /// `doneCards`
    pub done_cards: i32,
    /// `donePercent` (-1 for an empty board)
    pub done_percent: i32,
    /// `finished`
    pub finished: bool,
    /// `undoPos`
    pub undo_pos: i32,
    /// `redoPos`
    pub redo_pos: i32,
    /// `seed`
    pub seed: u32,
}

impl StateVector {
    /// As the 12 integers of the dump format.
    pub fn to_array(&self) -> [i64; 12] {
        [
            self.score as i64,
            self.score_wrong_move as i64,
            self.score_undo as i64,
            self.score_unhide as i64,
            self.score_redeal as i64,
            self.moves as i64,
            self.done_cards as i64,
            self.done_percent as i64,
            self.finished as i64,
            self.undo_pos as i64,
            self.redo_pos as i64,
            self.seed as i64,
        ]
    }
}

/// A legal move as listed by [`Board::legal_moves`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LegalMove {
    /// Source cell.
    pub src: i32,
    /// Index of the first moved card.
    pub ind: i32,
    /// Destination cell.
    pub dest: i32,
    /// Number of cards that would move.
    pub count: i32,
}

/// The whole game state (`Tboard`).
#[derive(Clone, Debug)]
pub struct Board {
    pub(crate) game: Option<GameInfo>,
    pub(crate) cells: Vec<Cell>,
    pub(crate) number: u32,
    pub(crate) random_rank: i32,
    pub(crate) waste: i32,
    pub(crate) score: i32,
    pub(crate) score_wrong_move: i32,
    pub(crate) score_undo: i32,
    pub(crate) score_unhide: i32,
    pub(crate) score_redeal: i32,
    pub(crate) moves: i32,
    pub(crate) done_cards: i32,
    pub(crate) done_percent: i32,
    pub(crate) playtime: i32,
    pub(crate) finished: bool,
    pub(crate) undo_pos: usize,
    pub(crate) redo_pos: usize,
    /// Never truncated by moves (only by `new_game`): see `move2`.
    pub(crate) undo_rec: Vec<UndoRec>,
    pub(crate) rng: Rng,
    pub(crate) seed_global: u32,
    /// `undoing` counter of game.cpp.
    pub(crate) undoing: i32,
    /// `notdraw` counter of xmsol.cpp.
    pub(crate) notdraw: i32,
    pub(crate) events: Vec<Event>,
    /// Options (autoplay switch, score constants).
    pub options: Options,
}

impl Default for Board {
    fn default() -> Self {
        Board::new()
    }
}

impl Board {
    /// An empty board without a game (`finished` is true, as in the original).
    pub fn new() -> Board {
        Board {
            game: None,
            cells: Vec::new(),
            number: 0,
            random_rank: 0,
            waste: -1,
            score: 0,
            score_wrong_move: 0,
            score_undo: 0,
            score_unhide: 0,
            score_redeal: 0,
            moves: 0,
            done_cards: 0,
            done_percent: 0,
            playtime: 0,
            finished: true,
            undo_pos: 0,
            redo_pos: 0,
            undo_rec: Vec::new(),
            rng: Rng::new(0),
            seed_global: 0,
            undoing: 0,
            notdraw: 0,
            events: Vec::new(),
            options: Options::default(),
        }
    }

    // ------------------------------------------------------------ accessors

    /// All piles.
    pub fn cells(&self) -> &[Cell] {
        &self.cells
    }

    /// One pile.
    pub fn cell(&self, i: usize) -> &Cell {
        &self.cells[i]
    }

    /// The current game's rules.
    pub fn game(&self) -> Option<&GameInfo> {
        self.game.as_ref()
    }

    /// Current RNG seed (`seed`): changes when random numbers are used.
    pub fn seed(&self) -> u32 {
        self.rng.seed
    }

    /// Set the RNG seed before [`Board::new_game`] (the "game number" dialog).
    pub fn set_seed(&mut self, seed: u32) {
        self.rng.seed = seed;
    }

    /// The global seed generator state (`seedGlobal`).
    pub fn seed_global(&self) -> u32 {
        self.seed_global
    }

    /// Set the global seed generator (the original seeds it from the clock).
    pub fn set_seed_global(&mut self, v: u32) {
        self.seed_global = v;
    }

    /// `Tboard::newSeed()`: draw a new game number from the global generator.
    pub fn new_seed(&mut self) {
        self.rng.seed = next_game_seed(&mut self.seed_global);
    }

    /// The game number (`number`: the seed the current deal started from).
    pub fn number(&self) -> u32 {
        self.number
    }

    /// `randomRank` of this deal.
    pub fn random_rank(&self) -> i32 {
        self.random_rank
    }

    /// Index of the unique waste cell, `-1` if none, `-2` if several.
    pub fn waste(&self) -> i32 {
        self.waste
    }

    /// Current score.
    pub fn score(&self) -> i32 {
        self.score
    }

    /// Number of wrong right-clicks (`scoreWrongMove`).
    pub fn score_wrong_move(&self) -> i32 {
        self.score_wrong_move
    }

    /// Number of undos that discarded a redo history (`scoreUndo`).
    pub fn score_undo(&self) -> i32 {
        self.score_undo
    }

    /// Number of cards turned up (`scoreUnhide`).
    pub fn score_unhide(&self) -> i32 {
        self.score_unhide
    }

    /// Number of redeals (`scoreRedeal`).
    pub fn score_redeal(&self) -> i32 {
        self.score_redeal
    }

    /// Move counter.
    pub fn moves(&self) -> i32 {
        self.moves
    }

    /// Cards on foundations / in finished piles (`doneCards`).
    pub fn done_cards(&self) -> i32 {
        self.done_cards
    }

    /// Percent of cards done, `-1` for an empty board.
    pub fn done_percent(&self) -> i32 {
        self.done_percent
    }

    /// Play time in seconds (the UI owns the timer and sets this).
    pub fn playtime(&self) -> i32 {
        self.playtime
    }

    /// Set the play time (seconds), used by the win bonus.
    pub fn set_playtime(&mut self, seconds: i32) {
        self.playtime = seconds;
    }

    /// True if the game is won (or no game is running).
    pub fn is_finished(&self) -> bool {
        self.finished
    }

    /// Number of moves that can be undone (`undoPos`).
    pub fn undo_pos(&self) -> usize {
        self.undo_pos
    }

    /// End of the redo range (`redoPos`), 0 if nothing can be redone.
    pub fn redo_pos(&self) -> usize {
        self.redo_pos
    }

    /// The undo records (including ones beyond `undo_pos` that redo uses).
    pub fn undo_records(&self) -> &[UndoRec] {
        &self.undo_rec
    }

    /// True if [`Board::undo`] would do something.
    pub fn can_undo(&self) -> bool {
        self.undo_pos > 0
    }

    /// True if [`Board::redo`] would do something.
    pub fn can_redo(&self) -> bool {
        self.redo_pos != 0 && self.redo_pos != self.undo_pos
    }

    /// The 12-integer state vector.
    pub fn state_vector(&self) -> StateVector {
        StateVector {
            score: self.score,
            score_wrong_move: self.score_wrong_move,
            score_undo: self.score_undo,
            score_unhide: self.score_unhide,
            score_redeal: self.score_redeal,
            moves: self.moves,
            done_cards: self.done_cards,
            done_percent: self.done_percent,
            finished: self.finished,
            undo_pos: self.undo_pos as i32,
            redo_pos: self.redo_pos as i32,
            seed: self.rng.seed,
        }
    }

    /// Drain the queued UI events.
    pub fn take_events(&mut self) -> Vec<Event> {
        std::mem::take(&mut self.events)
    }

    /// Total number of cards on the board (`totalCards`).
    pub fn total_cards(&self) -> i32 {
        self.cells.iter().map(|c| c.len()).sum()
    }

    /// The dump-format string of a cell: hex of the cards bottom to top,
    /// then `/` and the hidden bit mask if any card is face down.
    pub fn cell_string(&self, i: usize) -> String {
        cell_string(&self.cells[i])
    }

    /// [`Board::cell_string`] of every cell.
    pub fn cell_strings(&self) -> Vec<String> {
        self.cells.iter().map(cell_string).collect()
    }

    // ------------------------------------------------------------ RNG

    pub fn rand(&mut self, n: u32) -> u32 {
        self.rng.rand(n)
    }

    pub(crate) fn rand_undo(&mut self, n: u32) -> u32 {
        self.rng.rand_undo(n)
    }

    pub(crate) fn emit(&mut self, e: Event) {
        self.events.push(e);
    }

    // ------------------------------------------------------------ game info

    pub(crate) fn rules(&self) -> &LegacyGame {
        &self.game.as_ref().expect("no game").rules
    }

    // ------------------------------------------------------------ new game

    /// Start a new game with the current seed (`board.seed = S;
    /// board.newGame(game)`). No autoplay runs.
    pub fn new_game(&mut self, def: &GameDef) {
        let rules = def.to_legacy();
        self.new_game_legacy(&rules);
    }

    /// Start a game (with `seed`) as the "game number" dialog does.
    pub fn new_game_with_seed(&mut self, def: &GameDef, seed: u32) {
        self.rng.seed = seed;
        self.new_game(def);
    }

    /// [`Board::new_game`] for the raw rules (which must be post-`check`).
    pub fn new_game_legacy(&mut self, g: &LegacyGame) {
        self.cells.clear();
        self.number = self.rng.seed;
        for _ in 0..100 {
            self.rand(0);
        }
        self.random_rank = self.rand(13) as i32 + 1;
        self.waste = -1;
        self.game = Some(GameInfo {
            rules: g.clone(),
            finish: FinishKind::Foundation,
        });

        // Which cards exist: index = (deck * 4 + suit) * 13 + rank - 1.
        let total = (g.decks * 13 * 4).max(0) as usize;
        let mut bitmask = vec![false; total];
        for i in 0..4 {
            if g.suit & (1 << i) == 0 {
                for j in 0..g.decks {
                    for k in 0..13 {
                        bitmask[((j * 4 + i) * 13 + k) as usize] = true;
                    }
                }
            }
        }
        for k in 0..13 {
            if g.rank & (1 << k) == 0 {
                for j in 0..4 * g.decks {
                    bitmask[(j * 13 + k) as usize] = true;
                }
            }
        }

        // Expanded cell definitions (positions, counts, blockedBy...).
        let defs = g.expand();
        let prev = previous_cell_indices(&defs);

        // Pass 1 (the C++ creates a cell and deals its first card; cells that
        // do not exist yet are invisible to `king4()`/`baseRank()`).
        let mut idx = 0usize;
        for c1 in &g.cells {
            if c1.lines == 0 {
                continue;
            }
            for j in 0..c1.repeat {
                let def = defs[idx];
                self.cells.push(Cell::new(def));
                let ci = idx;
                idx += 1;
                if def.kind == CELL_WASTE {
                    self.waste = if self.waste == -1 { ci as i32 } else { -2 };
                }
                // Deal the first card of a foundation (the base card).
                if def.kind == CELL_FOUNDATION && def.start_count > 0 && c1.repeat % 4 == 0 {
                    let r = (def.in_rule & RANK_MASK) >> RANK_ROT;
                    if (1..=13).contains(&r) {
                        let mut d = (j % 4) * 13 + (r - 1);
                        if self.test_start(ci, d, 0) {
                            let mut placed = false;
                            for _ in 0..g.decks {
                                if !bitmask[d as usize] {
                                    bitmask[d as usize] = true;
                                    // C++ quirk: the suit is the repeat index
                                    // j (not j % 4), so for j >= 4 the byte
                                    // carries stray high bits.
                                    self.cells[ci].push(Card::new(r, j), false);
                                    placed = true;
                                    break;
                                }
                                d += 52;
                            }
                            if placed {
                                continue;
                            }
                        }
                    }
                }
                self.deal(ci, &mut bitmask, total as i32);
            }
        }

        // Pass 2: the remaining cards, previous cells, finish test.
        let mut n = 0i32;
        for i in 0..self.cells.len() {
            if self.cells[i].def.kind == CELL_FOUNDATION {
                n = n.wrapping_add(self.cells[i].def.max_count);
            }
            let sc = self.cells[i].def.start_count;
            for _ in 1..sc {
                if !self.deal(i, &mut bitmask, total as i32) {
                    break;
                }
            }
            self.cells[i].prev_ind = prev[i];
        }
        let finish = {
            let mut f = FinishKind::Foundation;
            let i = g.cards.wrapping_sub(n);
            if i > 0 {
                f = FinishKind::FullFoundation;
                if n == 0 || i > 8 {
                    f = FinishKind::Fan;
                }
            }
            f
        };
        if let Some(game) = &mut self.game {
            game.finish = finish;
        }

        // Move cards to foundations during the deal, if legal.
        for i in 0..self.cells.len() {
            let deal = self.cells[i].def.deal;
            if deal == DEAL_START || deal == DEAL_START_COL || deal == DEAL_START1 {
                for j in 0..self.cells.len() {
                    let (c0_deal, c0_shape, c0_x) = {
                        let c0 = &self.cells[j].def;
                        (c0.deal, c0.shape, c0.x)
                    };
                    if c0_deal == deal
                        || c0_shape == SHAPE_BRAID
                        || (deal == DEAL_START_COL && c0_x != self.cells[i].def.x)
                    {
                        continue;
                    }
                    // `k` may step back by one after a removal (k--).
                    let mut k: i32 = 0;
                    while k < self.cells[j].len() {
                        let card = self.cells[j].cards[k as usize];
                        let m = self.cells[i].len();
                        let in_rule = self.cells[i].def.in_rule;
                        if m != 0 {
                            if m >= self.cells[i].def.max_count || deal == DEAL_START1 {
                                break;
                            }
                            let card1 = self.cells[i].cards[(m - 1) as usize];
                            if !crate::rules_test::seq_test(in_rule, card1, card, None)
                                || !crate::rules_test::suit_test(in_rule, card1, card)
                            {
                                k += 1;
                                continue;
                            }
                        } else if !self.rank_test(in_rule, card)
                            || !crate::rules_test::color_test(in_rule, card)
                        {
                            k += 1;
                            continue;
                        }
                        // move card to the foundation
                        self.cells[i].push(card, false);
                        self.cells[j].cards.remove(k as usize);
                        self.cells[j].hidden.remove(k as usize);
                        // `k--` followed by the loop's `k++`.
                    }
                }
            }
        }

        self.undo_rec.clear();
        self.undo_pos = 0;
        self.redo_pos = 0;
        self.finished = false;
        self.playtime = 0;
        self.moves = 0;
        self.score_unhide = 0;
        self.score_undo = 0;
        self.score_wrong_move = 0;
        self.score_redeal = 0;
        self.undoing = 0;
        self.events.push(Event::NewGame);
        self.calc_done();
    }

    /// `Tboard::testStart`: may card number `d` start (index `ind` of) cell `ci`?
    fn test_start(&self, ci: usize, d: i32, ind: i32) -> bool {
        let c = &self.cells[ci];
        let card1 = Card::from_deal_index(d);
        if ind == 0 {
            let first = (c.def.kind != CELL_FOUNDATION || c.def.start_rule != 0) as i32;
            for k in first..2 {
                let rule = if k != 0 {
                    c.def.start_rule
                } else {
                    c.def.in_rule
                };
                if !self.rank_test(rule, card1) {
                    return false;
                }
                if !crate::rules_test::color_test(rule, card1) {
                    return false;
                }
            }
        } else {
            let card = c.cards[(ind - 1) as usize];
            if !crate::rules_test::suit_test(c.def.start_rule, card, card1) {
                return false;
            }
            if !crate::rules_test::seq_test(c.def.start_rule, card, card1, None) {
                return false;
            }
        }
        true
    }

    /// `Tboard::deal`: deal one random card that fits into cell `ci`.
    fn deal(&mut self, ci: usize, bitmask: &mut [bool], total: i32) -> bool {
        let k = self.cells[ci].len();
        if k == self.cells[ci].def.start_count {
            return false;
        }
        let mut ncnt = 0u32;
        let mut d0 = -1i32;
        for d in 0..total {
            if !bitmask[d as usize] && self.test_start(ci, d, k) {
                ncnt += 1;
                if self.rand(ncnt) == 0 {
                    d0 = d;
                }
            }
        }
        if d0 < 0 {
            return false;
        }
        bitmask[d0 as usize] = true;
        let hide = test_hide(&self.cells[ci].def, k, self.cells[ci].def.start_count);
        self.cells[ci].push(Card::from_deal_index(d0), hide);
        true
    }
}

/// `testHide(c, ind, N)`: should card `ind` of `N` be dealt face down?
pub(crate) fn test_hide(c: &LegacyCell, ind: i32, n: i32) -> bool {
    match c.hide_style {
        HIDE_ALL => true,
        HIDE_ODD => (ind & 1) == 0,
        HIDE_EVEN => (ind & 1) != 0,
        h => ind < if h < 0 { n + h } else { h },
    }
}

/// Dump string of a pile (see [`Board::cell_string`]).
pub fn cell_string(c: &Cell) -> String {
    use std::fmt::Write;
    let mut s = String::new();
    let mut any_hidden = false;
    for (i, card) in c.cards.iter().enumerate() {
        let _ = write!(s, "{:02x}", card.0);
        if c.hidden[i] {
            any_hidden = true;
        }
    }
    if any_hidden {
        s.push('/');
        let n = c.cards.len();
        for k in 0..n.div_ceil(8) {
            let mut v = 0u32;
            for j in 0..8 {
                if k * 8 + j < n && c.hidden[k * 8 + j] {
                    v |= 1 << j;
                }
            }
            let _ = write!(s, "{v:02x}");
        }
    }
    s
}
