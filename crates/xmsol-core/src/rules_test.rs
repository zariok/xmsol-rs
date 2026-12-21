//! Pure card-pair tests of the building rules (`seqTest`, `suitTest`,
//! `colorTest` of game.cpp).

use crate::board::Cell;
use crate::card::{CARD_COLOR, CLUB, Card, DIAMOND, HEART, SPADE};
use crate::rules::legacy::c::*;

/// `seqTest`: may `src_card` be placed on `dest_card` according to the
/// sequence part of `rule`? `prev_cell` is the "previous" cell used by the
/// osmosis and synch rules.
pub fn seq_test(rule: i32, dest_card: Card, src_card: Card, prev_cell: Option<&Cell>) -> bool {
    let r = dest_card.rank();
    let r1 = src_card.rank();
    let is_cont = rule & CONT_MASK != 0;
    match (rule & SEQ_MASK) >> SEQ_ROT {
        SEQ_NO => return false,
        SEQ_UP => {
            if r1 != r + 1 && (!is_cont || r1 != r - 12) {
                return false;
            }
        }
        SEQ_DOWN => {
            if r1 != r - 1 && (!is_cont || r1 != r + 12) {
                return false;
            }
        }
        SEQ_UPDOWN => {
            if r1 != r + 1 && r1 != r - 1 && (!is_cont || (r1 != r - 12 && r1 != r + 12)) {
                return false;
            }
        }
        SEQ_UPDOWNRANK => {
            if r1 != r && r1 != r + 1 && r1 != r - 1 && (!is_cont || (r1 != r - 12 && r1 != r + 12))
            {
                return false;
            }
        }
        SEQ_UPRANK => {
            if r1 != r + 1 && r1 != r && (!is_cont || r1 != r - 12) {
                return false;
            }
        }
        SEQ_DOWNRANK => {
            if r1 != r - 1 && r1 != r && (!is_cont || r1 != r + 12) {
                return false;
            }
        }
        SEQ_UP2 => {
            if r1 != r + 2 && (!is_cont || r1 != r - 11) {
                return false;
            }
        }
        SEQ_DOWN2 => {
            if r1 != r - 2 && (!is_cont || r1 != r + 11) {
                return false;
            }
        }
        SEQ_UPDOWN2 => {
            if r1 != r + 2 && r1 != r - 2 && (!is_cont || (r1 != r - 11 && r1 != r + 11)) {
                return false;
            }
        }
        SEQ_HIGHER => {
            if r1 <= r {
                return false;
            }
        }
        SEQ_LOWER => {
            if r1 >= r {
                return false;
            }
        }
        SEQ_RANK => {
            if r1 != r {
                return false;
            }
        }
        SEQ_OSMOSIS => {
            if let Some(p) = prev_cell {
                // The previous pile must contain a card of the moved rank.
                if !p.cards.iter().any(|c| c.rank() == r1) {
                    return false;
                }
            }
        }
        SEQ_SYNCH => {
            if let Some(p) = prev_cell {
                let want = if p.def.max_count < 255 {
                    p.def.max_count
                } else {
                    13
                };
                if p.len() != want {
                    return false;
                }
            }
        }
        _ => {}
    }
    true
}

/// `suitTest`: the suit part of `rule` (same / different suit or colour).
pub fn suit_test(rule: i32, dest_card: Card, src_card: Card) -> bool {
    let s = dest_card.suit();
    let s1 = src_card.suit();
    match (rule & SUIT_MASK) >> SUIT_ROT {
        SUIT_SAME => s1 == s,
        SUIT_DIFF => s1 != s,
        SUIT_SAMECOLOR => (s1 & CARD_COLOR) == (s & CARD_COLOR),
        SUIT_DIFFCOLOR => (s1 & CARD_COLOR) != (s & CARD_COLOR),
        _ => true,
    }
}

/// `colorTest`: the "first card suit" part of `rule`.
pub fn color_test(rule: i32, card: Card) -> bool {
    let s = (rule & CLR_MASK) >> CLR_ROT;
    if s == 0 {
        return true;
    }
    let s1 = card.suit();
    match s {
        CLR_HEART => s1 == HEART,
        CLR_DIAMOND => s1 == DIAMOND,
        CLR_CLUB => s1 == CLUB,
        CLR_SPADE => s1 == SPADE,
        CLR_RED => s1 == HEART || s1 == DIAMOND,
        CLR_BLACK => s1 == SPADE || s1 == CLUB,
        _ => true,
    }
}
