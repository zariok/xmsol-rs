//! Expansion of a game definition into the per-cell list the engine plays
//! with: the deterministic part of `Tboard::newGame(Tgame*)` (game.cpp
//! lines 1714-1924).
//!
//! `newGame` also shuffles and deals cards; none of that touches the
//! `Tcell0` fields, so it is not reproduced here. What *is* reproduced:
//!
//! * `repeat` copies of each cell element, with `x`/`y` laid out by `w`, `h`,
//!   `lines` and `shape` (`pyramid`, `braid`, `bind` also set `blockedBy`);
//! * `startCount` distribution by shape (`left`, `right`, `incr`, ...);
//! * the `hdcs`/`hsdc`/`cdhs` colour of `inRule`/`startRule` per copy;
//! * `under=next`, `next+1`, `waste` resolution of `blockedBy`;
//! * `maxCount` clamping of rank-sequence / same-suit foundations;
//! * the `prevInd` link computation ([`previous_cell_indices`]).

use super::legacy::c::*;
use super::legacy::{LegacyCell, LegacyGame};

/// `HDCS[][]` of game.cpp: colour of the n-th cell of a `hdcs`, `hsdc` or
/// `cdhs` batch, already shifted into `inRule` position.
const HDCS: [[i32; 4]; 3] = [
    [CLR_HEART, CLR_DIAMOND, CLR_CLUB, CLR_SPADE],
    [CLR_HEART, CLR_SPADE, CLR_DIAMOND, CLR_CLUB],
    [CLR_CLUB, CLR_DIAMOND, CLR_HEART, CLR_SPADE],
];
const IND_HDCS: [i32; 3] = [CLR_HDCS, CLR_HSDC, CLR_CDHS];

impl LegacyGame {
    /// Deterministic part of `Tboard::newGame`: the expanded list of
    /// `Tcell0` values, exactly as the engine holds them right after a new
    /// game starts (`Tcell::redealCount == 0`, `Ncards` not included).
    ///
    /// Elements with `lines == 0` (which would crash the C++ program with a
    /// division by zero) are skipped.
    pub fn expand(&self) -> Vec<LegacyCell> {
        let mut cells: Vec<LegacyCell> = Vec::new();
        // Number of cards that are still undealt (`n` in newGame).
        let mut n: i32 = self
            .decks
            .wrapping_mul(self.n_suit())
            .wrapping_mul(self.n_rank());
        // -1: no waste yet, -2: more than one waste, >= 0: its index.
        let mut waste: i32 = -1;

        for c1 in &self.cells {
            if c1.lines == 0 {
                continue;
            }
            let repeat = c1.repeat;
            let lines = c1.lines;
            let shape = c1.cell.shape;
            let mut ncolumn = (repeat - 1) / lines + 1;
            if shape == SHAPE_PYRAMID {
                ncolumn += (lines + 1) / 2 - 1;
            }
            let mut sc = c1.cell.start_count;
            if sc == START_ALL {
                sc = n;
            }
            let mut row: i32 = 1;
            let mut col: i32 = 0;
            for j in 0..repeat {
                let mut c = c1.cell;
                for (k, &ind) in IND_HDCS.iter().enumerate() {
                    if (c.in_rule & CLR_MASK) == ind << CLR_ROT {
                        c.in_rule =
                            (c1.cell.in_rule & !CLR_MASK) | (HDCS[k][(j % 4) as usize] << CLR_ROT);
                    }
                    if (c.start_rule & CLR_MASK) == ind << CLR_ROT {
                        c.start_rule = (c1.cell.start_rule & !CLR_MASK)
                            | (HDCS[k][(j % 4) as usize] << CLR_ROT);
                    }
                }
                for b in &mut c.blocked_by {
                    if *b == UNDER_NEXT {
                        *b = repeat - j;
                    }
                    if *b == UNDER_NEXT1 {
                        *b = repeat - j + 1;
                    }
                }
                c.redeal_count = 0;
                if c.kind == CELL_WASTE {
                    if waste == -1 {
                        waste = cells.len() as i32;
                    } else {
                        waste = -2;
                    }
                }
                // x position
                let w = c1.w as i64;
                let h = c1.h as i64;
                if shape == SHAPE_BIND {
                    let m = (2 * w / (2 * ncolumn as i64 - 1)) as i32;
                    c.x = c.x.wrapping_add(col.wrapping_mul(m));
                    let k = row & 1;
                    if k == 0 {
                        c.x = c.x.wrapping_add(m / 2);
                    }
                    if row < lines {
                        if k == 0 || col > 0 {
                            c.blocked_by[0] = ncolumn - k;
                        }
                        if k != 0 || col < ncolumn - 1 {
                            c.blocked_by[1] = ncolumn - k + 1;
                        }
                    }
                } else if ncolumn > 1 {
                    let nc1 = (ncolumn - 1) as i64;
                    c.x = c.x.wrapping_add((col as i64 * w / nc1) as i32);
                    if shape == SHAPE_PYRAMID {
                        c.x =
                            c.x.wrapping_add(((lines - row) as i64 * w / nc1 / 2) as i32);
                        if row < lines {
                            c.blocked_by[0] = row;
                            c.blocked_by[1] = row + 1;
                        }
                    }
                    if shape == SHAPE_BRAID {
                        let k = row & 1;
                        if k != 0 {
                            c.x = c.x.wrapping_add((w / nc1 / 2) as i32);
                        }
                        if row < lines {
                            if k != 0 || col > 0 {
                                c.blocked_by[0] = ncolumn - 1;
                            }
                            if k != 0 || col < ncolumn - 1 {
                                c.blocked_by[1] = ncolumn;
                            }
                        }
                    }
                }
                col += 1;
                // y position
                if lines > 1 {
                    c.y =
                        c.y.wrapping_add(((row - 1) as i64 * h / (lines - 1) as i64) as i32);
                    let mut k = ncolumn;
                    if shape == SHAPE_PYRAMID {
                        k = row;
                    }
                    if shape == SHAPE_BRAID && (row & 1) != 0 {
                        k -= 1;
                    }
                    if col == k {
                        col = 0;
                        row += 1;
                    }
                }
                // count of cards
                let mut k = sc / repeat;
                if repeat > 1 {
                    let mut m = sc % repeat;
                    match shape {
                        SHAPE_INCR | SHAPE_DECR | SHAPE_INCR2 | SHAPE_DECR2 => {
                            k = j;
                            if shape == SHAPE_DECR || shape == SHAPE_DECR2 {
                                k = repeat - j - 1;
                            }
                            m = repeat.wrapping_mul(repeat - 1);
                            if shape == SHAPE_INCR2 || shape == SHAPE_DECR2 {
                                k = k.wrapping_mul(2);
                            } else {
                                m /= 2;
                            }
                            m = sc.wrapping_sub(m);
                            if m > 0 {
                                let d = (m - 1) / repeat + 1;
                                if k == 0 {
                                    k = m.wrapping_sub(d.wrapping_mul(repeat));
                                }
                                k = k.wrapping_add(d);
                            }
                        }
                        SHAPE_RIGHT => {
                            if j >= repeat - m {
                                k += 1;
                            }
                        }
                        SHAPE_CENTER => {
                            let d = (repeat - m) >> 1;
                            if j >= d && j < d + m {
                                k += 1;
                            }
                        }
                        SHAPE_SIDE => {
                            let d = m >> 1;
                            if j < d || j >= repeat - m + d {
                                k += 1;
                            }
                        }
                        SHAPE_FIRST | SHAPE_LAST => {
                            k = (sc - 1) / repeat + 1;
                            if j == (if shape == SHAPE_FIRST { 0 } else { repeat - 1 }) {
                                k = k.wrapping_add(sc.wrapping_sub(k.wrapping_mul(repeat)));
                            }
                        }
                        // SHAPE_LEFT, SHAPE_PYRAMID, SHAPE_BRAID, SHAPE_BIND
                        _ => {
                            if j < m {
                                k += 1;
                            }
                        }
                    }
                }
                c.start_count = k;
                n = n.wrapping_sub(k);
                cells.push(c);
            }
        }

        let (nsuit, nrank, decks) = (self.n_suit(), self.n_rank(), self.decks);
        for (i, c) in cells.iter_mut().enumerate() {
            for b in &mut c.blocked_by {
                // `waste` is tested for non-zero, so -1/-2 produce negative
                // offsets and a waste at index 0 is left unresolved. Kept.
                if *b == UNDER_WASTE && waste != 0 {
                    *b = waste - i as i32;
                }
            }
            if c.kind == CELL_FOUNDATION {
                if (c.in_rule & SEQ_MASK) == SEQ_RANK << SEQ_ROT {
                    c.max_count = c.max_count.min(nsuit.wrapping_mul(decks));
                }
                if (c.in_rule & SUIT_MASK) == SUIT_SAME << SUIT_ROT {
                    c.max_count = c.max_count.min(nrank.wrapping_mul(decks));
                }
            }
        }
        cells
    }
}

/// The `prevInd` of every expanded cell (`-1` when none), computed as in
/// `newGame` from `prevDir` and the cell positions.
pub fn previous_cell_indices(cells: &[LegacyCell]) -> Vec<i32> {
    let len = cells.len() as i32;
    let mut out = Vec::with_capacity(cells.len());
    for (i, c) in cells.iter().enumerate() {
        let i = i as i32;
        let mut prev = -1;
        let d = c.prev_dir;
        if d < len {
            if d >= 0 {
                prev = d;
            } else if i + d >= 0 {
                prev = i + d;
            }
        } else {
            let mut m = -1;
            for (j, c0) in cells.iter().enumerate() {
                let j = j as i32;
                let hit = match d {
                    PREV_LEFT => c0.y == c.y && c0.x < c.x && c0.x > m,
                    PREV_RIGHT => c0.y == c.y && c0.x > c.x && (c0.x < m || m < 0),
                    PREV_UP => c0.x == c.x && c0.y < c.y && c0.y > m,
                    PREV_DOWN => c0.x == c.x && c0.y > c.y && (c0.y < m || m < 0),
                    _ => false,
                };
                if hit {
                    m = if d == PREV_LEFT || d == PREV_RIGHT {
                        c0.x
                    } else {
                        c0.y
                    };
                    prev = j;
                }
            }
        }
        out.push(prev);
    }
    out
}
