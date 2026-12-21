//! Move legality and execution (`testMove`, `move1`, `move2`, stock clicks,
//! destination choice for double and right clicks).

use crate::board::*;
use crate::card::{CARD_COLOR, CARD_SUIT_MASK, Card};
use crate::events::{AnimKind, Event};
use crate::rules::legacy::c::*;
use crate::rules_test::{color_test, seq_test, suit_test};

pub(crate) fn is_king4(c: &Cell) -> bool {
    (c.def.in_rule & RANK_MASK) == (RANK_KING4 << RANK_ROT)
}

pub(crate) fn is_same_base(c: &Cell) -> bool {
    (c.def.in_rule & RANK_MASK) == (RANK_SAMEBASE << RANK_ROT)
}

impl Board {
    /// `king4()`: rank the "first all kings" cells currently require
    /// (0 = any card once all kings are placed, else 13).
    pub(crate) fn king4(&self) -> i32 {
        let n = self
            .cells
            .iter()
            .filter(|c| is_king4(c) && !c.is_empty() && c.card(0).rank() == 13)
            .count() as i32;
        let decks = self.game.as_ref().map_or(1, |g| g.rules.decks);
        if n == decks * 4 { 0 } else { 13 }
    }

    /// `freecell(dest)`: how many cards can be moved as a group to `dest`.
    pub(crate) fn freecell(&self, dest: usize) -> i32 {
        let mut res: i32 = 1;
        let mut tab: i32 = 0;
        let seq = self.cells[dest].def.in_rule & (SEQ1_MASK | SUIT_MASK);
        for (i, c) in self.cells.iter().enumerate() {
            if c.is_empty() && i != dest && c.def.prev_rule == 0 {
                let mut rule = c.def.in_rule;
                if (rule & RANK_MASK) == (RANK_KING4 << RANK_ROT) && self.king4() == 0 {
                    rule &= !RANK_MASK;
                }
                if ((rule | c.def.out_rule | c.def.same_rule)
                    & !(SEQ1_MASK | SUIT_MASK | GROUP_MASK))
                    == 0
                {
                    let ok = |r: i32| {
                        let g = r & GROUP_MASK;
                        g != (GROUP_NOEMPTY << GROUP_ROT) && g != (GROUP_ALL << GROUP_ROT)
                    };
                    if ok(rule) && ok(c.def.out_rule) && ok(c.def.same_rule) {
                        res += 1;
                        let s = rule & (SEQ1_MASK | SUIT_MASK);
                        if s == seq || s == 0 {
                            let s = c.def.same_rule & (SEQ1_MASK | SUIT_MASK);
                            if s == seq || s == 0 {
                                tab += 1;
                                res -= 1;
                            }
                        }
                    }
                }
            }
        }
        res << tab
    }

    /// `baseRank()`: rank of the first card of a "same base" cell, 0 if none.
    pub(crate) fn base_rank(&self) -> i32 {
        for c in &self.cells {
            if is_same_base(c) && !c.is_empty() {
                return c.card(0).rank();
            }
        }
        0
    }

    /// `Tboard::rankTest`: the "first card rank" part of `rule`.
    pub(crate) fn rank_test(&self, rule: i32, card: Card) -> bool {
        let mut r = (rule & RANK_MASK) >> RANK_ROT;
        if r != 0 {
            let r1 = card.rank();
            if r == RANK_AK {
                if r1 != 1 && r1 != 13 {
                    return false;
                }
            } else {
                if r == RANK_RANDOM {
                    r = self.random_rank;
                }
                if r == RANK_RANDOMPLUS1 {
                    r = self.random_rank % 13 + 1;
                }
                if r == RANK_SAMEBASE {
                    r = self.base_rank();
                }
                if r == RANK_KING4 {
                    r = self.king4();
                }
                if r != r1 && r > 0 && r <= 14 {
                    return false;
                }
            }
        }
        true
    }

    /// `testMove(dest, src, ind, drag)`: the number of cards that would move
    /// if cards `ind..` of `src` were dropped on `dest`, 0 if the move is
    /// illegal. With `drag != 0` the first card is not tested against the
    /// destination (the "can this drag start" test of the UI).
    pub fn test_move(&self, dest: i32, src: i32, ind: i32, drag: i32) -> i32 {
        if dest < 0 || ind < 0 {
            return 0;
        }
        let nc = self.cells.len() as i32;
        if dest >= nc || src < 0 || src >= nc {
            return 0;
        }
        let dest_cell = &self.cells[dest as usize];
        let src_cell = &self.cells[src as usize];
        let count = src_cell.len() - ind;
        if src == dest {
            return (ind > MOVE_FIRST) as i32;
        }
        let blocked = |idx: i32, c: &Cell| -> bool {
            for b in c.def.blocked_by {
                if b != 0 {
                    let i = idx + b;
                    if i >= 0 && i < nc && !self.cells[i as usize].is_empty() {
                        return true;
                    }
                }
            }
            false
        };
        if blocked(src, src_cell) || blocked(dest, dest_cell) {
            return 0;
        }
        let game_pair = self.rules().pair;
        if game_pair != 0
            && count == 1
            && dest_cell.def.kind != CELL_FOUNDATION
            && src_cell.def.kind != CELL_FOUNDATION
        {
            let k = dest_cell.len();
            if k > 0 && !src_cell.is_hidden(ind) && !dest_cell.is_hidden(k - 1) {
                let sc = src_cell.card(ind);
                let dc = dest_cell.card(k - 1);
                let (r, r1, s, s1) = (sc.rank(), dc.rank(), sc.suit(), dc.suit());
                let pair_ok = match game_pair {
                    PAIR_SUIT => s == s1,
                    PAIR_RANK => r == r1,
                    PAIR_RANKCOLOR => r == r1 && (s & CARD_COLOR) == (s1 & CARD_COLOR),
                    pair => r + r1 == pair || (r > pair && r1 > pair),
                };
                if pair_ok {
                    return 1;
                }
            }
        }
        let mut max_group = 0;
        let mut prev_cell: Option<&Cell> = None;
        for k in 0..3 {
            let dest_ind;
            let mut rule;
            if k == 0 {
                dest_ind = dest_cell.len();
                if dest_ind + count > dest_cell.def.max_count {
                    return 0;
                }
                rule = dest_cell.def.in_rule;
            } else if k == 1 {
                dest_ind = 0;
                rule = src_cell.def.out_rule;
            } else {
                rule = dest_cell.def.prev_rule;
                if dest_cell.prev_ind < 0 {
                    continue;
                }
                let p = &self.cells[dest_cell.prev_ind as usize];
                prev_cell = Some(p);
                dest_ind = p.len();
            }
            if dest_cell.def.kind == src_cell.def.kind && dest_cell.def.same_rule != 0 {
                if k != 0 {
                    break;
                }
                rule = dest_cell.def.same_rule;
            }
            if rule == 0 {
                continue;
            }
            for i in drag..count {
                let src_card = src_cell.card(ind + i);
                let dest_card = if i == 0 {
                    if dest_ind == 0 {
                        if !self.rank_test(rule, src_card) {
                            return 0;
                        }
                        if !color_test(rule, src_card) {
                            return 0;
                        }
                        continue;
                    }
                    let c = if k == 2 {
                        prev_cell.expect("prev cell")
                    } else {
                        dest_cell
                    };
                    if c.is_hidden(dest_ind - 1) {
                        match c.def.onhid {
                            ONHID_ANY => {}
                            ONHID_K => {
                                if src_card.rank() != 13 {
                                    return 0;
                                }
                            }
                            _ => return 0,
                        }
                        continue;
                    }
                    c.card(dest_ind - 1)
                } else {
                    let g = rule & GROUP_MASK;
                    if k == 2 || g == (GROUP_ANYSEQ << GROUP_ROT) || g == (GROUP_PILE << GROUP_ROT)
                    {
                        break;
                    }
                    if g == (GROUP_ANYFREECELLSEQ << GROUP_ROT) {
                        if max_group == 0 {
                            max_group = self.freecell(dest as usize);
                        }
                        if count <= max_group {
                            break;
                        }
                    }
                    src_cell.card(ind + i - 1)
                };
                if !seq_test(rule, dest_card, src_card, prev_cell)
                    || !suit_test(rule, dest_card, src_card)
                {
                    if k == 1 && (dest_cell.def.in_rule & GROUP_MASK) == 0 {
                        if max_group == 0 {
                            max_group = self.freecell(dest as usize);
                        }
                        if count <= max_group {
                            break;
                        }
                    }
                    return 0;
                }
            }
            // Group rule. `lg` is the shared tail of PILE/TOEMPTY/NO.
            let mut lg = false;
            match (rule & GROUP_MASK) >> GROUP_ROT {
                GROUP_PILE => {
                    if count != src_cell.len() {
                        lg = true;
                    }
                }
                GROUP_TOEMPTY => {
                    if !(count > 1 && dest_cell.is_empty()) {
                        lg = true;
                    }
                }
                GROUP_NO => lg = true,
                GROUP_ALL => {
                    if count != 13 {
                        return 0;
                    }
                }
                GROUP_NOEMPTY if count == src_cell.len() => return 0,
                _ => {}
            }
            if lg && count > 1 {
                if max_group == 0 {
                    max_group = self.freecell(dest as usize);
                }
                if count > max_group {
                    return 0;
                }
            }
            let t = rule & DEST_MASK;
            if t != 0 {
                let kind = if k == 0 {
                    src_cell.def.kind
                } else {
                    dest_cell.def.kind
                };
                if ((t >> DEST_ROT) & (1 << kind)) == 0 {
                    return 0;
                }
            }
        }
        for i in 0..count {
            if src_cell.is_hidden(ind + i) {
                return 0;
            }
        }
        count
    }

    /// Record an animation request (`animate`): emitted before the cards move.
    pub(crate) fn animate(&mut self, dest: i32, src: i32, ind: i32, anim: AnimKind) {
        if src == dest {
            return;
        }
        let count = self.cells[src as usize].len() - ind;
        if count <= 0 {
            return;
        }
        let e = Event::CardsMoved {
            src: src as usize,
            dest: dest as usize,
            ind: ind.max(0) as usize,
            dest_ind: self.cells[dest as usize].len() as usize,
            count: count as usize,
            anim,
            animate: self.notdraw == 0 && anim != AnimKind::Drop,
        };
        self.emit(e);
    }

    /// `move2`: move the cards (or do a special move) and add an undo record.
    pub(crate) fn move2(&mut self, dest: i32, src: i32, ind: i32) {
        let (d, s) = (dest as usize, src as usize);
        let count = self.cells[s].len() - ind;
        let mut dest_ind = self.cells[d].len();
        if src == dest {
            match ind {
                MOVE_SHUFFLE => {
                    if dest_ind <= 0 {
                        return;
                    }
                    for i in 0..dest_ind {
                        let (j, k);
                        if self.undoing > 0 {
                            j = self.rand_undo(dest_ind as u32) as usize;
                            k = (dest_ind - 1 - i) as usize;
                        } else {
                            j = self.rand(dest_ind as u32) as usize;
                            k = i as usize;
                        }
                        // C++ quirk: only the cards are swapped, the hidden
                        // flags stay where they are.
                        self.cells[s].cards.swap(j, k);
                    }
                    self.emit(Event::Shuffled { cell: s });
                    dest_ind = ind;
                }
                MOVE_HIDE => {
                    if dest_ind > 0 {
                        self.cells[s].hidden[(dest_ind - 1) as usize] = true;
                        self.emit(Event::Hidden {
                            cell: s,
                            ind: (dest_ind - 1) as usize,
                        });
                    }
                    dest_ind = MOVE_UNHIDE;
                    if self.cells[s].def.kind != CELL_STOCK {
                        self.score_unhide -= 1;
                    }
                }
                MOVE_UNHIDE => {
                    if dest_ind > 0 {
                        self.cells[s].hidden[(dest_ind - 1) as usize] = false;
                        self.emit(Event::Revealed {
                            cell: s,
                            ind: (dest_ind - 1) as usize,
                        });
                    }
                    dest_ind = MOVE_HIDE;
                    if self.cells[s].def.kind != CELL_STOCK {
                        self.score_unhide += 1;
                    }
                }
                _ => {}
            }
        } else {
            if count <= 0 {
                return;
            }
            let ind_u = ind.max(0) as usize;
            if self.cells[d].def.redeal != 0 && dest_ind == 0 && self.undoing == 0 {
                self.cells[d].def.redeal_count += 1;
            }
            if self.undoing > 0 && self.cells[s].def.redeal != 0 && ind == 0 {
                self.cells[s].def.redeal_count -= 1;
            }
            let moved = self.cells[s].cards.split_off(ind_u);
            self.cells[s].hidden.truncate(ind_u);
            for card in moved {
                self.cells[d].push(card, false);
            }
        }
        // add undo record
        let r_idx = self.undo_pos;
        if self.undoing == 0 {
            if r_idx == self.undo_rec.len() {
                self.undo_rec.push(UndoRec::default());
            }
            if self.undo_pos < self.redo_pos {
                let r = &self.undo_rec[r_idx];
                if r.src != src || r.dest != dest || r.ind != ind {
                    self.redo_pos = 0;
                    self.score_undo += 1;
                }
            } else {
                self.redo_pos = 0;
            }
            let group = self.moves;
            self.undo_rec[r_idx] = UndoRec {
                src,
                dest,
                ind,
                dest_ind,
                group,
                unhide: false,
            };
            self.undo_pos += 1;
        }
        if src != dest {
            // unhide exposed card
            let sc = &self.cells[s];
            if ind > 0
                && (sc.def.onhid == ONHID_AUTO
                    || (sc.def.onhid == ONHID_BLOCKED && sc.def.hide_style == -1))
                && sc.is_hidden(ind - 1)
            {
                self.cells[s].hidden[(ind - 1) as usize] = false;
                if self.undoing == 0 {
                    self.undo_rec[r_idx].unhide = true;
                    if self.cells[s].def.kind != CELL_STOCK {
                        self.score_unhide += 1;
                    }
                }
                self.emit(Event::Revealed {
                    cell: s,
                    ind: (ind - 1) as usize,
                });
            }
            // hide stock card (when undo)
            if self.cells[d].def.kind == CELL_STOCK
                && (self.cells[d].def.hide_style == HIDE_ALL
                    || (self.undoing == 0 && self.cells[s].def.kind == CELL_WASTE))
            {
                let n = self.cells[d].hidden.len();
                for i in 0..(count as usize).min(n) {
                    self.cells[d].hidden[n - 1 - i] = true;
                }
            }
        }
    }

    /// `move1`: `move2` plus the automatic removal of a matching pair.
    pub(crate) fn move1(&mut self, dest: i32, src: i32, ind: i32) {
        let (d, s) = (dest as usize, src as usize);
        let count = self.cells[s].len() - ind;
        let dest_ind = self.cells[d].len();
        self.move2(dest, src, ind);
        let pair = self.rules().pair;
        if pair != 0
            && count == 1
            && dest_ind > 0
            && self.undoing == 0
            && self.cells[d].def.kind != CELL_FOUNDATION
            && self.cells[s].def.kind != CELL_STOCK
        {
            let dc = &self.cells[d];
            let (c2, c1) = (dc.card(dest_ind), dc.card(dest_ind - 1));
            let (r2, r1, s2, s1) = (c2.rank(), c1.rank(), c2.suit(), c1.suit());
            let is_pair = match pair {
                PAIR_SUIT => s1 == s2,
                PAIR_RANK => r1 == r2,
                PAIR_RANKCOLOR => r1 == r2 && (s1 & CARD_COLOR) == (s2 & CARD_COLOR),
                _ => !(r1 + r2 != pair && (r1 <= pair && r2 <= pair)),
            };
            if !is_pair {
                return;
            }
            if let Some(i) = self
                .cells
                .iter()
                .position(|c| c.def.kind == CELL_FOUNDATION)
            {
                self.move2(i as i32, dest, dest_ind - 1);
            }
        }
    }

    /// `move`: test and execute a move; returns the number of cards moved.
    pub(crate) fn move_cards(&mut self, dest: i32, src: i32, ind: i32) -> i32 {
        let count = self.test_move(dest, src, ind, 0);
        if count != 0 {
            self.move1(dest, src, ind);
            self.moves += 1;
        }
        count
    }

    /// `animMove`.
    pub(crate) fn anim_move(&mut self, dest: i32, src: i32, ind: i32, anim: AnimKind) -> i32 {
        if self.test_move(dest, src, ind, 0) != 0 {
            self.animate(dest, src, ind, anim);
            self.move_cards(dest, src, ind)
        } else {
            0
        }
    }

    /// `animMove1`.
    pub(crate) fn anim_move1(&mut self, dest: i32, src: i32, ind: i32, anim: AnimKind) {
        self.animate(dest, src, ind, anim);
        self.move1(dest, src, ind);
    }

    /// `chooseDest`: bit set of cell types cards of `src` are sent to by
    /// stock clicks and the "fill" attribute.
    pub(crate) fn choose_dest(&self, src: usize) -> i32 {
        let c = &self.cells[src];
        let mut dest_type = (c.def.out_rule & DEST_MASK) >> DEST_ROT;
        if dest_type == 0 {
            let src_type = c.def.kind;
            if self.waste >= 0 && self.waste != src as i32 {
                dest_type = 1 << CELL_WASTE;
            } else {
                let rules = self.rules();
                let has = |k: i32| rules.cells.iter().any(|e| e.cell.kind == k);
                if src_type != CELL_WASTE && has(CELL_WASTE) {
                    return 1 << CELL_WASTE;
                }
                if src_type != CELL_TABLEAU && has(CELL_TABLEAU) {
                    return 1 << CELL_TABLEAU;
                }
                if src_type != CELL_CELL && has(CELL_CELL) {
                    return 1 << CELL_CELL;
                }
                if src_type != CELL_RESERVE && has(CELL_RESERVE) {
                    return 1 << CELL_RESERVE;
                }
            }
        }
        dest_type
    }

    /// `stockClick`: deal from / redeal a stock. Returns the number of cards
    /// dealt (or a count, see the original), 0 if nothing happened.
    pub(crate) fn stock_click(&mut self, src: i32) -> i32 {
        let su = src as usize;
        let mut result: i32 = 0;
        let dest_type = self.choose_dest(su);
        let is_redeal = self.cells[su].is_empty();
        let (deal, redeal, shuffle) = {
            let d = &self.cells[su].def;
            (d.deal, d.redeal, d.shuffle)
        };
        let n = self.cells.len();
        // A redeal only happens when redeals are left. (The original also ran
        // the "unhide" loop below for an exhausted stock, recording junk undo
        // records.)
        let redealt =
            is_redeal && (self.cells[su].def.redeal_count < redeal || redeal == REDEAL_INF);
        if redealt {
            if deal == DEAL_GAPS {
                for i in 0..n {
                    let t = &self.cells[i];
                    if !t.is_empty()
                        && t.def.kind != CELL_STOCK
                        && (t.def.in_rule & SEQ_MASK) != (SEQ_RANK << SEQ_ROT)
                    {
                        let a1 = t.card(0);
                        let r = (t.def.in_rule & RANK_MASK) >> RANK_ROT;
                        if r == 0 || r > 13 || r != a1.rank() {
                            if t.def.prev_rule != 0 && t.prev_ind >= 0 {
                                let p = &self.cells[t.prev_ind as usize];
                                if !p.is_empty() {
                                    let a = p.card(p.len() - 1);
                                    if seq_test(t.def.prev_rule, a, a1, None)
                                        && suit_test(t.def.prev_rule, a, a1)
                                    {
                                        continue;
                                    }
                                }
                            }
                            while !self.cells[i].is_empty() {
                                let top = self.cells[i].len() - 1;
                                self.anim_move1(src, i as i32, top, AnimKind::Stock);
                            }
                        }
                    }
                }
            } else if deal == DEAL_BOTTOMTOTOP {
                result = 1;
                for i in 0..n {
                    self.cells[i].tmp = 0;
                    if self.cells[i].def.kind == CELL_TABLEAU {
                        self.cells[i].tmp = self.cells[i].len();
                        if self.cells[i].tmp != 0 {
                            self.anim_move1(src, i as i32, 1, AnimKind::Stock);
                            self.anim_move1(src, i as i32, 0, AnimKind::Stock);
                        }
                    }
                }
            } else if self.waste >= 0 && (dest_type & (1 << CELL_WASTE)) != 0 {
                let w = self.waste;
                result = self.cells[w as usize].len();
                for i in (0..result).rev() {
                    // `move2` turns the redealt stock cards face down, so the
                    // flags are reproduced by redo / load as well.
                    self.move1(src, w, i);
                }
            } else {
                for i in 0..n {
                    if (dest_type & (1 << self.cells[i].def.kind)) != 0 {
                        while !self.cells[i].is_empty() {
                            let top = self.cells[i].len() - 1;
                            self.anim_move1(src, i as i32, top, AnimKind::Stock);
                        }
                    }
                }
            }
            if shuffle == SHUFFLE_RAND {
                self.move1(src, src, MOVE_SHUFFLE);
            }
        }
        if deal == DEAL_FILL {
            // => autoPlay()
        } else if deal == DEAL_GAPS {
            for i in 0..n {
                let t = &self.cells[i];
                // C++ quirk: `t->prevInd &&` is true for -1 and then reads
                // cells[-1] (undefined). In the shipped rules cells with a
                // prevRule always have a previous cell.
                let tmp = t.is_empty()
                    && t.def.prev_rule != 0
                    && t.prev_ind != 0
                    && (t.prev_ind < 0 || self.cells[t.prev_ind as usize].len() <= 0);
                self.cells[i].tmp = tmp as i32;
            }
            let mut i = 0;
            while i < n && !self.cells[su].is_empty() {
                if (dest_type & (1 << self.cells[i].def.kind)) != 0 && self.cells[i].tmp != 0 {
                    let top = self.cells[su].len() - 1;
                    self.anim_move1(i as i32, src, top, AnimKind::Stock);
                    result += 1;
                }
                i += 1;
            }
        } else if deal == DEAL_BOTTOMTOTOP {
            if result != 0 {
                let mut i = n as i32 - 1;
                while i >= 0 && !self.cells[su].is_empty() {
                    let tmp = self.cells[i as usize].tmp;
                    if tmp != 0 {
                        let ind = self.cells[su].len() - tmp;
                        self.anim_move1(i, src, ind, AnimKind::Stock);
                        result += tmp;
                    }
                    i -= 1;
                }
            }
        } else if self.waste >= 0 && (dest_type & (1 << CELL_WASTE)) != 0 {
            let mut i = 0;
            while i < deal && !self.cells[su].is_empty() {
                let top = self.cells[su].len() - 1;
                self.anim_move1(self.waste, src, top, AnimKind::Stock);
                result += 1;
                i += 1;
            }
        } else {
            let mut i: i32 = -1;
            let mut change = false;
            'outer: while result < deal && !self.cells[su].is_empty() {
                loop {
                    i += 1;
                    if i >= n as i32 {
                        i = 0;
                        if !change {
                            break 'outer;
                        }
                        change = false;
                    }
                    if (dest_type & (1 << self.cells[i as usize].def.kind)) != 0 {
                        break;
                    }
                }
                let iu = i as usize;
                if deal != DEAL_MAX || self.cells[iu].len() < self.cells[iu].def.max_count {
                    let top = self.cells[su].len() - 1;
                    self.anim_move1(i, src, top, AnimKind::Stock);
                    if is_redeal && self.cells[iu].def.hide_style != 0 {
                        self.move1(i, i, MOVE_HIDE);
                    }
                    change = true;
                    result += 1;
                }
            }
            if redealt {
                for i in 0..n {
                    if self.cells[i].def.hide_style != 0
                        && (dest_type & (1 << self.cells[i].def.kind)) != 0
                    {
                        let len = self.cells[i].len();
                        for j in 0..len {
                            if !crate::board::test_hide(&self.cells[i].def, j, len) {
                                self.move1(i as i32, i as i32, MOVE_UNHIDE);
                            }
                        }
                    }
                }
            }
        }
        if result != 0 {
            self.moves += 1;
        }
        result
    }

    /// `dblclkMove`: double click on a pile (stock: deal again; otherwise
    /// send the top card to the first free cell / foundation that accepts it).
    pub(crate) fn dblclk_move(&mut self, src: i32) {
        if src < 0 {
            return;
        }
        let su = src as usize;
        if self.cells[su].is_empty() {
            return;
        }
        if self.cells[su].def.kind == CELL_STOCK {
            self.stock_click(src);
        } else {
            for i in 0..self.cells.len() {
                let k = self.cells[i].def.kind;
                if k == CELL_CELL || k == CELL_FOUNDATION {
                    let top = self.cells[su].len() - 1;
                    if self.anim_move(i as i32, src, top, AnimKind::RightClick) != 0 {
                        break;
                    }
                }
            }
        }
    }

    /// `rightclkMove`: move the card to the best destination. Returns 1 on
    /// success (or the stock click result for a stock).
    pub(crate) fn rightclk_move(&mut self, src: i32, ind: i32) -> i32 {
        if src < 0 {
            return 0;
        }
        let su = src as usize;
        if self.cells[su].is_empty() {
            return 0;
        }
        if self.cells[su].def.kind == CELL_STOCK {
            return self.stock_click(src);
        }
        let src_card = self.cells[su].card(ind);
        let n = self.cells.len();
        for k in 0..8 {
            let mut i = su + 1;
            loop {
                if i == n {
                    i = 0;
                }
                if i == su {
                    break;
                }
                if eval_move(&self.cells[i], &self.cells[su], src_card) == k
                    && self.anim_move(i as i32, src, ind, AnimKind::RightClick) != 0
                {
                    return 1;
                }
                i += 1;
            }
        }
        self.score_wrong_move += 1;
        0
    }

    /// All legal moves `(src, ind, dest, count)` in ascending order, as the
    /// golden dump enumerates them (face-down source cards are skipped).
    pub fn legal_moves(&self) -> Vec<LegalMove> {
        let mut out = Vec::new();
        for s in 0..self.cells.len() {
            let c = &self.cells[s];
            for i in 0..c.len() {
                if c.is_hidden(i) {
                    continue;
                }
                for d in 0..self.cells.len() {
                    if d == s {
                        continue;
                    }
                    let n = self.test_move(d as i32, s as i32, i, 0);
                    if n > 0 {
                        out.push(LegalMove {
                            src: s as i32,
                            ind: i,
                            dest: d as i32,
                            count: n,
                        });
                    }
                }
            }
        }
        out
    }
}

/// `evalMove`: 0 is the best destination for a right click, 7 the worst.
fn eval_move(c: &Cell, src_cell: &Cell, src_card: Card) -> i32 {
    if !c.is_empty() && !c.is_hidden(c.len() - 1) {
        if (c.def.in_rule & SEQ_MASK) == 0 {
            return 3;
        }
        if c.def.kind == CELL_FOUNDATION || src_cell.def.kind == CELL_FOUNDATION {
            if src_cell.def.kind == c.def.kind {
                return 2;
            }
            return 0;
        }
        if (c.def.out_rule & SUIT_MASK) == (SUIT_SAME << SUIT_ROT) {
            // Spider
            if ((src_card.0 ^ c.card(c.len() - 1).0) & CARD_SUIT_MASK) != 0 {
                return 2; // not same suit
            }
        } else if src_cell.def.kind != c.def.kind {
            return 2;
        }
        return 1;
    }
    if c.def.kind == CELL_FOUNDATION && (c.def.in_rule & RANK_MASK) == 0 {
        return 7;
    }
    if c.def.kind == CELL_CELL {
        return 6;
    }
    if c.def.kind == CELL_FOUNDATION {
        return 4;
    }
    5
}
