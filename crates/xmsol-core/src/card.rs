//! Cards, as the original program stores them: one byte `rank | suit << 4`.

use std::fmt;

/// `enum { HEART, DIAMOND, CLUB, SPADE }` of the original.
pub const HEART: i32 = 0;
/// Diamonds (red).
pub const DIAMOND: i32 = 1;
/// Clubs (black).
pub const CLUB: i32 = 2;
/// Spades (black).
pub const SPADE: i32 = 3;

/// `CARD_SUIT_MASK`.
pub const CARD_SUIT_MASK: u8 = 0x30;
/// `CARD_RANK_MASK`.
pub const CARD_RANK_MASK: u8 = 0x0f;
/// `CARD_COLOR`: `suit & CARD_COLOR` is 0 for red suits and 2 for black ones.
pub const CARD_COLOR: i32 = 2;

/// A playing card (`Tcard`): rank 1..=13 in the low 4 bits, suit in bits 4-5.
///
/// The deck number is not part of the byte. The byte is kept raw (also bit
/// patterns the original can produce through `MAKECARD(rank, j)` with `j > 3`
/// when dealing the first card of a foundation) so that dumps compare equal.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Card(pub u8);

impl Card {
    /// `MAKECARD(rank, suit)`.
    pub const fn new(rank: i32, suit: i32) -> Card {
        Card((rank | (suit << 4)) as u8)
    }

    /// `MAKECARD_START(d)`: card number `d` of the (multi-)deck deal order.
    pub const fn from_deal_index(d: i32) -> Card {
        Card::new(d % 13 + 1, (d / 13) % 4)
    }

    /// `CARD_RANK`: 1 (ace) ..= 13 (king).
    pub const fn rank(self) -> i32 {
        (self.0 & CARD_RANK_MASK) as i32
    }

    /// `CARD_SUIT`: [`HEART`], [`DIAMOND`], [`CLUB`] or [`SPADE`].
    pub const fn suit(self) -> i32 {
        ((self.0 & CARD_SUIT_MASK) >> 4) as i32
    }

    /// `suit & CARD_COLOR`: 0 red, 2 black.
    pub const fn color(self) -> i32 {
        self.suit() & CARD_COLOR
    }

    /// True for hearts and diamonds.
    pub const fn is_red(self) -> bool {
        self.color() == 0
    }
}

impl fmt::Debug for Card {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

impl fmt::Display for Card {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        const RANKS: [&str; 14] = [
            "?", "A", "2", "3", "4", "5", "6", "7", "8", "9", "10", "J", "Q", "K",
        ];
        let r = self.rank() as usize;
        let rank = RANKS.get(r).copied().unwrap_or("?");
        let suit = ['H', 'D', 'C', 'S'][self.suit() as usize];
        write!(f, "{rank}{suit}")
    }
}
