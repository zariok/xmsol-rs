//! The rule word table (`wordA` in game.cpp) and C library number parsing
//! helpers.

use xmsol_core::rules::legacy::c::*;

/// One rule word: `rule |= value << rot`, and `mask` marks the field it sets.
pub struct Word {
    pub name: &'static str,
    pub value: i32,
    pub mask: i32,
    pub rot: u32,
}

const fn w(name: &'static str, value: i32, mask: i32, rot: u32) -> Word {
    Word {
        name,
        value,
        mask,
        rot,
    }
}

const fn dest(name: &'static str, kind: i32) -> Word {
    w(
        name,
        1,
        1 << (kind as u32 + DEST_ROT),
        kind as u32 + DEST_ROT,
    )
}

/// The table, in the order of the C++ source.
pub static WORDS: &[Word] = &[
    w("a", 1, RANK_MASK, RANK_ROT),
    w("2", 2, RANK_MASK, RANK_ROT),
    w("3", 3, RANK_MASK, RANK_ROT),
    w("4", 4, RANK_MASK, RANK_ROT),
    w("5", 5, RANK_MASK, RANK_ROT),
    w("6", 6, RANK_MASK, RANK_ROT),
    w("7", 7, RANK_MASK, RANK_ROT),
    w("8", 8, RANK_MASK, RANK_ROT),
    w("9", 9, RANK_MASK, RANK_ROT),
    w("10", 10, RANK_MASK, RANK_ROT),
    w("j", 11, RANK_MASK, RANK_ROT),
    w("q", 12, RANK_MASK, RANK_ROT),
    w("k", 13, RANK_MASK, RANK_ROT),
    w("no", RANK_NO, RANK_MASK, RANK_ROT),
    w("rand", RANK_RANDOM, RANK_MASK, RANK_ROT),
    w("rand+1", RANK_RANDOMPLUS1, RANK_MASK, RANK_ROT),
    w("base", RANK_SAMEBASE, RANK_MASK, RANK_ROT),
    w("anyrank", 0, RANK_MASK, RANK_ROT),
    w("king4", RANK_KING4, RANK_MASK, RANK_ROT),
    w("ak", RANK_AK, RANK_MASK, RANK_ROT),
    w("anysuit", 0, SUIT_MASK, SUIT_ROT),
    w("suit", SUIT_SAME, SUIT_MASK, SUIT_ROT),
    w("diffsuit", SUIT_DIFF, SUIT_MASK, SUIT_ROT),
    w("color", SUIT_SAMECOLOR, SUIT_MASK, SUIT_ROT),
    w("alter", SUIT_DIFFCOLOR, SUIT_MASK, SUIT_ROT),
    w("anyseq", 0, SEQ1_MASK, SEQ_ROT),
    w("noseq", SEQ_NO, SEQ1_MASK, SEQ_ROT),
    w("rank", SEQ_RANK, SEQ1_MASK, SEQ_ROT),
    w("down", SEQ_DOWN, SEQ_MASK, SEQ_ROT),
    w("up", SEQ_UP, SEQ_MASK, SEQ_ROT),
    w("updown", SEQ_UPDOWN, SEQ_MASK, SEQ_ROT),
    w("down2", SEQ_DOWN2, SEQ_MASK, SEQ_ROT),
    w("up2", SEQ_UP2, SEQ_MASK, SEQ_ROT),
    w("updown2", SEQ_UPDOWN2, SEQ_MASK, SEQ_ROT),
    w("updownequ", SEQ_UPDOWNRANK, SEQ_MASK, SEQ_ROT),
    w("osmosis", SEQ_OSMOSIS, SEQ_MASK, SEQ_ROT),
    w("synch", SEQ_SYNCH, SEQ_MASK, SEQ_ROT),
    w("lower", SEQ_LOWER, SEQ_MASK, SEQ_ROT),
    w("higher", SEQ_HIGHER, SEQ_MASK, SEQ_ROT),
    w("upequ", SEQ_UPRANK, SEQ_MASK, SEQ_ROT),
    w("downequ", SEQ_DOWNRANK, SEQ_MASK, SEQ_ROT),
    w("cont", 1, CONT_MASK, CONT_ROT),
    w("group", 0, GROUP_MASK, GROUP_ROT),
    w("all", GROUP_ALL, GROUP_MASK, GROUP_ROT),
    w("nogroup", GROUP_NO, GROUP_MASK, GROUP_ROT),
    w("noempty", GROUP_NOEMPTY, GROUP_MASK, GROUP_ROT),
    w("anygroup", GROUP_ANYSEQ, GROUP_MASK, GROUP_ROT),
    w("pilegroup", GROUP_PILE, GROUP_MASK, GROUP_ROT),
    w("fillempty", GROUP_TOEMPTY, GROUP_MASK, GROUP_ROT),
    w(
        "anygroupfreecell",
        GROUP_ANYFREECELLSEQ,
        GROUP_MASK,
        GROUP_ROT,
    ),
    dest("stock", CELL_STOCK),
    dest("reserve", CELL_RESERVE),
    dest("tableau", CELL_TABLEAU),
    dest("waste", CELL_WASTE),
    dest("foundation", CELL_FOUNDATION),
    dest("cell", CELL_CELL),
    w("spade", CLR_SPADE, CLR_MASK, CLR_ROT),
    w("s", CLR_SPADE, CLR_MASK, CLR_ROT),
    w("club", CLR_CLUB, CLR_MASK, CLR_ROT),
    w("c", CLR_CLUB, CLR_MASK, CLR_ROT),
    w("heart", CLR_HEART, CLR_MASK, CLR_ROT),
    w("h", CLR_HEART, CLR_MASK, CLR_ROT),
    w("diamond", CLR_DIAMOND, CLR_MASK, CLR_ROT),
    w("d", CLR_DIAMOND, CLR_MASK, CLR_ROT),
    w("red", CLR_RED, CLR_MASK, CLR_ROT),
    w("black", CLR_BLACK, CLR_MASK, CLR_ROT),
    w("hdcs", CLR_HDCS, CLR_MASK, CLR_ROT),
    w("hsdc", CLR_HSDC, CLR_MASK, CLR_ROT),
    w("cdhs", CLR_CDHS, CLR_MASK, CLR_ROT),
    w("anycolor", 0, CLR_MASK, CLR_ROT),
];

/// C `atoi`/`_ttoi`: optional white space, optional sign, decimal digits;
/// anything else stops the scan. Out-of-range values saturate.
pub fn atoi(s: &str) -> i32 {
    let s = s.trim_start_matches([' ', '\t', '\n', '\x0b', '\x0c', '\r']);
    let (neg, rest) = match s.as_bytes().first() {
        Some(b'-') => (true, &s[1..]),
        Some(b'+') => (false, &s[1..]),
        _ => (false, s),
    };
    let mut v: i64 = 0;
    for b in rest.bytes() {
        if !b.is_ascii_digit() {
            break;
        }
        v = (v * 10 + i64::from(b - b'0')).min(i64::from(i32::MAX) + 1);
    }
    if neg {
        (-v).max(i64::from(i32::MIN)) as i32
    } else {
        v.min(i64::from(i32::MAX)) as i32
    }
}

/// C `strtol(s, 0, 16)`.
pub fn strtol16(s: &str) -> i32 {
    let s = s.trim_start_matches([' ', '\t', '\n', '\x0b', '\x0c', '\r']);
    let (neg, s) = match s.as_bytes().first() {
        Some(b'-') => (true, &s[1..]),
        Some(b'+') => (false, &s[1..]),
        _ => (false, s),
    };
    let s = s
        .strip_prefix("0x")
        .or_else(|| s.strip_prefix("0X"))
        .filter(|r| r.as_bytes().first().is_some_and(u8::is_ascii_hexdigit))
        .unwrap_or(s);
    let mut v: i64 = 0;
    for b in s.bytes() {
        let Some(d) = (b as char).to_digit(16) else {
            break;
        };
        v = (v * 16 + i64::from(d)).min(i64::from(i32::MAX) + 1);
    }
    if neg {
        (-v).max(i64::from(i32::MIN)) as i32
    } else {
        v.min(i64::from(i32::MAX)) as i32
    }
}
