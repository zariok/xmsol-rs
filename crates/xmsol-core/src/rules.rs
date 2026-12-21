//! Typed model of an XM Solitaire game definition.
//!
//! A [`GameDef`] is what one `<game>` element of a rules XML file describes
//! (after the C++ `Tgame::check` post-processing). Each `<cell>`-like element
//! becomes a [`CellSpec`] (a [`CellDef`] plus the `repeat`/`lines`/`w`/`h`
//! layout attributes). [`GameDef::expand`] produces the per-cell list the
//! engine plays with (what `Tboard::newGame` builds).
//!
//! Every type converts to and from the raw integers the C++ program stores
//! ([`legacy`]) with `to_legacy` / `from_legacy`; the conversion is lossless
//! for every value the C++ parser can produce.
//!
//! Where the C++ program accepts a free integer *or* a keyword (for example
//! `deal="3"` or `deal="fill"`), the type is an enum with a numeric variant
//! plus keyword variants; integers that collide with a keyword's internal code
//! are canonicalised to the keyword by `from_legacy`.

mod expand;
pub mod legacy;

pub use expand::previous_cell_indices;

use legacy::c::*;
use legacy::{LegacyCell, LegacyCellElem, LegacyGame};
use std::fmt;

/// A raw integer that does not correspond to any value of the typed model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LegacyError {
    /// Which field was being converted.
    pub field: &'static str,
    /// The offending raw value.
    pub value: i32,
}

impl fmt::Display for LegacyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "invalid value {} (0x{:x}) for {}",
            self.value, self.value, self.field
        )
    }
}

impl std::error::Error for LegacyError {}

fn bad(field: &'static str, value: i32) -> LegacyError {
    LegacyError { field, value }
}

/// Declares a fieldless enum together with `to_legacy` / `from_legacy`.
macro_rules! int_enum {
    ($(#[$meta:meta])* $name:ident, $field:literal, { $($(#[$vmeta:meta])* $var:ident = $val:expr),+ $(,)? }) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum $name { $($(#[$vmeta])* $var),+ }

        impl $name {
            /// The integer the C++ program stores for this value.
            pub const fn to_legacy(self) -> i32 {
                match self { $(Self::$var => $val),+ }
            }
            /// Inverse of [`Self::to_legacy`].
            pub fn from_legacy(v: i32) -> Result<Self, LegacyError> {
                $( if v == $val { return Ok(Self::$var); } )+
                Err(bad($field, v))
            }
        }
    };
}

int_enum! {
    /// Kind of pile (`CELL_*`; the XML element name).
    CellKind, "type", {
        /// `<cell>`: a free cell.
        Cell = CELL_CELL,
        /// `<foundation>`
        Foundation = CELL_FOUNDATION,
        /// `<tableau>`
        Tableau = CELL_TABLEAU,
        /// `<reserve>`
        Reserve = CELL_RESERVE,
        /// `<stock>`
        Stock = CELL_STOCK,
        /// `<waste>`
        Waste = CELL_WASTE,
    }
}

int_enum! {
    /// Direction in which the cards of a pile fan out (`dir`).
    Direction, "dir", {
        /// Cards are stacked; only the top card is visible.
        None = DIR_NO,
        /// Fan downward.
        Down = DIR_DOWN,
        /// Fan to the right.
        Right = DIR_RIGHT,
        /// Fan upward.
        Up = DIR_UP,
        /// Fan to the left.
        Left = DIR_LEFT,
    }
}

int_enum! {
    /// How the starting cards are spread over the cells of a batch (`shape`).
    Shape, "shape", {
        /// Equal counts; the extra cards go to the leftmost cells.
        Left = SHAPE_LEFT,
        /// Equal counts; the extra cards go to the rightmost cells.
        Right = SHAPE_RIGHT,
        /// Equal counts; the extra cards go to the middle cells.
        Center = SHAPE_CENTER,
        /// One more card per cell.
        Increasing = SHAPE_INCR,
        /// One card fewer per cell.
        Decreasing = SHAPE_DECR,
        /// Two more cards per cell.
        Increasing2 = SHAPE_INCR2,
        /// Two cards fewer per cell.
        Decreasing2 = SHAPE_DECR2,
        /// The first cell may have fewer cards.
        First = SHAPE_FIRST,
        /// The last cell may have fewer cards.
        Last = SHAPE_LAST,
        /// Pyramid layout: overlapping rows, each card blocked by two.
        Pyramid = SHAPE_PYRAMID,
        /// Braid layout: alternating rows of 1 and 2 cards.
        Braid = SHAPE_BRAID,
        /// Even rows shifted half a card to the right, overlapping.
        Bind = SHAPE_BIND,
        /// Extra cards at both sides.
        Side = SHAPE_SIDE,
    }
}

int_enum! {
    /// Whether the cards are shuffled on redeal (`shuffle`).
    Shuffle, "shuffle", {
        /// No shuffle.
        No = SHUFFLE_NO,
        /// `shuffle="rand"`.
        Random = SHUFFLE_RAND,
    }
}

int_enum! {
    /// What may be placed on a face-down card (`onhid`).
    OnHidden, "onhid", {
        /// Default: the card is turned automatically.
        Auto = ONHID_AUTO,
        /// Default for stock: blocked.
        Blocked = ONHID_BLOCKED,
        /// `onhid="any"`.
        Any = ONHID_ANY,
        /// `onhid="k"`: only a king.
        KingOnly = ONHID_K,
    }
}

int_enum! {
    /// Colour/suit restriction on the first card (`CLR_*`).
    ColorRule, "color rule", {
        /// `anycolor`
        Any = 0,
        /// `heart` / `h`
        Hearts = CLR_HEART,
        /// `diamond` / `d`
        Diamonds = CLR_DIAMOND,
        /// `club` / `c`
        Clubs = CLR_CLUB,
        /// `spade` / `s`
        Spades = CLR_SPADE,
        /// `red`
        Red = CLR_RED,
        /// `black`
        Black = CLR_BLACK,
        /// `hdcs`: hearts, diamonds, clubs, spades in turn for a batch.
        HeartsDiamondsClubsSpades = CLR_HDCS,
        /// `hsdc`: hearts, spades, diamonds, clubs in turn.
        HeartsSpadesDiamondsClubs = CLR_HSDC,
        /// `cdhs`: clubs, diamonds, hearts, spades in turn.
        ClubsDiamondsHeartsSpades = CLR_CDHS,
    }
}

int_enum! {
    /// Suit relation between consecutive cards (`SUIT_*`).
    SuitRule, "suit rule", {
        /// `anysuit`
        Any = 0,
        /// `suit`
        Same = SUIT_SAME,
        /// `diffsuit`
        Different = SUIT_DIFF,
        /// `color`
        SameColor = SUIT_SAMECOLOR,
        /// `alter`
        AlternatingColor = SUIT_DIFFCOLOR,
    }
}

int_enum! {
    /// Rank relation between consecutive cards (`SEQ_*`).
    SeqRule, "sequence rule", {
        /// `anyseq`
        Any = 0,
        /// `noseq`: no building.
        NoBuilding = SEQ_NO,
        /// `down`
        Down = SEQ_DOWN,
        /// `up`
        Up = SEQ_UP,
        /// `updown`
        UpOrDown = SEQ_UPDOWN,
        /// `down2`: descending odd/even.
        Down2 = SEQ_DOWN2,
        /// `up2`: ascending odd/even.
        Up2 = SEQ_UP2,
        /// `updown2`
        UpOrDown2 = SEQ_UPDOWN2,
        /// `rank`: same rank.
        SameRank = SEQ_RANK,
        /// `updownequ`: up, down or same.
        UpDownOrSame = SEQ_UPDOWNRANK,
        /// `osmosis`: previous pile has a card of the same rank.
        Osmosis = SEQ_OSMOSIS,
        /// `synch`: previous pile is fully completed.
        Synch = SEQ_SYNCH,
        /// `higher`
        Higher = SEQ_HIGHER,
        /// `lower`
        Lower = SEQ_LOWER,
        /// `upequ`: up or same.
        UpOrSame = SEQ_UPRANK,
        /// `downequ`: down or same.
        DownOrSame = SEQ_DOWNRANK,
    }
}

int_enum! {
    /// Which groups of cards may be moved at once (`GROUP_*`).
    GroupRule, "group rule", {
        /// `group`: yes (the C++ value 0).
        Allowed = 0,
        /// `nogroup`
        Never = GROUP_NO,
        /// `noempty`: not all cards of the pile.
        NotAll = GROUP_NOEMPTY,
        /// `anygroup`: any sequence.
        AnySequence = GROUP_ANYSEQ,
        /// `all`: all 13 cards.
        All13 = GROUP_ALL,
        /// `fillempty`: only to an empty cell.
        ToEmptyCell = GROUP_TOEMPTY,
        /// `anygroupfreecell`: any sequence when free cells allow.
        AnySequenceByFreeCells = GROUP_ANYFREECELLSEQ,
        /// `pilegroup`: the entire pile regardless of sequence.
        WholePile = GROUP_PILE,
    }
}

/// Rank restriction on the first card of a pile (`RANK_*`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum RankRule {
    /// `anyrank`.
    #[default]
    Any,
    /// A specific rank, 1 (ace) to 13 (king).
    Rank(u8),
    /// `no`: the pile cannot be filled.
    NoFill,
    /// `rand`: random base rank chosen at the start of a game.
    RandomBase,
    /// `rand+1`: random base plus one.
    RandomBasePlus1,
    /// `base`: same base as the other cells with this rule.
    SameBase,
    /// `king4`: first all kings, then any card.
    KingsFirst,
    /// `ak`: ace or king.
    AceOrKing,
}

impl RankRule {
    /// The integer the C++ program stores (bits 0-7 of a rule).
    pub const fn to_legacy(self) -> i32 {
        match self {
            Self::Any => 0,
            Self::Rank(r) => r as i32,
            Self::NoFill => RANK_NO,
            Self::RandomBase => RANK_RANDOM,
            Self::RandomBasePlus1 => RANK_RANDOMPLUS1,
            Self::SameBase => RANK_SAMEBASE,
            Self::KingsFirst => RANK_KING4,
            Self::AceOrKing => RANK_AK,
        }
    }
    /// Inverse of [`Self::to_legacy`].
    pub fn from_legacy(v: i32) -> Result<Self, LegacyError> {
        Ok(match v {
            0 => Self::Any,
            1..=13 => Self::Rank(v as u8),
            RANK_NO => Self::NoFill,
            RANK_RANDOM => Self::RandomBase,
            RANK_RANDOMPLUS1 => Self::RandomBasePlus1,
            RANK_SAMEBASE => Self::SameBase,
            RANK_KING4 => Self::KingsFirst,
            RANK_AK => Self::AceOrKing,
            _ => return Err(bad("rank rule", v)),
        })
    }
}

/// The set of source pile kinds a rule applies to (the "move only from"
/// words `stock`, `reserve`, `tableau`, `waste`, `foundation`, `cell`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct SourceSet {
    /// `cell`
    pub cell: bool,
    /// `foundation`
    pub foundation: bool,
    /// `tableau`
    pub tableau: bool,
    /// `reserve`
    pub reserve: bool,
    /// `stock`
    pub stock: bool,
    /// `waste`
    pub waste: bool,
}

impl SourceSet {
    /// Whether no kind is selected (the rule has no source restriction).
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
    /// Whether the kind is in the set.
    pub fn contains(&self, kind: CellKind) -> bool {
        match kind {
            CellKind::Cell => self.cell,
            CellKind::Foundation => self.foundation,
            CellKind::Tableau => self.tableau,
            CellKind::Reserve => self.reserve,
            CellKind::Stock => self.stock,
            CellKind::Waste => self.waste,
        }
    }
    /// Bits 25-30 of a rule.
    pub const fn to_legacy(self) -> i32 {
        ((self.cell as i32) << (CELL_CELL as u32 + DEST_ROT))
            | ((self.foundation as i32) << (CELL_FOUNDATION as u32 + DEST_ROT))
            | ((self.tableau as i32) << (CELL_TABLEAU as u32 + DEST_ROT))
            | ((self.reserve as i32) << (CELL_RESERVE as u32 + DEST_ROT))
            | ((self.stock as i32) << (CELL_STOCK as u32 + DEST_ROT))
            | ((self.waste as i32) << (CELL_WASTE as u32 + DEST_ROT))
    }
    /// Inverse of [`Self::to_legacy`]; `v` must only have bits 25-30 set.
    pub fn from_legacy(v: i32) -> Result<Self, LegacyError> {
        if v & !DEST_MASK != 0 {
            return Err(bad("source set", v));
        }
        let bit = |k: i32| v & (1 << (k as u32 + DEST_ROT)) != 0;
        Ok(Self {
            cell: bit(CELL_CELL),
            foundation: bit(CELL_FOUNDATION),
            tableau: bit(CELL_TABLEAU),
            reserve: bit(CELL_RESERVE),
            stock: bit(CELL_STOCK),
            waste: bit(CELL_WASTE),
        })
    }
}

/// One bit-packed rule (`inRule`, `outRule`, `sameRule`, `prevRule`,
/// `startRule`) as typed fields. The default value is the all-zero rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Rule {
    /// Restriction on the first card of an empty pile.
    pub rank: RankRule,
    /// Colour restriction on the first card.
    pub color: ColorRule,
    /// Suit relation of consecutive cards.
    pub suit: SuitRule,
    /// Rank relation of consecutive cards.
    pub sequence: SeqRule,
    /// `cont`: the sequence wraps around (king to ace).
    pub continual: bool,
    /// Moving of groups of cards.
    pub group: GroupRule,
    /// Restrict to cards coming from these kinds of pile.
    pub only_from: SourceSet,
}

#[allow(clippy::derivable_impls)]
impl Default for ColorRule {
    fn default() -> Self {
        Self::Any
    }
}
#[allow(clippy::derivable_impls)]
impl Default for SuitRule {
    fn default() -> Self {
        Self::Any
    }
}
#[allow(clippy::derivable_impls)]
impl Default for SeqRule {
    fn default() -> Self {
        Self::Any
    }
}
#[allow(clippy::derivable_impls)]
impl Default for GroupRule {
    fn default() -> Self {
        Self::Allowed
    }
}

impl Rule {
    /// The packed integer exactly as the C++ program stores it.
    pub const fn to_legacy(self) -> i32 {
        (self.rank.to_legacy() << RANK_ROT)
            | (self.color.to_legacy() << CLR_ROT)
            | (self.suit.to_legacy() << SUIT_ROT)
            | (self.sequence.to_legacy() << SEQ_ROT)
            | ((self.continual as i32) << CONT_ROT)
            | (self.group.to_legacy() << GROUP_ROT)
            | self.only_from.to_legacy()
    }

    /// Unpack an integer; fails when any field holds a value the C++ parser
    /// cannot produce or when unused bits are set.
    pub fn from_legacy(v: i32) -> Result<Self, LegacyError> {
        let used = RANK_MASK | CLR_MASK | SUIT_MASK | SEQ1_MASK | GROUP_MASK | DEST_MASK;
        if v & !used != 0 {
            return Err(bad("rule", v));
        }
        Ok(Self {
            rank: RankRule::from_legacy((v & RANK_MASK) >> RANK_ROT)?,
            color: ColorRule::from_legacy((v & CLR_MASK) >> CLR_ROT)?,
            suit: SuitRule::from_legacy((v & SUIT_MASK) >> SUIT_ROT)?,
            sequence: SeqRule::from_legacy((v & SEQ_MASK) >> SEQ_ROT)?,
            continual: v & CONT_MASK != 0,
            group: GroupRule::from_legacy((v & GROUP_MASK) >> GROUP_ROT)?,
            only_from: SourceSet::from_legacy(v & DEST_MASK)?,
        })
    }
}

/// Face-down style of a pile (`hide`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Hide {
    /// A number: positive = that many cards face down at the bottom of the
    /// pile, negative = only that many face up at the top, 0 = none hidden.
    Count(i32),
    /// `all`
    All,
    /// `odd`
    Odd,
    /// `even`
    Even,
}

impl Hide {
    /// The raw `hideStyle`.
    pub const fn to_legacy(self) -> i32 {
        match self {
            Self::Count(n) => n,
            Self::All => HIDE_ALL,
            Self::Odd => HIDE_ODD,
            Self::Even => HIDE_EVEN,
        }
    }
    /// Inverse of [`Self::to_legacy`] (infallible).
    pub const fn from_legacy(v: i32) -> Self {
        match v {
            HIDE_ALL => Self::All,
            HIDE_ODD => Self::Odd,
            HIDE_EVEN => Self::Even,
            n => Self::Count(n),
        }
    }
}

/// How cards are dealt when the pile is used (`deal`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Deal {
    /// Number of cards dealt per click on a stock.
    Count(i32),
    /// `fill`: cards are moved automatically to free cells.
    Fill,
    /// `gaps`: redeal so there is a gap after each finished sequence.
    Gaps,
    /// `bottomtotop`: bottom card goes to the top of every pile.
    BottomToTop,
    /// `max`: deal until piles are full.
    Max,
    /// `start`: a suitable card is placed here during the initial deal.
    Start,
    /// `start_col`: like `start`, but only from the same column.
    StartColumn,
    /// `start1`: like `start`, at most one card.
    StartOne,
}

impl Deal {
    /// The raw `deal`.
    pub const fn to_legacy(self) -> i32 {
        match self {
            Self::Count(n) => n,
            Self::Fill => DEAL_FILL,
            Self::Gaps => DEAL_GAPS,
            Self::BottomToTop => DEAL_BOTTOMTOTOP,
            Self::Max => DEAL_MAX,
            Self::Start => DEAL_START,
            Self::StartColumn => DEAL_START_COL,
            Self::StartOne => DEAL_START1,
        }
    }
    /// Inverse of [`Self::to_legacy`] (infallible).
    pub const fn from_legacy(v: i32) -> Self {
        match v {
            DEAL_FILL => Self::Fill,
            DEAL_GAPS => Self::Gaps,
            DEAL_BOTTOMTOTOP => Self::BottomToTop,
            DEAL_MAX => Self::Max,
            DEAL_START => Self::Start,
            DEAL_START_COL => Self::StartColumn,
            DEAL_START1 => Self::StartOne,
            n => Self::Count(n),
        }
    }
}

/// How often the cards may be redealt (`redeal`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Redeal {
    /// A fixed number of redeals (0 = none).
    Count(i32),
    /// `inf`.
    Unlimited,
}

impl Redeal {
    /// The raw `redeal`.
    pub const fn to_legacy(self) -> i32 {
        match self {
            Self::Count(n) => n,
            Self::Unlimited => REDEAL_INF,
        }
    }
    /// Inverse of [`Self::to_legacy`] (infallible).
    pub const fn from_legacy(v: i32) -> Self {
        if v == REDEAL_INF {
            Self::Unlimited
        } else {
            Self::Count(v)
        }
    }
}

/// Number of cards dealt to a pile at the start (`count`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StartCount {
    /// An explicit number (in an expanded cell: the number actually dealt).
    Count(i32),
    /// All cards not dealt elsewhere (the C++ value `0x7fff`, default for
    /// tableau and stock).
    Rest,
}

impl StartCount {
    /// The raw `startCount`.
    pub const fn to_legacy(self) -> i32 {
        match self {
            Self::Count(n) => n,
            Self::Rest => START_ALL,
        }
    }
    /// Inverse of [`Self::to_legacy`] (infallible).
    pub const fn from_legacy(v: i32) -> Self {
        if v == START_ALL {
            Self::Rest
        } else {
            Self::Count(v)
        }
    }
}

/// A cell that blocks this one (`under`, `under2`, `blockedBy[]`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BlockedBy {
    /// Not blocked.
    Nothing,
    /// Blocked while the cell at this relative index (`this + offset`) has
    /// cards. In an expanded cell this is the resolved value.
    Offset(i32),
    /// `next`: the first cell of the next batch (resolved on expansion).
    NextBatch,
    /// `next+1`: the second cell of the next batch (resolved on expansion).
    NextBatchPlus1,
    /// `waste` (resolved on expansion).
    Waste,
}

impl BlockedBy {
    /// The raw `blockedBy[k]`.
    pub const fn to_legacy(self) -> i32 {
        match self {
            Self::Nothing => 0,
            Self::Offset(n) => n,
            Self::NextBatch => UNDER_NEXT,
            Self::NextBatchPlus1 => UNDER_NEXT1,
            Self::Waste => UNDER_WASTE,
        }
    }
    /// Inverse of [`Self::to_legacy`] (infallible).
    pub const fn from_legacy(v: i32) -> Self {
        match v {
            0 => Self::Nothing,
            UNDER_NEXT => Self::NextBatch,
            UNDER_NEXT1 => Self::NextBatchPlus1,
            UNDER_WASTE => Self::Waste,
            n => Self::Offset(n),
        }
    }
}

/// Which cell is the "previous" cell used by `prev` rules (`prev`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PrevCell {
    /// A cell index: non-negative = absolute, negative = relative to this
    /// cell.
    Index(i32),
    /// The nearest cell to the left on the same row.
    Left,
    /// The nearest cell to the right on the same row.
    Right,
    /// The nearest cell above in the same column.
    Up,
    /// The nearest cell below in the same column.
    Down,
}

impl PrevCell {
    /// The raw `prevDir`.
    pub const fn to_legacy(self) -> i32 {
        match self {
            Self::Index(n) => n,
            Self::Left => PREV_LEFT,
            Self::Right => PREV_RIGHT,
            Self::Up => PREV_UP,
            Self::Down => PREV_DOWN,
        }
    }
    /// Inverse of [`Self::to_legacy`] (infallible).
    pub const fn from_legacy(v: i32) -> Self {
        match v {
            PREV_LEFT => Self::Left,
            PREV_RIGHT => Self::Right,
            PREV_UP => Self::Up,
            PREV_DOWN => Self::Down,
            n => Self::Index(n),
        }
    }
}

/// Autoplay mode of a cell (`autoplay`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Autoplay {
    /// `0`: never.
    Never,
    /// `1`: follow the user's setting (default).
    UserSetting,
    /// `base`: the last card can only leave when no other cell can take it.
    Base,
    /// Any other integer the C++ parser accepts (behaves like enabled).
    Other(i32),
}

impl Autoplay {
    /// The raw `autoplay`.
    pub const fn to_legacy(self) -> i32 {
        match self {
            Self::Never => AUTO_NO,
            Self::UserSetting => AUTO_YES,
            Self::Base => AUTO_BASE,
            Self::Other(n) => n,
        }
    }
    /// Inverse of [`Self::to_legacy`] (infallible).
    pub const fn from_legacy(v: i32) -> Self {
        match v {
            AUTO_NO => Self::Never,
            AUTO_YES => Self::UserSetting,
            AUTO_BASE => Self::Base,
            n => Self::Other(n),
        }
    }
}

/// Condition for removing pairs of cards (`pair` attribute of `<game>`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Pair {
    /// No pairing (0).
    None,
    /// Both cards' ranks add up to this number.
    SumTo(i32),
    /// `suit`: same suit.
    SameSuit,
    /// `rank`: same rank.
    SameRank,
    /// `rankcolor`: same colour and rank.
    SameRankAndColor,
}

impl Pair {
    /// The raw `pair`.
    pub const fn to_legacy(self) -> i32 {
        match self {
            Self::None => 0,
            Self::SumTo(n) => n,
            Self::SameSuit => PAIR_SUIT,
            Self::SameRank => PAIR_RANK,
            Self::SameRankAndColor => PAIR_RANKCOLOR,
        }
    }
    /// Inverse of [`Self::to_legacy`] (infallible).
    pub const fn from_legacy(v: i32) -> Self {
        match v {
            0 => Self::None,
            PAIR_SUIT => Self::SameSuit,
            PAIR_RANK => Self::SameRank,
            PAIR_RANKCOLOR => Self::SameRankAndColor,
            n => Self::SumTo(n),
        }
    }
}

/// The suits used by a game (`suit` attribute).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SuitSet {
    /// Hearts (bit 0 of the legacy mask).
    pub hearts: bool,
    /// Diamonds (bit 1).
    pub diamonds: bool,
    /// Clubs (bit 2).
    pub clubs: bool,
    /// Spades (bit 3).
    pub spades: bool,
}

impl SuitSet {
    /// All four suits (the default).
    pub const ALL: SuitSet = SuitSet {
        hearts: true,
        diamonds: true,
        clubs: true,
        spades: true,
    };
    /// Number of suits.
    pub fn count(&self) -> u32 {
        self.hearts as u32 + self.diamonds as u32 + self.clubs as u32 + self.spades as u32
    }
    /// The raw `suit` mask.
    pub const fn to_legacy(self) -> i32 {
        self.hearts as i32
            | (self.diamonds as i32) << 1
            | (self.clubs as i32) << 2
            | (self.spades as i32) << 3
    }
    /// Inverse of [`Self::to_legacy`]; only bits 0-3 may be set.
    pub fn from_legacy(v: i32) -> Result<Self, LegacyError> {
        if !(0..=0xf).contains(&v) {
            return Err(bad("suit mask", v));
        }
        Ok(Self {
            hearts: v & 1 != 0,
            diamonds: v & 2 != 0,
            clubs: v & 4 != 0,
            spades: v & 8 != 0,
        })
    }
}

/// The ranks used by a game (`rank` attribute): bit 0 = ace .. bit 12 = king.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RankSet(pub u16);

impl RankSet {
    /// All thirteen ranks (the default).
    pub const ALL: RankSet = RankSet(0x1fff);
    /// Whether rank `r` (1 = ace .. 13 = king) is in the game.
    pub fn contains(&self, r: u8) -> bool {
        (1..=13).contains(&r) && self.0 & (1 << (r - 1)) != 0
    }
    /// Number of ranks.
    pub fn count(&self) -> u32 {
        self.0.count_ones()
    }
    /// The raw `rank` mask.
    pub const fn to_legacy(self) -> i32 {
        self.0 as i32
    }
    /// Inverse of [`Self::to_legacy`]; only bits 0-12 may be set.
    pub fn from_legacy(v: i32) -> Result<Self, LegacyError> {
        if !(0..=0x1fff).contains(&v) {
            return Err(bad("rank mask", v));
        }
        Ok(Self(v as u16))
    }
}

/// One pile as the engine sees it: every attribute of the C++ `Tcell0`.
///
/// For a cell inside [`GameDef::cells`] (via [`CellSpec`]) this is the
/// template as written in XML; for a cell returned by [`GameDef::expand`] the
/// position, `start_count`, `blocked_by`, colours etc. are resolved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CellDef {
    /// Kind of pile.
    pub kind: CellKind,
    /// Left position, in 1/1000 of the board width.
    pub x: i32,
    /// Top position, in 1/1000 of the board height.
    pub y: i32,
    /// Fan direction.
    pub direction: Direction,
    /// Spacing between fanned cards.
    pub spacing: i32,
    /// Number of cards automatically moved out to free cells (`fill`).
    pub fill: i32,
    /// Which cards are face down.
    pub hide: Hide,
    /// Dealing behaviour.
    pub deal: Deal,
    /// Number of redeals allowed.
    pub redeal: Redeal,
    /// Shuffle on redeal.
    pub shuffle: Shuffle,
    /// Runtime redeal counter (always 0 when loaded).
    pub redeal_count: i32,
    /// Cards dealt here at the start.
    pub start_count: StartCount,
    /// Distribution of cards over a batch.
    pub shape: Shape,
    /// Maximum cards in the pile (255 = unlimited).
    pub max_count: i32,
    /// Maximum visible cards (255 = all).
    pub max_show: i32,
    /// Cells that block this one (`under`/`under2`; index 0 is `under2`,
    /// index 1 is `under`, as in C++).
    pub blocked_by: [BlockedBy; 2],
    /// The cell used as "previous" by `prev` rules.
    pub prev: PrevCell,
    /// Autoplay mode.
    pub autoplay: Autoplay,
    /// What may go on a hidden card.
    pub on_hidden: OnHidden,
    /// Rule for moving cards into this cell (the element text).
    pub in_rule: Rule,
    /// Rule for moving cards out (`<out>`).
    pub out_rule: Rule,
    /// Rule for moving between cells of the same kind (`<same>`).
    pub same_rule: Rule,
    /// Rule about the previous cell (`<prev>`).
    pub prev_rule: Rule,
    /// Rule for the initial deal (`<init>`).
    pub start_rule: Rule,
}

impl CellDef {
    /// The default attributes of a cell of the given kind
    /// (`TcellElem::TcellElem`).
    pub fn default_for(kind: CellKind) -> Self {
        CellSpec::default_for(kind).cell
    }

    /// The raw integers the C++ program stores in `Tcell0`.
    pub fn to_legacy(&self) -> LegacyCell {
        LegacyCell {
            kind: self.kind.to_legacy(),
            x: self.x,
            y: self.y,
            dir: self.direction.to_legacy(),
            spacing: self.spacing,
            fill: self.fill,
            hide_style: self.hide.to_legacy(),
            deal: self.deal.to_legacy(),
            redeal: self.redeal.to_legacy(),
            shuffle: self.shuffle.to_legacy(),
            redeal_count: self.redeal_count,
            start_count: self.start_count.to_legacy(),
            shape: self.shape.to_legacy(),
            max_count: self.max_count,
            max_show: self.max_show,
            blocked_by: [
                self.blocked_by[0].to_legacy(),
                self.blocked_by[1].to_legacy(),
            ],
            prev_dir: self.prev.to_legacy(),
            autoplay: self.autoplay.to_legacy(),
            onhid: self.on_hidden.to_legacy(),
            in_rule: self.in_rule.to_legacy(),
            out_rule: self.out_rule.to_legacy(),
            same_rule: self.same_rule.to_legacy(),
            prev_rule: self.prev_rule.to_legacy(),
            start_rule: self.start_rule.to_legacy(),
        }
    }

    /// Inverse of [`CellDef::to_legacy`].
    pub fn from_legacy(l: &LegacyCell) -> Result<Self, LegacyError> {
        Ok(Self {
            kind: CellKind::from_legacy(l.kind)?,
            x: l.x,
            y: l.y,
            direction: Direction::from_legacy(l.dir)?,
            spacing: l.spacing,
            fill: l.fill,
            hide: Hide::from_legacy(l.hide_style),
            deal: Deal::from_legacy(l.deal),
            redeal: Redeal::from_legacy(l.redeal),
            shuffle: Shuffle::from_legacy(l.shuffle)?,
            redeal_count: l.redeal_count,
            start_count: StartCount::from_legacy(l.start_count),
            shape: Shape::from_legacy(l.shape)?,
            max_count: l.max_count,
            max_show: l.max_show,
            blocked_by: [
                BlockedBy::from_legacy(l.blocked_by[0]),
                BlockedBy::from_legacy(l.blocked_by[1]),
            ],
            prev: PrevCell::from_legacy(l.prev_dir),
            autoplay: Autoplay::from_legacy(l.autoplay),
            on_hidden: OnHidden::from_legacy(l.onhid)?,
            in_rule: Rule::from_legacy(l.in_rule)?,
            out_rule: Rule::from_legacy(l.out_rule)?,
            same_rule: Rule::from_legacy(l.same_rule)?,
            prev_rule: Rule::from_legacy(l.prev_rule)?,
            start_rule: Rule::from_legacy(l.start_rule)?,
        })
    }
}

/// A cell element of a `<game>`: a [`CellDef`] template plus the layout
/// attributes that `newGame` uses to expand it into `repeat` cells.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CellSpec {
    /// The template cell.
    pub cell: CellDef,
    /// `w`: width of the area the batch spreads over (clamped to the board).
    pub width: i32,
    /// `h`: height of the area the batch spreads over (clamped to the board).
    pub height: i32,
    /// `repeat`: number of cells in the batch (after `lines` adjustment).
    pub repeat: i32,
    /// `lines`: number of rows the batch is spread over.
    pub lines: i32,
}

impl CellSpec {
    /// Defaults for a cell element of this kind.
    pub fn default_for(kind: CellKind) -> Self {
        Self::from_legacy(&LegacyCellElem::new(kind.to_legacy()))
            .expect("constructor defaults are always representable")
    }

    /// Raw `TcellElem` values.
    pub fn to_legacy(&self) -> LegacyCellElem {
        LegacyCellElem {
            cell: self.cell.to_legacy(),
            w: self.width,
            h: self.height,
            repeat: self.repeat,
            lines: self.lines,
        }
    }

    /// Inverse of [`CellSpec::to_legacy`].
    pub fn from_legacy(l: &LegacyCellElem) -> Result<Self, LegacyError> {
        Ok(Self {
            cell: CellDef::from_legacy(&l.cell)?,
            width: l.w,
            height: l.h,
            repeat: l.repeat,
            lines: l.lines,
        })
    }
}

/// A complete game definition (one `<game>` element, after `Tgame::check`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameDef {
    /// Name shown in the game list (`name`; `"Unknown"` if absent).
    pub name: String,
    /// Pairing condition (`pair`).
    pub pair: Pair,
    /// Number of decks (`decks`).
    pub decks: i32,
    /// Suits in play (`suit`).
    pub suits: SuitSet,
    /// Ranks in play (`rank`).
    pub ranks: RankSet,
    /// Game-wide autoplay switch (`autoplay`; 0 forbids it).
    pub autoplay: i32,
    /// Cell elements in document order.
    pub cells: Vec<CellSpec>,
}

/// Values `Tgame::check` computes from a game's cells.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GameStats {
    /// `cards`: total number of cards (`decks * ranks * suits`).
    pub cards: i32,
    /// `stocks`: number of stock piles.
    pub stocks: i32,
    /// `ruleSeq`: the sequence rule shown in the rules summary.
    pub rule_seq: i32,
    /// `ruleSuit`: the suit rule shown in the rules summary.
    pub rule_suit: i32,
    /// `ruleGroup`: the group rule shown in the rules summary.
    pub rule_group: i32,
}

impl GameDef {
    /// The raw `Tgame` values, including those computed by `check`.
    pub fn to_legacy(&self) -> LegacyGame {
        let mut g = LegacyGame {
            name: self.name.clone(),
            pair: self.pair.to_legacy(),
            decks: self.decks,
            suit: self.suits.to_legacy(),
            rank: self.ranks.to_legacy(),
            autoplay: self.autoplay,
            cells: self.cells.iter().map(CellSpec::to_legacy).collect(),
            cards: 0,
            stocks: 0,
            rule_seq: 0,
            rule_suit: 0,
            rule_group: 0,
        };
        g.derive();
        g
    }

    /// Inverse of [`GameDef::to_legacy`] (the computed fields are ignored;
    /// they are recomputed on demand). The cells are taken as they are, i.e.
    /// they must already be in post-`check` state.
    pub fn from_legacy(g: &LegacyGame) -> Result<Self, LegacyError> {
        Ok(Self {
            name: g.name.clone(),
            pair: Pair::from_legacy(g.pair),
            decks: g.decks,
            suits: SuitSet::from_legacy(g.suit)?,
            ranks: RankSet::from_legacy(g.rank)?,
            autoplay: g.autoplay,
            cells: g
                .cells
                .iter()
                .map(CellSpec::from_legacy)
                .collect::<Result<_, _>>()?,
        })
    }

    /// The values `Tgame::check` derives from the cells.
    pub fn stats(&self) -> GameStats {
        let g = self.to_legacy();
        GameStats {
            cards: g.cards,
            stocks: g.stocks,
            rule_seq: g.rule_seq,
            rule_suit: g.rule_suit,
            rule_group: g.rule_group,
        }
    }

    /// Total number of cards in play.
    pub fn card_count(&self) -> i32 {
        self.stats().cards
    }

    /// The expanded per-cell list the engine plays with: the deterministic
    /// part of C++ `Tboard::newGame(Tgame*)` (see the `expand` module docs).
    pub fn expand(&self) -> Vec<CellDef> {
        self.to_legacy()
            .expand()
            .iter()
            .map(|c| CellDef::from_legacy(c).expect("expansion only produces representable cells"))
            .collect()
    }

    /// Compare [`GameDef::expand`] against cells dumped from the C++ program;
    /// returns one message per difference (empty = identical). Intended for
    /// the golden-dump tests.
    pub fn diff_expanded(&self, expected: &[LegacyCell]) -> Vec<String> {
        let got = self.to_legacy().expand();
        let mut out = Vec::new();
        if got.len() != expected.len() {
            out.push(format!("cell count: {} != {}", got.len(), expected.len()));
        }
        for (i, (g, e)) in got.iter().zip(expected).enumerate() {
            out.extend(g.diff(e).into_iter().map(|d| format!("cell {i}: {d}")));
        }
        out
    }

    /// The `prevInd` of each cell of [`GameDef::expand`] (`-1` = none).
    pub fn previous_cell_indices(&self) -> Vec<i32> {
        previous_cell_indices(&self.to_legacy().expand())
    }
}
