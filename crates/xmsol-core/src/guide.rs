//! Readable rules of a game for new players.
//!
//! [`guide`] reads a game definition and returns its rules as plain sentences, grouped into
//! sections (the goal, then one section per kind of pile). Each sentence is a [`Phrase`]: a
//! message key and its arguments, so the UI can translate it (the English text lives in the
//! Fluent catalogue under the `guide-` keys). Every section lists the piles it talks about, so
//! the UI can point them out on the board.
//!
//! The terse spec sheet of the original program stays in [`crate::describe`].

use crate::board::{Board, Cell};
use crate::rules::GameDef;
use crate::rules::legacy::c::*;
use crate::rules::legacy::{LegacyCell, LegacyGame};

/// An argument of a [`Phrase`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Arg {
    /// A number (Fluent selects plural forms on it).
    Num(i32),
    /// A plain string, used as a Fluent selector (for example a pile kind).
    Word(&'static str),
    /// A nested phrase, translated first.
    Phrase(Box<Phrase>),
    /// Phrases joined into a list ("a, b or c").
    List(Vec<Phrase>),
    /// Phrases joined into a list ("a, b and c").
    AndList(Vec<Phrase>),
}

/// A translatable sentence or fragment: a message key and its arguments.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Phrase {
    /// Fluent message key.
    pub key: &'static str,
    /// Named arguments.
    pub args: Vec<(&'static str, Arg)>,
}

impl Phrase {
    /// A phrase without arguments.
    pub fn new(key: &'static str) -> Self {
        Self { key, args: vec![] }
    }

    /// Add a number argument.
    pub fn num(mut self, name: &'static str, v: i32) -> Self {
        self.args.push((name, Arg::Num(v)));
        self
    }

    /// Add a word argument.
    pub fn word(mut self, name: &'static str, v: &'static str) -> Self {
        self.args.push((name, Arg::Word(v)));
        self
    }

    /// Add a nested phrase.
    pub fn phrase(mut self, name: &'static str, v: Phrase) -> Self {
        self.args.push((name, Arg::Phrase(Box::new(v))));
        self
    }

    /// Add a list of phrases.
    pub fn list(mut self, name: &'static str, v: Vec<Phrase>) -> Self {
        self.args.push((name, Arg::List(v)));
        self
    }

    /// Add a list of phrases joined with "and".
    pub fn and_list(mut self, name: &'static str, v: Vec<Phrase>) -> Self {
        self.args.push((name, Arg::AndList(v)));
        self
    }

    /// Every message key this phrase uses (itself and nested ones).
    pub fn keys(&self) -> Vec<&'static str> {
        let mut out = vec![self.key];
        for (_, a) in &self.args {
            match a {
                Arg::Phrase(p) => out.extend(p.keys()),
                Arg::List(v) | Arg::AndList(v) => v.iter().for_each(|p| out.extend(p.keys())),
                _ => {}
            }
        }
        out
    }
}

/// One section of the guide.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Section {
    /// Heading.
    pub title: Phrase,
    /// Piles the section is about (indices into the board's cells).
    pub piles: Vec<usize>,
    /// The sentences, one per bullet.
    pub lines: Vec<Phrase>,
}

/// Fluent selector word of a `CELL_*` kind.
pub fn kind_word(kind: i32) -> &'static str {
    match kind {
        CELL_FOUNDATION => "foundation",
        CELL_TABLEAU => "tableau",
        CELL_RESERVE => "reserve",
        CELL_STOCK => "stock",
        CELL_WASTE => "waste",
        _ => "cell",
    }
}

fn rank_of(rule: i32) -> i32 {
    (rule & RANK_MASK) >> RANK_ROT
}
fn clr_of(rule: i32) -> i32 {
    (rule & CLR_MASK) >> CLR_ROT
}
fn suit_of(rule: i32) -> i32 {
    (rule & SUIT_MASK) >> SUIT_ROT
}
fn seq_of(rule: i32) -> i32 {
    (rule & SEQ_MASK) >> SEQ_ROT
}
fn group_of(rule: i32) -> i32 {
    (rule & GROUP_MASK) >> GROUP_ROT
}
fn dest_of(rule: i32) -> i32 {
    (rule & DEST_MASK) >> DEST_ROT
}
fn wraps(rule: i32) -> bool {
    rule & CONT_MASK != 0
}

/// The deal of a game, made once with a fixed number.
struct Dealt {
    game: LegacyGame,
    cells: Vec<Cell>,
}

impl Dealt {
    fn new(def: &GameDef) -> Self {
        let mut b = Board::new();
        b.new_game_with_seed(def, 1);
        let game = b
            .game()
            .map(|g| g.rules.clone())
            .unwrap_or_else(|| def.to_legacy());
        Self {
            game,
            cells: b.cells().to_vec(),
        }
    }

    fn has(&self, kind: i32) -> bool {
        self.cells.iter().any(|c| c.def.kind == kind)
    }

    fn count(&self, kind: i32) -> usize {
        self.cells.iter().filter(|c| c.def.kind == kind).count()
    }

    fn of_kind(&self, kind: i32) -> Vec<usize> {
        (0..self.cells.len())
            .filter(|&i| self.cells[i].def.kind == kind)
            .collect()
    }

    fn waste(&self) -> Option<usize> {
        let w = self.of_kind(CELL_WASTE);
        (w.len() == 1).then(|| w[0])
    }

    /// `choose_dest` of the engine, without a board: the kinds of pile cards from pile `i`
    /// are dealt or moved to by the stock and the `fill` attribute (a bit mask).
    fn dest_kinds(&self, i: usize) -> i32 {
        let c = &self.cells[i].def;
        let d = dest_of(c.out_rule);
        if d != 0 {
            return d;
        }
        if let Some(w) = self.waste()
            && w != i
        {
            return 1 << CELL_WASTE;
        }
        for k in [CELL_WASTE, CELL_TABLEAU, CELL_CELL, CELL_RESERVE] {
            if c.kind != k && self.has(k) {
                return 1 << k;
            }
        }
        0
    }

    /// Can several cards be moved together through empty piles (`freecell()` > 1)?
    fn has_spare_room(&self) -> bool {
        self.cells.iter().any(|c| {
            let d = &c.def;
            (d.kind == CELL_CELL || d.kind == CELL_TABLEAU)
                && d.prev_rule == 0
                && ((d.in_rule | d.out_rule | d.same_rule) & !(SEQ1_MASK | SUIT_MASK | GROUP_MASK))
                    == 0
        })
    }
}

/// Plural name of pile kinds, for lists ("the tableau piles or the waste").
fn kinds_phrases(mask: i32) -> Vec<Phrase> {
    [
        CELL_FOUNDATION,
        CELL_TABLEAU,
        CELL_RESERVE,
        CELL_CELL,
        CELL_STOCK,
        CELL_WASTE,
    ]
    .into_iter()
    .filter(|k| mask & (1 << k) != 0)
    .map(kind_pl)
    .collect()
}

fn kind_pl(kind: i32) -> Phrase {
    kind_n(kind, 2)
}

/// The name of `n` piles of `kind` ("tableau pile", "foundations").
fn kind_n(kind: i32, n: i32) -> Phrase {
    Phrase::new("guide-kind")
        .word("kind", kind_word(kind))
        .num("n", n)
}

/// "a King", "a red Ace", "an Ace of hearts".
fn card_phrase(rank: i32, clr: i32, plural: bool) -> Phrase {
    let key = if plural { "guide-cards" } else { "guide-card" };
    let mut p = Phrase::new(key).num("rank", if (1..=13).contains(&rank) { rank } else { 0 });
    p = p.word(
        "suit",
        match clr {
            CLR_HEART => "hearts",
            CLR_DIAMOND => "diamonds",
            CLR_CLUB => "clubs",
            CLR_SPADE => "spades",
            CLR_RED => "red",
            CLR_BLACK => "black",
            _ => "any",
        },
    );
    p
}

fn dir_word(seq: i32) -> &'static str {
    match seq {
        SEQ_DOWN => "down",
        SEQ_UP => "up",
        SEQ_UPDOWN => "updown",
        SEQ_DOWN2 => "down2",
        SEQ_UP2 => "up2",
        SEQ_UPDOWN2 => "updown2",
        SEQ_RANK => "same",
        SEQ_UPDOWNRANK => "updownsame",
        SEQ_UPRANK => "upsame",
        SEQ_DOWNRANK => "downsame",
        SEQ_HIGHER => "higher",
        SEQ_LOWER => "lower",
        _ => "any",
    }
}

fn suit_word(suit: i32) -> &'static str {
    match suit {
        SUIT_SAME => "same",
        SUIT_DIFF => "diff",
        SUIT_SAMECOLOR => "color",
        SUIT_DIFFCOLOR => "alter",
        _ => "any",
    }
}

/// Is `seq` a real building rule (one card on another by rank)?
fn is_building(seq: i32) -> bool {
    !matches!(seq, 0 | SEQ_NO | SEQ_OSMOSIS | SEQ_SYNCH)
}

/// "Build down in alternating colours." for `rule`, plus the wrap-around note.
fn build_lines(rule: i32, key: &'static str, kind: i32, out: &mut Vec<Phrase>) {
    let seq = seq_of(rule);
    if seq == 0 && suit_of(rule) == 0 {
        if matches!(kind, CELL_TABLEAU | CELL_RESERVE | CELL_CELL) {
            out.push(Phrase::new("guide-build-any"));
        }
        return;
    }
    if !is_building(seq) && !(seq == 0 && suit_of(rule) != 0) {
        return;
    }
    out.push(
        Phrase::new(key)
            .word("dir", dir_word(seq))
            .word("suit", suit_word(suit_of(rule)))
            .word("kind", kind_word(kind)),
    );
    if wraps(rule) {
        let w = match seq {
            SEQ_UP | SEQ_UP2 | SEQ_UPRANK => "up",
            SEQ_DOWN | SEQ_DOWN2 | SEQ_DOWNRANK => "down",
            _ => "both",
        };
        out.push(Phrase::new("guide-wrap").word("dir", w));
    }
}

/// What may start an empty pile, from the rank and colour of `rule`.
/// Do the piles of a group start with different cards?
#[derive(Clone, Copy, PartialEq, Eq)]
enum Own {
    /// All the same.
    No,
    /// Only the suit differs.
    Suit,
    /// The rank differs.
    Card,
}

fn empty_line(rule: i32, kind: i32, own_ranks: Own, n: i32) -> Option<Phrase> {
    let k = kind_word(kind);
    let r = rank_of(rule);
    if own_ranks == Own::Card {
        return Some(Phrase::new("guide-empty-own").word("kind", k));
    }
    if own_ranks == Own::Suit && (r == 0 || (1..=13).contains(&r)) {
        return Some(
            Phrase::new("guide-empty-own-suit")
                .word("kind", k)
                .phrase("card", card_phrase(r, 0, false)),
        );
    }
    let clr = clr_of(rule);
    let p = match r {
        0 if clr == 0 || clr > CLR_BLACK => Phrase::new("guide-empty-any"),
        0 => Phrase::new("guide-empty-card").phrase("card", card_phrase(0, clr, false)),
        1..=13 => Phrase::new("guide-empty-card").phrase("card", card_phrase(r, clr, false)),
        RANK_NO => Phrase::new("guide-empty-none"),
        RANK_RANDOM => Phrase::new("guide-empty-base"),
        RANK_RANDOMPLUS1 => Phrase::new("guide-empty-base1"),
        RANK_SAMEBASE => Phrase::new("guide-empty-samebase"),
        RANK_KING4 => Phrase::new("guide-empty-king4"),
        RANK_AK => Phrase::new("guide-empty-ak"),
        _ => return None,
    };
    Some(p.word("kind", k).num("n", n))
}

/// "In order above" etc. for `prevDir`.
fn prev_where(prev_dir: i32) -> &'static str {
    match prev_dir {
        PREV_UP => "up",
        PREV_DOWN => "down",
        PREV_RIGHT => "right",
        PREV_LEFT => "left",
        _ => "other",
    }
}

/// The face-down pattern of a dealt pile.
fn face_line(hide: i32, piles: i32) -> Option<Phrase> {
    let p = match hide {
        0 => return None,
        HIDE_ALL => Phrase::new("guide-face-down-all"),
        HIDE_ODD | HIDE_EVEN => Phrase::new("guide-face-alternate"),
        -1 => Phrase::new("guide-face-top"),
        h if h < 0 => Phrase::new("guide-face-top-n").num("n", -h),
        h => Phrase::new("guide-face-bottom-n").num("n", h),
    };
    Some(p.num("piles", piles))
}

/// The face-down patterns of the piles of a group (they may differ, as in Scorpion).
fn face_lines(d: &Dealt, piles: &[usize], lines: &mut Vec<Phrase>) {
    let mut hides: Vec<i32> = piles.iter().map(|&i| d.cells[i].def.hide_style).collect();
    let all = hides.clone();
    hides.dedup();
    if hides.len() == 1 {
        if let Some(f) = face_line(hides[0], piles.len() as i32) {
            lines.push(f);
        }
        return;
    }
    let mut seen = vec![];
    for h in all.iter().copied() {
        if seen.contains(&h) {
            continue;
        }
        seen.push(h);
        let which: Vec<usize> = (0..all.len()).filter(|&j| all[j] == h).collect();
        let Some(f) = face_line(h, 2) else { continue };
        let first = which.iter().enumerate().all(|(n, &j)| n == j);
        lines.push(
            Phrase::new(if first {
                "guide-face-first"
            } else {
                "guide-face-some"
            })
            .num("n", which.len() as i32)
            .phrase("what", f),
        );
    }
}

/// How many cards were dealt to the piles `idx`.
fn deal_line(lens: &[i32], kind: i32) -> Option<Phrase> {
    let total: i32 = lens.iter().sum();
    if total == 0 {
        return None;
    }
    let n = lens.len() as i32;
    let min = *lens.iter().min().unwrap_or(&0);
    let max = *lens.iter().max().unwrap_or(&0);
    let k = kind_word(kind);
    if n == 1 || min == max {
        return Some(
            Phrase::new("guide-deal-equal")
                .num("piles", n)
                .num("each", max)
                .word("kind", k),
        );
    }
    let steps: Vec<i32> = lens.windows(2).map(|w| w[1] - w[0]).collect();
    if steps.iter().all(|&s| s == steps[0]) && steps[0] != 0 {
        return Some(
            Phrase::new("guide-deal-range")
                .num("from", lens[0])
                .num("to", lens[lens.len() - 1])
                .num("total", total)
                .word("kind", k),
        );
    }
    Some(
        Phrase::new("guide-deal-mixed")
            .num("total", total)
            .num("min", min)
            .num("max", max)
            .word("kind", k),
    )
}

/// The cells of one group differ only in their position and in the start card shown on the
/// empty pile (ranks of a clock, suits of foundations)?
fn same_rules(a: &LegacyCell, b: &LegacyCell) -> bool {
    let strip = |c: &LegacyCell| {
        let mut c = *c;
        c.x = 0;
        c.y = 0;
        c.blocked_by = [0, 0];
        c.start_count = 0;
        c.shape = 0;
        c.hide_style = 0;
        c.in_rule &= !(RANK_MASK | CLR_MASK);
        c.start_rule &= !(RANK_MASK | CLR_MASK);
        c
    };
    let starts = |c: &LegacyCell| {
        let r = rank_of(c.in_rule);
        (r == 0 || (1..=13).contains(&r)) && clr_of(c.in_rule) <= CLR_BLACK
    };
    strip(a) == strip(b)
        && (a.in_rule & (RANK_MASK | CLR_MASK) == b.in_rule & (RANK_MASK | CLR_MASK)
            || (starts(a) && starts(b)))
        && (matches!(a.shape, SHAPE_PYRAMID | SHAPE_BRAID | SHAPE_BIND)
            || (a.blocked_by == [0, 0]) == (b.blocked_by == [0, 0]))
}

/// Readable rules of `def`.
pub fn guide(def: &GameDef) -> Vec<Section> {
    let d = Dealt::new(def);
    let mut out = vec![goal(&d)];
    if d.game.pair != 0 {
        out.push(pairs(&d));
    }
    // piles in the order a new player meets them
    for kind in [
        CELL_TABLEAU,
        CELL_RESERVE,
        CELL_CELL,
        CELL_FOUNDATION,
        CELL_STOCK,
        CELL_WASTE,
    ] {
        let idx = d.of_kind(kind);
        // split into groups of piles with the same rules
        let mut groups: Vec<Vec<usize>> = vec![];
        for i in idx {
            match groups
                .iter_mut()
                .find(|g| same_rules(&d.cells[g[0]].def, &d.cells[i].def))
            {
                Some(g) => g.push(i),
                None => groups.push(vec![i]),
            }
        }
        for g in groups {
            out.push(pile_section(&d, kind, &g));
        }
    }
    out
}

fn goal(d: &Dealt) -> Section {
    let g = &d.game;
    let found = d.of_kind(CELL_FOUNDATION);
    let mut lines = vec![];
    let finish = {
        // the same choice as `Board::new_game`
        let n: i32 = found.iter().map(|&i| d.cells[i].def.max_count).sum();
        let i = g.cards.wrapping_sub(n);
        if i > 0 {
            if n == 0 || i > 8 { 2 } else { 1 }
        } else {
            0
        }
    };
    let spider = found
        .iter()
        .find(|&&i| group_of(d.cells[i].def.in_rule) == GROUP_ALL);
    match finish {
        0 if g.pair != 0 => lines.push(Phrase::new("guide-goal-pairs").num("n", g.cards)),
        0 => {
            if let Some(&i) = spider {
                let r = d.cells[i].def.in_rule;
                lines.push(
                    Phrase::new("guide-goal-spider")
                        .num("len", g.n_rank())
                        .phrase("first", card_phrase(rank_of(r), 0, false))
                        .word("dir", dir_word(seq_of(r)))
                        .word("suit", suit_word(suit_of(r)))
                        .num("n", g.cards),
                );
            } else {
                lines.push(Phrase::new("guide-goal-foundation").num("n", g.cards));
            }
        }
        1 => {
            let n: i32 = found.iter().map(|&i| d.cells[i].def.max_count).sum();
            lines.push(Phrase::new("guide-goal-full").num("n", n));
        }
        _ => {
            let by_rank = d.cells.iter().all(|c| {
                c.def.kind != CELL_TABLEAU
                    || matches!(seq_of(c.def.in_rule), SEQ_RANK | SEQ_UPDOWNRANK)
            });
            if d.cells.iter().any(|c| c.def.prev_rule != 0) {
                lines.push(Phrase::new("guide-goal-rows"));
            } else if by_rank {
                lines.push(Phrase::new("guide-goal-ranks").num("n", g.n_suit() * g.decks));
            } else {
                lines.push(Phrase::new("guide-goal-fan"));
            }
        }
    }
    if g.decks > 1 {
        lines.push(
            Phrase::new("guide-decks")
                .num("n", g.decks)
                .num("cards", g.cards),
        );
    }
    if g.n_suit() < 4 {
        let names = ["hearts", "diamonds", "clubs", "spades"];
        let suits = (0..4)
            .filter(|b| g.suit & (1 << b) != 0)
            .map(|b| Phrase::new("guide-suit-name").word("suit", names[b]))
            .collect();
        lines.push(
            Phrase::new("guide-only-suits")
                .and_list("suits", suits)
                .num("n", g.n_suit()),
        );
    }
    if g.n_rank() < 13 {
        let ranks = (1..=13)
            .filter(|r| g.rank & (1 << (r - 1)) != 0)
            .map(|r| Phrase::new("guide-rank-name").num("rank", r))
            .collect();
        lines.push(Phrase::new("guide-only-ranks").and_list("ranks", ranks));
    }
    Section {
        title: Phrase::new("guide-title-goal"),
        piles: found,
        lines,
    }
}

fn pairs(d: &Dealt) -> Section {
    let pair = d.game.pair;
    let mut lines = vec![];
    match pair {
        PAIR_SUIT => lines.push(Phrase::new("guide-pair-suit")),
        PAIR_RANK => lines.push(Phrase::new("guide-pair-rank")),
        PAIR_RANKCOLOR => lines.push(Phrase::new("guide-pair-rankcolor")),
        n => {
            lines.push(Phrase::new("guide-pair-sum").num("sum", n));
            if n < 13 {
                lines.push(Phrase::new("guide-pair-high").num("sum", n));
            }
        }
    }
    let piles = (0..d.cells.len())
        .filter(|&i| d.cells[i].def.kind != CELL_FOUNDATION && d.cells[i].def.kind != CELL_STOCK)
        .collect();
    Section {
        title: Phrase::new("guide-title-pairs"),
        piles,
        lines,
    }
}

fn pile_section(d: &Dealt, kind: i32, piles: &[usize]) -> Section {
    let c = &d.cells[piles[0]].def;
    let k = kind_word(kind);
    let holding_cells = kind == CELL_CELL
        && seq_of(c.in_rule) == SEQ_NO
        && rank_of(c.in_rule) == 0
        && c.prev_rule == 0
        && piles.iter().all(|&i| d.cells[i].cards.len() <= 1);
    let title = Phrase::new("guide-title-pile")
        .word("kind", if holding_cells { "freecell" } else { k })
        .num("n", piles.len() as i32);
    let mut lines = vec![];
    let lens: Vec<i32> = piles
        .iter()
        .map(|&i| d.cells[i].cards.len() as i32)
        .collect();

    // ---- the deal
    match kind {
        CELL_STOCK => {
            let n: i32 = lens.iter().sum();
            if n > 0 {
                lines.push(Phrase::new("guide-deal-stock").num("n", n));
            } else {
                lines.push(Phrase::new("guide-deal-stock-empty"));
            }
        }
        CELL_FOUNDATION if matches!(c.deal, DEAL_START | DEAL_START_COL | DEAL_START1) => {
            lines.push(Phrase::new(match c.deal {
                DEAL_START1 => "guide-deal-start1",
                DEAL_START_COL => "guide-deal-start-col",
                _ => "guide-deal-start",
            }));
        }
        // a single foundation dealt a card of a fixed rank: "It starts with an Ace" follows
        CELL_FOUNDATION
            if lens.len() == 1 && lens[0] == 1 && (1..=13).contains(&rank_of(c.in_rule)) => {}
        CELL_FOUNDATION if lens.iter().any(|&l| l > 0) => {
            let total: i32 = lens.iter().sum();
            let full = lens.iter().filter(|&&l| l > 0).count() as i32;
            lines.push(
                Phrase::new("guide-deal-found")
                    .num("total", total)
                    .num("full", full)
                    .num("piles", lens.len() as i32),
            );
        }
        _ => {
            if let Some(p) = deal_line(&lens, kind) {
                lines.push(p);
                if kind != CELL_WASTE {
                    face_lines(d, piles, &mut lines);
                }
            }
            let sr = c.start_rule;
            // piles with a rule for their first card, when only some have one (Baker's Dozen)
            let with_start: Vec<usize> = (0..piles.len())
                .filter(|&j| d.cells[piles[j]].def.start_rule != 0)
                .collect();
            let start_own = with_start.len() == piles.len()
                && piles.iter().any(|&i| {
                    d.cells[i].def.start_rule & (RANK_MASK | CLR_MASK)
                        != sr & (RANK_MASK | CLR_MASK)
                });
            let only_some = |p: Phrase| {
                if with_start.len() == piles.len() {
                    p
                } else if with_start.iter().enumerate().all(|(n, &j)| n == j) {
                    Phrase::new("guide-face-first")
                        .num("n", with_start.len() as i32)
                        .phrase("what", p)
                } else {
                    Phrase::new("guide-face-some")
                        .num("n", with_start.len() as i32)
                        .phrase("what", p)
                }
            };
            if sr != 0 && lens.iter().any(|&l| l > 0) {
                if start_own {
                    lines.push(Phrase::new("guide-start-own"));
                } else if rank_of(sr) != 0 || clr_of(sr) != 0 {
                    let clr = clr_of(sr);
                    let per_pile = (CLR_HDCS..=CLR_CDHS).contains(&clr);
                    let r = rank_of(sr);
                    if (1..=13).contains(&r) || r == 0 {
                        lines.push(only_some(
                            Phrase::new("guide-start-bottom")
                                .phrase(
                                    "cards",
                                    card_phrase(r, if per_pile { 0 } else { clr }, true),
                                )
                                .word("kind", k),
                        ));
                    } else {
                        lines.push(Phrase::new("guide-start-base").word("kind", k));
                    }
                }
                if seq_of(sr) == SEQ_RANK {
                    lines.push(Phrase::new("guide-start-rank"));
                } else if is_building(seq_of(sr)) {
                    lines.push(
                        Phrase::new("guide-start-built")
                            .word("dir", dir_word(seq_of(sr)))
                            .word("suit", suit_word(suit_of(sr))),
                    );
                } else if suit_of(sr) != 0 && seq_of(c.in_rule) != SEQ_NO {
                    lines
                        .push(Phrase::new("guide-start-suit").word("suit", suit_word(suit_of(sr))));
                }
            }
        }
    }
    match c.shape {
        SHAPE_PYRAMID => lines.push(Phrase::new("guide-shape-pyramid")),
        SHAPE_BRAID | SHAPE_BIND => lines.push(Phrase::new("guide-shape-overlap")),
        _ => {}
    }

    // ---- what can be played here
    let pair_game = d.game.pair != 0;
    let differ = |m: i32| {
        piles
            .iter()
            .any(|&i| d.cells[i].def.in_rule & m != c.in_rule & m)
    };
    let own_ranks = if differ(RANK_MASK) {
        Own::Card
    } else if differ(CLR_MASK) {
        Own::Suit
    } else {
        Own::No
    };
    let seq = seq_of(c.in_rule);
    let rank = rank_of(c.in_rule);
    match kind {
        CELL_STOCK => stock_lines(d, piles[0], &mut lines),
        CELL_WASTE => {
            let from_stock_only = dest_of(c.in_rule) == 1 << CELL_STOCK;
            if from_stock_only || d.has(CELL_STOCK) {
                lines.push(Phrase::new("guide-waste"));
            }
            if !from_stock_only {
                rule_lines(d, c, kind, own_ranks, false, 1, &mut lines);
            }
            if c.max_show < 255 {
                lines.push(Phrase::new("guide-show").num("n", c.max_show));
            }
        }
        _ if holding_cells => {
            lines.push(Phrase::new("guide-freecell"));
            if dest_of(c.in_rule) != 0 {
                lines.push(
                    Phrase::new("guide-only-from").list("kinds", kinds_phrases(dest_of(c.in_rule))),
                );
            }
        }
        CELL_FOUNDATION if pair_game && rank == RANK_NO => {
            lines.push(Phrase::new("guide-pair-discard"));
        }
        _ if seq == SEQ_NO && rank == RANK_NO => {
            lines.push(Phrase::new(if pair_game {
                "guide-nobuild-pair"
            } else {
                "guide-nobuild"
            }));
        }
        _ => {
            // a pile that is never empty needs no rule for its first card
            // (a foundation dealt a card of any rank: the rule for its first card never applies)
            let never_empty = kind == CELL_FOUNDATION
                && lens.iter().all(|&l| l > 0)
                && rank == 0
                && clr_of(c.in_rule) == 0
                && !matches!(c.deal, DEAL_START | DEAL_START_COL | DEAL_START1);
            rule_lines(
                d,
                c,
                kind,
                own_ranks,
                !never_empty,
                piles.len() as i32,
                &mut lines,
            )
        }
    }

    // ---- moving cards out
    if kind != CELL_STOCK {
        out_lines(d, c, kind, &mut lines);
    }

    // ---- blocked piles
    let blockers: Vec<i32> = c
        .blocked_by
        .iter()
        .filter(|&&b| b != 0)
        .map(|&b| piles[0] as i32 + b)
        .filter(|&i| i >= 0 && (i as usize) < d.cells.len())
        .collect();
    if c.shape != SHAPE_PYRAMID
        && c.shape != SHAPE_BRAID
        && c.shape != SHAPE_BIND
        && let Some(&b) = blockers.first()
    {
        let bk = d.cells[b as usize].def.kind;
        if bk == kind {
            lines.push(Phrase::new("guide-blocked-same").word("kind", k));
        } else {
            lines.push(Phrase::new("guide-blocked").phrase("by", kind_pl(bk)));
        }
    }
    if c.autoplay == AUTO_NO && d.game.autoplay != 0 && kind != CELL_STOCK && kind != CELL_WASTE {
        lines.push(Phrase::new("guide-no-autoplay"));
    }

    Section {
        title,
        piles: piles.to_vec(),
        lines,
    }
}

/// Building rules of a pile that takes cards.
fn rule_lines(
    d: &Dealt,
    c: &LegacyCell,
    kind: i32,
    own_ranks: Own,
    first_card: bool,
    n_piles: i32,
    lines: &mut Vec<Phrase>,
) {
    let k = kind_word(kind);
    let r = c.in_rule;
    let seq = seq_of(r);
    // first card
    if group_of(r) == GROUP_ALL {
        lines.push(Phrase::new("guide-group-all13").num("n", d.game.n_rank()));
        return;
    }
    if seq == SEQ_NO {
        lines.push(Phrase::new("guide-one-card").word("kind", k));
    }
    if first_card && let Some(p) = empty_line(r, kind, own_ranks, n_piles) {
        // a pile that takes any single card needs no sentence of its own
        if !(rank_of(r) == 0 && clr_of(r) == 0 && seq == SEQ_NO && kind != CELL_FOUNDATION) {
            lines.push(p);
        }
    }
    // building
    build_lines(r, "guide-build", kind, lines);
    if c.max_count < 255 && !(kind == CELL_FOUNDATION && c.max_count >= d.game.n_rank()) {
        lines.push(Phrase::new("guide-max").num("n", c.max_count));
    }
    // previous pile
    let p = c.prev_rule;
    if p != 0 {
        let w = prev_where(c.prev_dir);
        match seq_of(p) {
            SEQ_OSMOSIS => lines.push(
                Phrase::new("guide-prev-osmosis")
                    .word("where", w)
                    .word("kind", k),
            ),
            SEQ_SYNCH => lines.push(
                Phrase::new("guide-prev-synch")
                    .word("where", w)
                    .word("kind", k),
            ),
            s if is_building(s) => lines.push(
                Phrase::new("guide-prev-build")
                    .word("where", w)
                    .word("dir", dir_word(s))
                    .word("suit", suit_word(suit_of(p))),
            ),
            _ => {}
        }
    }
    // moves between piles of the same kind
    let s = c.same_rule;
    if s != 0 {
        let differs = |m: i32| s & m != r & m;
        if is_building(seq_of(s)) && differs(SEQ1_MASK | SUIT_MASK) {
            lines.push(
                Phrase::new("guide-same-build")
                    .word("kind", k)
                    .word("dir", dir_word(seq_of(s)))
                    .word("suit", suit_word(suit_of(s))),
            );
            if wraps(s) && !wraps(r) {
                lines.push(Phrase::new("guide-wrap").word("dir", "both"));
            }
        }
        if differs(RANK_MASK | CLR_MASK) {
            match rank_of(s) {
                RANK_NO => lines.push(Phrase::new("guide-same-empty-none").word("kind", k)),
                0 => lines.push(Phrase::new("guide-same-empty-any").word("kind", k)),
                _ => {
                    if let Some(e) = empty_line(s, kind, Own::No, 2) {
                        lines.push(
                            Phrase::new("guide-same-empty")
                                .word("kind", k)
                                .phrase("rule", e),
                        );
                    }
                }
            }
        }
    }
    // where cards may come from
    let from = dest_of(r);
    if from != 0 && kind != CELL_WASTE {
        lines.push(Phrase::new("guide-only-from").list("kinds", kinds_phrases(from)));
    }
    // moving groups
    if matches!(kind, CELL_TABLEAU | CELL_RESERVE | CELL_CELL)
        && (is_building(seq) || seq == 0)
        && !(group_of(r) == GROUP_ANYSEQ && is_building(seq_of(c.out_rule)))
    {
        group_lines(d, r, kind, lines);
    }
    // face-down cards
    if c.onhid == ONHID_ANY {
        lines.push(Phrase::new("guide-onhid-any"));
    } else if c.onhid == ONHID_K {
        lines.push(Phrase::new("guide-onhid-king"));
    }
}

fn group_lines(d: &Dealt, rule: i32, kind: i32, lines: &mut Vec<Phrase>) {
    let k = kind_word(kind);
    match group_of(rule) {
        0 if is_building(seq_of(rule)) => {
            lines.push(Phrase::new("guide-group-seq").word("kind", k));
        }
        GROUP_NO => {
            lines.push(Phrase::new("guide-group-one"));
            if d.has_spare_room() {
                lines.push(Phrase::new("guide-group-supermove"));
            }
        }
        GROUP_NOEMPTY => lines.push(Phrase::new("guide-group-notall")),
        GROUP_ANYSEQ => lines.push(Phrase::new("guide-group-any")),
        GROUP_TOEMPTY => lines.push(Phrase::new("guide-group-toempty")),
        GROUP_ANYFREECELLSEQ => lines.push(Phrase::new("guide-group-anyfc")),
        GROUP_PILE => lines.push(Phrase::new("guide-group-pile")),
        _ => {}
    }
}

/// Restrictions on taking cards out of a pile and the `fill` attribute.
fn out_lines(d: &Dealt, c: &LegacyCell, kind: i32, lines: &mut Vec<Phrase>) {
    let o = c.out_rule;
    if rank_of(o) == RANK_NO {
        lines.push(Phrase::new("guide-no-out").word("kind", kind_word(kind)));
    } else if kind != CELL_FOUNDATION {
        let s = seq_of(o);
        if is_building(s) {
            lines.push(
                Phrase::new("guide-out-built")
                    .word("dir", dir_word(s))
                    .word("suit", suit_word(suit_of(o))),
            );
        } else if suit_of(o) != 0 {
            lines.push(Phrase::new("guide-out-suit").word("suit", suit_word(suit_of(o))));
        }
        if group_of(o) == GROUP_NOEMPTY {
            lines.push(Phrase::new("guide-group-notall"));
        }
    }
    let to = dest_of(o);
    if to != 0 {
        lines.push(Phrase::new("guide-only-to").list("kinds", kinds_phrases(to)));
    }
    if c.fill > 0 && kind != CELL_STOCK {
        let i = d
            .cells
            .iter()
            .position(|x| std::ptr::eq(&x.def, c))
            .unwrap_or(0);
        lines.push(Phrase::new("guide-fill").list("kinds", kinds_phrases(d.dest_kinds(i))));
    }
}

fn stock_lines(d: &Dealt, i: usize, lines: &mut Vec<Phrase>) {
    let c = &d.cells[i].def;
    let dest = d.dest_kinds(i);
    let dest_kind = (0..6).find(|k| dest & (1 << k) != 0).unwrap_or(CELL_WASTE);
    let n_dest = d.count(dest_kind) as i32;
    let to = kind_n(dest_kind, n_dest);
    let start = d.cells[i].cards.len();
    let to_waste = dest_kind == CELL_WASTE && d.waste().is_some();
    if c.fill > 0 || c.deal == DEAL_FILL {
        lines.push(
            Phrase::new("guide-stock-fill")
                .phrase("to", to.clone())
                .num("n", n_dest),
        );
    }
    match c.deal {
        DEAL_FILL => {}
        DEAL_GAPS => {
            lines.push(Phrase::new("guide-stock-gaps").num("n", c.redeal));
            return;
        }
        DEAL_BOTTOMTOTOP => {
            lines.push(Phrase::new("guide-stock-bottomtotop").num("n", c.redeal));
            return;
        }
        DEAL_MAX => lines.push(
            Phrase::new("guide-stock-max").phrase("to", to.clone()).num(
                "max",
                d.cells
                    .iter()
                    .find(|x| x.def.kind == dest_kind)
                    .map_or(0, |x| x.def.max_count),
            ),
        ),
        n if n > 0 && start > 0 => {
            if to_waste || n_dest <= 1 {
                lines.push(
                    Phrase::new("guide-stock-deal")
                        .num("n", n)
                        .phrase("to", to.clone()),
                );
            } else if n == n_dest {
                lines.push(Phrase::new("guide-stock-deal-each").phrase("to", to.clone()));
            } else {
                lines.push(
                    Phrase::new("guide-stock-deal-round")
                        .num("n", n)
                        .phrase("to", to.clone()),
                );
            }
        }
        _ => {}
    }
    // redeals
    let shuffle = if c.shuffle == SHUFFLE_RAND {
        "yes"
    } else {
        "no"
    };
    let times = |p: Phrase| {
        if c.redeal == REDEAL_INF {
            p.word("times", "inf")
        } else {
            p.word("times", "n").num("n", c.redeal)
        }
    };
    if c.redeal == 0 {
        if to_waste {
            lines.push(Phrase::new("guide-redeal-none"));
        }
    } else if to_waste {
        lines.push(times(
            Phrase::new("guide-redeal-waste").word("shuffle", shuffle),
        ));
    } else {
        lines.push(times(
            Phrase::new("guide-redeal-gather")
                .phrase("from", to)
                .word("shuffle", shuffle),
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn phrase_keys_include_nested_ones() {
        let p = Phrase::new("a").phrase("x", Phrase::new("b")).list(
            "y",
            vec![
                Phrase::new("c"),
                Phrase::new("d").phrase("z", Phrase::new("e")),
            ],
        );
        assert_eq!(p.keys(), vec!["a", "b", "c", "d", "e"]);
    }
}
