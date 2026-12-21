//! Human readable rules of a game (`generRules` of game.cpp).
//!
//! All translatable strings go through a lookup function
//! `lng(legacy_id, english_default)` so the UI can localise the text; pass
//! [`english`] to get the original English output.

use crate::rules::GameDef;
use crate::rules::legacy::LegacyGame;
use crate::rules::legacy::c::*;
use std::fmt::Write;

/// Lookup used for the default (English) text: returns the default.
pub fn english(_id: u32, default: &str) -> String {
    default.to_string()
}

const RANK_WORD: [&str; 20] = [
    "any",
    "A",
    "2",
    "3",
    "4",
    "5",
    "6",
    "7",
    "8",
    "9",
    "10",
    "J",
    "Q",
    "K",
    "no",
    "random base",
    "random base + 1",
    "same base",
    "at first all kings and then any card",
    "A or K",
];
const COLOR_WORD: [&str; 7] = [
    "any", "hearts", "diamonds", "clubs", "spades", "red", "black",
];
const SUIT_WORD: [&str; 5] = [
    "any",
    "same",
    "different",
    "same color",
    "alternating color",
];
const SEQ_WORD: [&str; 16] = [
    "any",
    "no",
    "descending",
    "ascending",
    "up or down",
    "descending odd/even",
    "ascending odd/even",
    "up or down odd/even",
    "same rank",
    "up or down or same",
    "previous pile has a card of the same rank as the moved card",
    "previous pile is fully completed",
    "higher",
    "lower",
    "up or same",
    "down or same",
];
const GROUP_WORD: [&str; 8] = [
    "yes",
    "no",
    "not all cards",
    "any sequence",
    "all 13 cards",
    "to empty cell",
    "any sequence when free cells",
    "entire pile regardless of sequence",
];
const CELL_WORD: [&str; 6] = ["cell", "foundation", "tableau", "reserve", "stock", "waste"];
const PAIR_WORD: [&str; 3] = ["same suit", "same rank", "same color and rank"];

/// Rules text of a game with `\r\n` line breaks, exactly like the original.
pub fn generate_rules(def: &GameDef, lng: &dyn Fn(u32, &str) -> String) -> String {
    generate_rules_legacy(&def.to_legacy(), lng)
}

/// [`generate_rules`] for the raw rules.
pub fn generate_rules_legacy(g: &LegacyGame, lng: &dyn Fn(u32, &str) -> String) -> String {
    let mut t = String::new();
    let _ = write!(t, "{}\r\n", g.name);
    let v = g.pair;
    if v != 0 {
        let _ = write!(t, "{}: ", lng(900, "Pairs"));
        if (0..256).contains(&v) {
            let _ = write!(t, "{v}\r\n");
        } else {
            let v = (v - 256) as usize;
            if v < PAIR_WORD.len() {
                let _ = write!(t, "{}\r\n", lng(1120 + v as u32, PAIR_WORD[v]));
            }
        }
    }
    if g.decks > 1 {
        let _ = write!(t, "{}: {}\r\n", lng(901, "Decks"), g.decks);
    }
    let j = g.n_suit();
    if j != 4 {
        let _ = write!(t, "{}: {}\r\n", lng(913, "Suits"), j);
    }
    let j = g.rank;
    if j != 0x1fff {
        let _ = write!(t, "{}: ", lng(914, "Ranks"));
        for i in 0..13 {
            if j & (1 << i) != 0 {
                let _ = write!(t, "{} ", narrow_as_wide(RANK_WORD[i + 1]));
            }
        }
        t.push_str("\r\n");
    }
    let equal = |c: &crate::rules::legacy::LegacyCellElem,
                 d: &crate::rules::legacy::LegacyCellElem| {
        let (c, d) = (&c.cell, &d.cell);
        c.kind == d.kind
            && c.in_rule == d.in_rule
            && c.out_rule == d.out_rule
            && c.prev_rule == d.prev_rule
            && c.same_rule == d.same_rule
            && c.redeal == d.redeal
            && c.dir == d.dir
    };
    for (i, ce) in g.cells.iter().enumerate() {
        if g.cells[i + 1..].iter().any(|d| equal(ce, d)) {
            continue;
        }
        let c = &ce.cell;
        let mut n = ce.repeat;
        for d in &g.cells[..i] {
            if equal(ce, d) {
                n += d.repeat;
            }
        }
        let _ = write!(
            t,
            "\r\n{}x  {}\r\n",
            n,
            lng(1100 + c.kind as u32, CELL_WORD[c.kind as usize])
        );
        if c.deal > 1 && c.deal < 256 {
            let _ = write!(t, "{}: {}\r\n", lng(915, "Deal"), c.deal);
        }
        if c.redeal != 0 {
            let _ = write!(t, "{}: ", lng(902, "Redeals"));
            if c.redeal == REDEAL_INF {
                let _ = write!(t, "{}\r\n", lng(903, "unlimited"));
            } else {
                let _ = write!(t, "{}\r\n", c.redeal);
            }
        }
        if c.max_count < 255 {
            let _ = write!(
                t,
                "{}: {}\r\n",
                lng(904, "Maximum cards per pile"),
                c.max_count
            );
        }
        if c.blocked_by[0] == UNDER_WASTE || c.blocked_by[1] == UNDER_WASTE {
            let _ = write!(t, "{}\r\n", lng(921, "Waste must be empty"));
        }
        for k in 0..4 {
            let rule = match k {
                0 => c.in_rule,
                3 => c.prev_rule,
                2 => c.same_rule,
                _ => c.out_rule,
            };
            if rule != 0 {
                if k == 1 && ((rule & !GROUP_MASK) != 0 || c.dir != DIR_NO) {
                    let _ = write!(t, "- {}\r\n", lng(916, "Outgoing rules"));
                }
                if k == 2 {
                    let _ = write!(
                        t,
                        "- {}\r\n",
                        lng(919, "Rules for moves between cells of the same type")
                    );
                }
                if k == 3 {
                    let _ = write!(t, "- {}\r\n", lng(920, "Rules for a previous cell"));
                }
            }
            let v = ((rule & RANK_MASK) >> RANK_ROT) as usize;
            if v as i32 == RANK_NO && k != 1 {
                if c.kind != CELL_STOCK {
                    let _ = write!(t, "{}\r\n", lng(905, "Spaces cannot be filled"));
                }
            } else {
                if (v != 0 || (c.kind == CELL_STOCK && k == 0)) && v < RANK_WORD.len() {
                    let _ = write!(
                        t,
                        "{}:  {}\r\n",
                        lng(906, "The first card rank"),
                        lng(1000 + v as u32, RANK_WORD[v])
                    );
                }
                let v = ((rule & CLR_MASK) >> CLR_ROT) as usize;
                if v != 0 && v < COLOR_WORD.len() {
                    let _ = write!(
                        t,
                        "{}:  {}\r\n",
                        lng(907, "The first card suit"),
                        lng(1030 + v as u32, COLOR_WORD[v])
                    );
                }
            }
            let v = (rule & SEQ_MASK) >> SEQ_ROT;
            if v == SEQ_NO {
                if c.kind != CELL_STOCK {
                    let _ = write!(t, "{}\r\n", lng(908, "No building"));
                }
            } else {
                if v != 0 && (v as usize) < SEQ_WORD.len() {
                    let head = if v == SEQ_SYNCH {
                        String::new()
                    } else {
                        lng(909, "Sequence rank:")
                    };
                    let cont = if rule & CONT_MASK != 0 {
                        lng(910, "continual")
                    } else {
                        String::new()
                    };
                    let _ = write!(
                        t,
                        "{}  {} {}\r\n",
                        head,
                        lng(1060 + v as u32, SEQ_WORD[v as usize]),
                        cont
                    );
                }
                let v = ((rule & SUIT_MASK) >> SUIT_ROT) as usize;
                if v != 0 && v < SUIT_WORD.len() {
                    let _ = write!(
                        t,
                        "{}:  {}\r\n",
                        lng(911, "Sequence suit"),
                        lng(1050 + v as u32, SUIT_WORD[v])
                    );
                }
            }
            let v = (rule & GROUP_MASK) >> GROUP_ROT;
            if (v as usize) < GROUP_WORD.len()
                && (v != 0 || k == 0)
                && (v != GROUP_NO || (k > 0 && c.dir != DIR_NO))
            {
                let head = if v == GROUP_NOEMPTY {
                    String::new()
                } else {
                    lng(912, "Moving group of cards:")
                };
                let _ = write!(
                    t,
                    "{}  {}\r\n",
                    head,
                    lng(1080 + v as u32, GROUP_WORD[v as usize])
                );
            }
            let v = (rule & DEST_MASK) >> DEST_ROT;
            if v != 0 && (c.kind != CELL_WASTE || (v & !(1 << CELL_STOCK)) != 0) {
                let label = lng(
                    917 + k as u32,
                    if k != 0 {
                        "Move only to"
                    } else {
                        "Move only from"
                    },
                );
                let _ = write!(t, "{label}: ");
                for (j, w) in CELL_WORD.iter().enumerate() {
                    if v & (1 << j) != 0 {
                        let _ = write!(t, " {}", lng(1100 + j as u32, w));
                    }
                }
                t.push_str("\r\n");
            }
        }
    }
    t
}

/// The original passes the narrow `rankWord[]` strings to a wide `%s`, so the
/// bytes are read as little-endian 16-bit units up to the first zero unit
/// (each literal is padded with zero bytes to a 4 byte boundary). For
/// one-character words ("A", "J", ...) this is the character itself; for
/// "10" it yields U+3031, which is what the golden text contains.
fn narrow_as_wide(s: &str) -> String {
    let mut bytes = s.as_bytes().to_vec();
    bytes.push(0);
    while !bytes.len().is_multiple_of(4) {
        bytes.push(0);
    }
    let mut out = String::new();
    for pair in bytes.chunks(2) {
        let u = pair[0] as u32 | (pair[1] as u32) << 8;
        if u == 0 {
            break;
        }
        out.push(char::from_u32(u).unwrap_or('\u{fffd}'));
    }
    out
}
