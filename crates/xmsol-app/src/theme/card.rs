//! Minimal card identity used by the theme layer.

use serde::{Deserialize, Serialize};

/// Card suit. Discriminants match the C++ encoding (`HEART, DIAMOND, CLUB, SPADE`),
/// which is also the row order of the classic card sheets.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Suit {
    Heart = 0,
    Diamond = 1,
    Club = 2,
    Spade = 3,
}

impl Suit {
    pub const ALL: [Suit; 4] = [Suit::Heart, Suit::Diamond, Suit::Club, Suit::Spade];

    /// Suit from the C++ value (`0..=3`); higher bits are ignored.
    pub fn from_index(i: u8) -> Suit {
        Self::ALL[(i & 3) as usize]
    }

    pub fn is_red(self) -> bool {
        matches!(self, Suit::Heart | Suit::Diamond)
    }
}

/// A face-up card: `rank` is `1..=13` (Ace..King).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct CardFace {
    pub rank: u8,
    pub suit: Suit,
}

impl CardFace {
    pub fn new(rank: u8, suit: Suit) -> Self {
        debug_assert!((1..=13).contains(&rank), "rank out of range: {rank}");
        CardFace { rank, suit }
    }

    /// Decode the C++ `Tcard` byte: rank = low 4 bits, suit = bits 4-5
    /// (`HEART=0, DIAMOND=1, CLUB=2, SPADE=3`). Returns `None` for rank 0
    /// (the C++ "card back" value) or ranks above 13.
    pub fn from_byte(b: u8) -> Option<CardFace> {
        let rank = b & 0x0f;
        if (1..=13).contains(&rank) {
            Some(CardFace {
                rank,
                suit: Suit::from_index((b >> 4) & 3),
            })
        } else {
            None
        }
    }

    /// Inverse of [`CardFace::from_byte`].
    pub fn to_byte(self) -> u8 {
        self.rank | ((self.suit as u8) << 4)
    }

    /// Short rank label: `A 2 .. 10 J Q K`.
    pub fn rank_label(self) -> &'static str {
        rank_label(self.rank)
    }
}

pub fn rank_label(rank: u8) -> &'static str {
    const L: [&str; 13] = [
        "A", "2", "3", "4", "5", "6", "7", "8", "9", "10", "J", "Q", "K",
    ];
    L[(rank.clamp(1, 13) - 1) as usize]
}

/// What an empty pile placeholder should look like. Mirrors the C++ cell strip:
/// rank-restricted cells, free cells, blocked cells and the redeal button.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CellKind {
    /// Unrestricted empty pile.
    Empty,
    /// Pile restricted to one rank (`1..=13`).
    Rank(u8),
    /// Foundation hint for a suit. Image sets have no per-suit art (the C++ strip is
    /// rank-based), so they draw the plain empty cell; vector sets draw a faint suit.
    Suit(Suit),
    /// Pile where nothing may be placed.
    Blocked,
    /// Stock pile that can be redealt.
    Redeal,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn byte_roundtrip() {
        let c = CardFace::from_byte(0x3d).unwrap();
        assert_eq!(c, CardFace::new(13, Suit::Spade));
        assert_eq!(c.to_byte(), 0x3d);
        assert_eq!(CardFace::from_byte(0x21).unwrap().suit, Suit::Club);
        assert_eq!(CardFace::from_byte(0x11).unwrap().suit, Suit::Diamond);
        assert_eq!(CardFace::from_byte(0x01).unwrap().suit, Suit::Heart);
        assert!(CardFace::from_byte(0).is_none());
        assert!(CardFace::from_byte(0x1e).is_none());
    }
}
