//! Raw integer view of a game definition, bit-for-bit identical to the C++
//! `Tcell0`, `TcellElem` and `Tgame` structures of the original XM Solitaire.
//!
//! The typed model in [`crate::rules`] converts to and from these structures.
//! The XML loader in `xmsol-rules` fills them in the same order and with the
//! same defaults as the C++ parser, then converts them into the typed model.
//! Golden dumps taken from the C++ program compare directly against
//! [`LegacyCell`].

/// Numeric constants copied from `xmsol.h`. Names follow the C++ ones.
#[allow(missing_docs)]
pub mod c {
    pub const RANK_ROT: u32 = 0;
    pub const RANK_MASK: i32 = 0xff;
    pub const RANK_NO: i32 = 14;
    pub const RANK_RANDOM: i32 = 15;
    pub const RANK_RANDOMPLUS1: i32 = 16;
    pub const RANK_SAMEBASE: i32 = 17;
    pub const RANK_KING4: i32 = 18;
    pub const RANK_AK: i32 = 19;

    pub const CLR_ROT: u32 = 8;
    pub const CLR_MASK: i32 = 0xf00;
    pub const CLR_HEART: i32 = 1;
    pub const CLR_DIAMOND: i32 = 2;
    pub const CLR_CLUB: i32 = 3;
    pub const CLR_SPADE: i32 = 4;
    pub const CLR_RED: i32 = 5;
    pub const CLR_BLACK: i32 = 6;
    pub const CLR_HDCS: i32 = 7;
    pub const CLR_HSDC: i32 = 8;
    pub const CLR_CDHS: i32 = 9;

    pub const SUIT_ROT: u32 = 12;
    pub const SUIT_MASK: i32 = 0xf000;
    pub const SUIT_SAME: i32 = 1;
    pub const SUIT_DIFF: i32 = 2;
    pub const SUIT_SAMECOLOR: i32 = 3;
    pub const SUIT_DIFFCOLOR: i32 = 4;

    pub const SEQ_ROT: u32 = 16;
    pub const SEQ_MASK: i32 = 0xf0000;
    pub const CONT_ROT: u32 = 20;
    pub const CONT_MASK: i32 = 0x10_0000;
    pub const SEQ1_MASK: i32 = 0x1f_0000;
    pub const SEQ_NO: i32 = 1;
    pub const SEQ_DOWN: i32 = 2;
    pub const SEQ_UP: i32 = 3;
    pub const SEQ_UPDOWN: i32 = 4;
    pub const SEQ_DOWN2: i32 = 5;
    pub const SEQ_UP2: i32 = 6;
    pub const SEQ_UPDOWN2: i32 = 7;
    pub const SEQ_RANK: i32 = 8;
    pub const SEQ_UPDOWNRANK: i32 = 9;
    pub const SEQ_OSMOSIS: i32 = 10;
    pub const SEQ_SYNCH: i32 = 11;
    pub const SEQ_HIGHER: i32 = 12;
    pub const SEQ_LOWER: i32 = 13;
    pub const SEQ_UPRANK: i32 = 14;
    pub const SEQ_DOWNRANK: i32 = 15;

    pub const GROUP_ROT: u32 = 21;
    pub const GROUP_MASK: i32 = 0xe0_0000;
    pub const GROUP_NO: i32 = 1;
    pub const GROUP_NOEMPTY: i32 = 2;
    pub const GROUP_ANYSEQ: i32 = 3;
    pub const GROUP_ALL: i32 = 4;
    pub const GROUP_TOEMPTY: i32 = 5;
    pub const GROUP_ANYFREECELLSEQ: i32 = 6;
    pub const GROUP_PILE: i32 = 7;

    pub const DEST_ROT: u32 = 25;
    pub const DEST_MASK: i32 = 0x7e00_0000;

    pub const CELL_CELL: i32 = 0;
    pub const CELL_FOUNDATION: i32 = 1;
    pub const CELL_TABLEAU: i32 = 2;
    pub const CELL_RESERVE: i32 = 3;
    pub const CELL_STOCK: i32 = 4;
    pub const CELL_WASTE: i32 = 5;

    pub const DIR_NO: i32 = 0;
    pub const DIR_DOWN: i32 = 1;
    pub const DIR_RIGHT: i32 = 2;
    pub const DIR_UP: i32 = 3;
    pub const DIR_LEFT: i32 = 4;

    pub const PREV_DOWN: i32 = 256;
    pub const PREV_RIGHT: i32 = 257;
    pub const PREV_UP: i32 = 258;
    pub const PREV_LEFT: i32 = 259;

    pub const HIDE_ALL: i32 = 256;
    pub const HIDE_ODD: i32 = 257;
    pub const HIDE_EVEN: i32 = 258;

    pub const SHAPE_LEFT: i32 = 0;
    pub const SHAPE_RIGHT: i32 = 1;
    pub const SHAPE_CENTER: i32 = 2;
    pub const SHAPE_INCR: i32 = 3;
    pub const SHAPE_DECR: i32 = 4;
    pub const SHAPE_INCR2: i32 = 5;
    pub const SHAPE_DECR2: i32 = 6;
    pub const SHAPE_FIRST: i32 = 7;
    pub const SHAPE_LAST: i32 = 8;
    pub const SHAPE_PYRAMID: i32 = 9;
    pub const SHAPE_BRAID: i32 = 10;
    pub const SHAPE_BIND: i32 = 11;
    pub const SHAPE_SIDE: i32 = 12;

    pub const DEAL_FILL: i32 = 256;
    pub const DEAL_GAPS: i32 = 257;
    pub const DEAL_BOTTOMTOTOP: i32 = 258;
    pub const DEAL_MAX: i32 = 259;
    pub const DEAL_START: i32 = 260;
    pub const DEAL_START_COL: i32 = 261;
    pub const DEAL_START1: i32 = 262;

    pub const PAIR_SUIT: i32 = 256;
    pub const PAIR_RANK: i32 = 257;
    pub const PAIR_RANKCOLOR: i32 = 258;

    pub const SHUFFLE_NO: i32 = 0;
    pub const SHUFFLE_RAND: i32 = 1;

    pub const UNDER_NEXT: i32 = 257;
    pub const UNDER_NEXT1: i32 = 258;
    pub const UNDER_WASTE: i32 = 259;

    pub const AUTO_NO: i32 = 0;
    pub const AUTO_YES: i32 = 1;
    pub const AUTO_BASE: i32 = 2;

    pub const ONHID_AUTO: i32 = 0;
    pub const ONHID_BLOCKED: i32 = 1;
    pub const ONHID_ANY: i32 = 2;
    pub const ONHID_K: i32 = 3;

    /// `startCount` value meaning "all remaining cards" (`0x7fff`).
    pub const START_ALL: i32 = 0x7fff;
    /// `redeal` value meaning "unlimited" (`0x7fffffff`).
    pub const REDEAL_INF: i32 = 0x7fff_ffff;
}

use c::*;

/// Mirror of the C++ `Tcell0` struct: every field is the raw `int`.
///
/// Field order in [`LegacyCell::to_array`] is the declaration order of the C++
/// struct.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct LegacyCell {
    /// `type`: `CELL_*`.
    pub kind: i32,
    /// `x`
    pub x: i32,
    /// `y`
    pub y: i32,
    /// `dir`: `DIR_*`.
    pub dir: i32,
    /// `spacing`
    pub spacing: i32,
    /// `fill`
    pub fill: i32,
    /// `hideStyle`
    pub hide_style: i32,
    /// `deal`
    pub deal: i32,
    /// `redeal`
    pub redeal: i32,
    /// `shuffle`
    pub shuffle: i32,
    /// `redealCount` (runtime counter, `0` after loading).
    pub redeal_count: i32,
    /// `startCount`
    pub start_count: i32,
    /// `shape`
    pub shape: i32,
    /// `maxCount`
    pub max_count: i32,
    /// `maxShow`
    pub max_show: i32,
    /// `blockedBy[2]`
    pub blocked_by: [i32; 2],
    /// `prevDir`
    pub prev_dir: i32,
    /// `autoplay`
    pub autoplay: i32,
    /// `onhid`
    pub onhid: i32,
    /// `inRule`
    pub in_rule: i32,
    /// `outRule`
    pub out_rule: i32,
    /// `sameRule`
    pub same_rule: i32,
    /// `prevRule`
    pub prev_rule: i32,
    /// `startRule`
    pub start_rule: i32,
}

/// Names of the fields of [`LegacyCell::to_array`], in order.
pub const LEGACY_CELL_FIELDS: [&str; 25] = [
    "type",
    "x",
    "y",
    "dir",
    "spacing",
    "fill",
    "hideStyle",
    "deal",
    "redeal",
    "shuffle",
    "redealCount",
    "startCount",
    "shape",
    "maxCount",
    "maxShow",
    "blockedBy[0]",
    "blockedBy[1]",
    "prevDir",
    "autoplay",
    "onhid",
    "inRule",
    "outRule",
    "sameRule",
    "prevRule",
    "startRule",
];

impl LegacyCell {
    /// All 25 integers in the order of the C++ `Tcell0` declaration
    /// (see [`LEGACY_CELL_FIELDS`]).
    pub fn to_array(&self) -> [i32; 25] {
        [
            self.kind,
            self.x,
            self.y,
            self.dir,
            self.spacing,
            self.fill,
            self.hide_style,
            self.deal,
            self.redeal,
            self.shuffle,
            self.redeal_count,
            self.start_count,
            self.shape,
            self.max_count,
            self.max_show,
            self.blocked_by[0],
            self.blocked_by[1],
            self.prev_dir,
            self.autoplay,
            self.onhid,
            self.in_rule,
            self.out_rule,
            self.same_rule,
            self.prev_rule,
            self.start_rule,
        ]
    }

    /// Inverse of [`LegacyCell::to_array`].
    pub fn from_array(a: [i32; 25]) -> Self {
        Self {
            kind: a[0],
            x: a[1],
            y: a[2],
            dir: a[3],
            spacing: a[4],
            fill: a[5],
            hide_style: a[6],
            deal: a[7],
            redeal: a[8],
            shuffle: a[9],
            redeal_count: a[10],
            start_count: a[11],
            shape: a[12],
            max_count: a[13],
            max_show: a[14],
            blocked_by: [a[15], a[16]],
            prev_dir: a[17],
            autoplay: a[18],
            onhid: a[19],
            in_rule: a[20],
            out_rule: a[21],
            same_rule: a[22],
            prev_rule: a[23],
            start_rule: a[24],
        }
    }

    /// Human readable list of the fields that differ (`name: self != other`).
    /// Empty when equal. Intended for golden-dump comparison tests.
    pub fn diff(&self, other: &LegacyCell) -> Vec<String> {
        let a = self.to_array();
        let b = other.to_array();
        (0..25)
            .filter(|&i| a[i] != b[i])
            .map(|i| format!("{}: {} != {}", LEGACY_CELL_FIELDS[i], a[i], b[i]))
            .collect()
    }
}

/// Mirror of the C++ `TcellElem` (a `Tcell0` plus `w`, `h`, `repeat`, `lines`),
/// i.e. a cell element as written in XML, before `newGame` expands it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LegacyCellElem {
    /// The `Tcell0` part.
    pub cell: LegacyCell,
    /// `w`
    pub w: i32,
    /// `h`
    pub h: i32,
    /// `repeat`
    pub repeat: i32,
    /// `lines`
    pub lines: i32,
}

impl LegacyCellElem {
    /// The `TcellElem::TcellElem(int type)` constructor: default attributes
    /// for each cell type.
    pub fn new(kind: i32) -> Self {
        let mut c = LegacyCell {
            kind,
            shape: SHAPE_LEFT,
            autoplay: 1,
            dir: DIR_NO,
            spacing: 100,
            prev_dir: PREV_LEFT,
            max_count: 255,
            max_show: 255,
            ..LegacyCell::default()
        };
        match kind {
            CELL_TABLEAU => {
                c.dir = DIR_DOWN;
                c.y = 320;
                c.start_count = START_ALL;
                c.in_rule = SEQ_DOWN << SEQ_ROT;
            }
            CELL_FOUNDATION => {
                c.in_rule = (SEQ_UP << SEQ_ROT) | (SUIT_SAME << SUIT_ROT) | (1 << RANK_ROT);
            }
            CELL_RESERVE => {
                c.in_rule = (SEQ_NO << SEQ_ROT) | (RANK_NO << RANK_ROT);
            }
            CELL_CELL => {
                c.in_rule = SEQ_NO << SEQ_ROT;
            }
            CELL_WASTE => {
                c.in_rule = 1 << (CELL_STOCK as u32 + DEST_ROT);
            }
            CELL_STOCK => {
                c.start_count = START_ALL;
                c.in_rule = (SEQ_NO << SEQ_ROT) | (RANK_NO << RANK_ROT);
                c.hide_style = HIDE_ALL;
                c.onhid = ONHID_BLOCKED;
                c.deal = 1;
            }
            _ => {}
        }
        c.in_rule |= GROUP_NO << GROUP_ROT;
        Self {
            cell: c,
            w: 1000,
            h: 1000,
            repeat: 1,
            lines: 1,
        }
    }
}

/// Mirror of the C++ `Tgame` fields that are set while loading.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LegacyGame {
    /// `name`
    pub name: String,
    /// `pair`
    pub pair: i32,
    /// `decks`
    pub decks: i32,
    /// `suit` (bit 0 hearts, 1 diamonds, 2 clubs, 3 spades).
    pub suit: i32,
    /// `rank` (bit 0 ace .. bit 12 king).
    pub rank: i32,
    /// `autoplay`
    pub autoplay: i32,
    /// `cells` (after `Tgame::check`).
    pub cells: Vec<LegacyCellElem>,
    /// `cards` (computed by `check`).
    pub cards: i32,
    /// `stocks` (computed by `check`).
    pub stocks: i32,
    /// `ruleSeq` (computed by `check`).
    pub rule_seq: i32,
    /// `ruleSuit` (computed by `check`).
    pub rule_suit: i32,
    /// `ruleGroup` (computed by `check`).
    pub rule_group: i32,
}

impl LegacyGame {
    /// The `Tgame::Tgame()` constructor.
    pub fn new() -> Self {
        Self {
            name: "Unknown".to_string(),
            pair: 0,
            decks: 1,
            suit: 0xf,
            rank: 0x1fff,
            autoplay: 1,
            cells: Vec::new(),
            cards: 0,
            stocks: 0,
            rule_seq: 0,
            rule_suit: 0,
            rule_group: 0,
        }
    }

    /// `Tgame::Nsuit()`: number of suits in the game.
    pub fn n_suit(&self) -> i32 {
        (self.suit & 0xf).count_ones() as i32
    }

    /// `Tgame::Nrank()`: number of ranks in the game.
    pub fn n_rank(&self) -> i32 {
        (self.rank & 0x1fff).count_ones() as i32
    }

    /// Recompute `cards`, `stocks`, `ruleSeq`, `ruleSuit` and `ruleGroup`
    /// from the (already checked) cells, exactly as `Tgame::check` does.
    pub fn derive(&mut self) {
        let suits = self.n_suit();
        let ranks = self.n_rank();
        self.cards = self.decks.wrapping_mul(ranks).wrapping_mul(suits);
        self.stocks = 0;
        self.rule_seq = 0;
        self.rule_suit = 0;
        self.rule_group = GROUP_NO;
        for e in &self.cells {
            let c = &e.cell;
            if c.kind == CELL_STOCK {
                self.stocks = self.stocks.wrapping_add(e.repeat);
            }
            if c.kind != CELL_FOUNDATION {
                let rule = (c.in_rule & SEQ_MASK) >> SEQ_ROT;
                if rule != 0 && (rule != SEQ_NO || self.rule_seq == 0) {
                    self.rule_seq = rule;
                }
                let rule = (c.in_rule & SUIT_MASK) >> SUIT_ROT;
                if rule != 0 {
                    self.rule_suit = rule;
                }
                let rule = (c.in_rule & GROUP_MASK) >> GROUP_ROT;
                if rule != GROUP_NOEMPTY && rule != GROUP_NO {
                    self.rule_group = rule;
                }
            }
        }
    }

    /// `Tgame::check()`: post-processing applied after a `<game>` element has
    /// been parsed. Returns `false` when the game has no cells (the C++ loader
    /// silently discards such a game).
    pub fn check(&mut self) -> bool {
        if self.cells.is_empty() {
            return false;
        }
        if self.pair != 0
            && let Some(e) = self
                .cells
                .iter_mut()
                .find(|e| e.cell.kind == CELL_FOUNDATION)
        {
            // Note: overwrites the whole rule, including the group bits.
            e.cell.in_rule = (RANK_NO << RANK_ROT) | (SEQ_NO << SEQ_ROT);
        }
        let suits = self.n_suit();
        let ranks = self.n_rank();
        let decks = self.decks;
        for e in &mut self.cells {
            e.w = e.w.min(1000i32.wrapping_sub(e.cell.x));
            e.h = e.h.min(1000i32.wrapping_sub(e.cell.y));
            if e.lines > 1 && e.repeat == 1 {
                e.repeat = e.lines;
            }
            let c = &mut e.cell;
            if c.dir == DIR_NO && (c.out_rule & GROUP_MASK) == 0 {
                c.out_rule |= GROUP_NO << GROUP_ROT;
            }
            let ps = c.prev_rule & SEQ_MASK;
            if (ps == SEQ_SYNCH << SEQ_ROT || ps == SEQ_OSMOSIS << SEQ_ROT)
                && (c.prev_rule & RANK_MASK) == 0
            {
                c.prev_rule |= RANK_NO << RANK_ROT;
            }
            if c.kind == CELL_FOUNDATION
                && (c.in_rule & CONT_MASK) != 0
                && e.repeat == decks.wrapping_mul(suits)
                && c.max_count == 255
                && (decks > 1 || (c.in_rule & SUIT_MASK) != (SUIT_SAME << SUIT_ROT))
            {
                c.max_count = ranks;
            }
        }
        self.derive();
        true
    }
}

impl Default for LegacyGame {
    fn default() -> Self {
        Self::new()
    }
}
