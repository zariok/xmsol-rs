//! Port of the C++ XML reader (`xml.cpp`) and the XM Solitaire element
//! handlers (`game.cpp`: `TxmsolParser`, `Tgame::addAttr`,
//! `TcellElem::addAttr`, `parseRule`, ...).
//!
//! The tokenizer is deliberately a line-by-line port of the original rather
//! than a general XML parser, so that malformed-but-accepted files (unquoted
//! attribute values, odd comments, unknown entities, ...) behave the same.
//! Differences from C++ are listed in the crate documentation.

use crate::error::ParseError;
use crate::words::{WORDS, atoi, strtol16};
use xmsol_core::rules::legacy::c::*;
use xmsol_core::rules::legacy::{LegacyCellElem, LegacyGame};

const EOF: i32 = -1;
const MAX_DEPTH: usize = 200;

/// Decode a file as the C++ program reads it: text mode (CR LF becomes LF,
/// Ctrl-Z ends the file) and its home-made UTF-8 decoder (1-3 byte sequences,
/// no validation, byte-order marks skipped anywhere).
pub fn decode(bytes: &[u8]) -> Vec<i32> {
    let mut raw: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if b == 0x1a {
            break;
        }
        if b == b'\r' && bytes.get(i + 1) == Some(&b'\n') {
            i += 1;
            continue;
        }
        raw.push(b);
        i += 1;
    }
    let mut out = Vec::with_capacity(raw.len());
    let mut it = raw.into_iter();
    let next = |it: &mut std::vec::IntoIter<u8>| it.next().map_or(EOF, i32::from);
    while let Some(b) = it.next() {
        let mut c = i32::from(b);
        if c > 127 {
            if c >= 0xe0 {
                let c1 = next(&mut it);
                let c2 = next(&mut it);
                c = ((((c & 0xf) << 6) | (c1 & 0x3f)) << 6) | (c2 & 0x3f);
                if c == 0xfeff {
                    continue;
                }
            } else {
                let c1 = next(&mut it);
                c = ((c & 0x1f) << 6) | (c1 & 0x3f);
            }
        }
        out.push(c);
    }
    out
}

fn to_string(buf: &[u16]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end])
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum RuleSlot {
    Start,
    Out,
    Same,
    Prev,
}

enum Elem {
    Xmsol(Vec<LegacyGame>),
    Game(Box<LegacyGame>),
    Cell(Box<LegacyCellElem>),
    Rule(RuleSlot, i32),
    Other,
}

pub struct Parser<'a> {
    file: &'a str,
    chars: Vec<i32>,
    pos: usize,
    eof: bool,
    line: u32,
    column: u32,
    stack: Vec<String>,
    pub errors: Vec<ParseError>,
}

impl<'a> Parser<'a> {
    pub fn new(file: &'a str, chars: Vec<i32>) -> Self {
        Self {
            file,
            chars,
            pos: 0,
            eof: false,
            line: 1,
            column: 0,
            stack: Vec::new(),
            errors: Vec::new(),
        }
    }

    // ---- diagnostics -------------------------------------------------

    fn error(&mut self, attr: Option<&str>, msg: impl Into<String>) {
        let e = ParseError {
            file: self.file.to_string(),
            line: self.line,
            column: self.column,
            element: self.stack.last().cloned(),
            attribute: attr.map(str::to_string),
            message: msg.into(),
        };
        self.errors.push(e);
    }

    // ---- character level (TxmlFileParser / TxmlParser) ---------------

    fn getch(&mut self) -> i32 {
        if let Some(&c) = self.chars.get(self.pos) {
            self.pos += 1;
            c
        } else {
            self.eof = true;
            EOF
        }
    }

    fn get(&mut self) -> i32 {
        let c = self.getch();
        self.column += 1;
        if c == '\n' as i32 {
            self.line += 1;
            self.column = 0;
        }
        c
    }

    fn unget(&mut self, c: i32) {
        if c != EOF {
            self.pos -= 1;
            self.eof = false;
        }
        self.column = self.column.saturating_sub(1);
        if c == '\n' as i32 {
            self.line -= 1;
        }
    }

    fn skip_spaces(&mut self) {
        loop {
            let c = self.get();
            if !(c == '\n' as i32 || c == ' ' as i32 || c == '\t' as i32) {
                self.unget(c);
                return;
            }
        }
    }

    fn read_end_bracket(&mut self) {
        self.skip_spaces();
        if self.get() != '>' as i32 {
            self.error(None, "> expected");
        }
    }

    fn read_amp(&mut self) -> i32 {
        let mut amp: Vec<i32> = Vec::new();
        loop {
            let c = self.get();
            if c == ';' as i32 {
                break;
            }
            if c == EOF || c == '\n' as i32 || c == ' ' as i32 || c == '\t' as i32 {
                self.error(None, "Semicolon expected after ampersand sequence");
                break;
            }
            if amp.len() < 7 {
                amp.push(c);
            }
        }
        if amp.first() == Some(&('#' as i32)) {
            let s: String = amp[1..]
                .iter()
                .map(|&c| char::from_u32(c as u32).unwrap_or('\u{fffd}'))
                .collect();
            if let Some(hex) = s.strip_prefix('x') {
                strtol16(hex)
            } else {
                atoi(&s)
            }
        } else {
            let name: String = amp
                .iter()
                .map(|&c| char::from_u32(c as u32).unwrap_or('\u{fffd}'))
                .collect();
            match name.as_str() {
                "amp" => '&' as i32,
                "lt" => '<' as i32,
                "gt" => '>' as i32,
                "apos" => '\'' as i32,
                "quot" => '"' as i32,
                _ => '&' as i32,
            }
        }
    }

    fn read_str(&mut self, buf: &mut Vec<u16>) {
        buf.clear();
        let mut u = self.get();
        if u != '"' as i32 && u != '\'' as i32 {
            self.error(None, "Value is not in quotation marks");
            self.unget(u);
            u = '\n' as i32;
        }
        loop {
            let c = self.get();
            if c == u {
                break;
            }
            if u == '\n' as i32 {
                if c == ' ' as i32 || c == '\t' as i32 {
                    break;
                }
                if c == '>' as i32 {
                    self.unget(c);
                    break;
                }
            }
            if c == EOF {
                self.error(None, "Unterminated string");
                break;
            }
            let v = if c == '&' as i32 { self.read_amp() } else { c };
            buf.push(v as u16);
        }
    }

    fn read_name(&mut self, buf: &mut Vec<u16>) {
        buf.clear();
        loop {
            let c = self.get();
            if c == EOF || c == ' ' as i32 || c == '\t' as i32 || c == '\n' as i32 {
                break;
            }
            if c == '>' as i32 || c == '/' as i32 || c == '=' as i32 {
                self.unget(c);
                break;
            }
            buf.push(c as u16);
        }
    }

    /// Returns the next non-markup character, or 0 when a tag name has been
    /// read into `buf`.
    fn read_tag(&mut self, buf: &mut Vec<u16>) -> i32 {
        loop {
            let c = self.get();
            if c != '<' as i32 {
                return c;
            }
            self.read_name(buf);
            let starts = |p: &str| {
                let p: Vec<u16> = p.encode_utf16().collect();
                buf.starts_with(&p)
            };
            if starts("!--") {
                loop {
                    let cont = self.get() != '-' as i32
                        || self.get() != '-' as i32
                        || self.get() != '>' as i32;
                    if !(cont && !self.eof) {
                        break;
                    }
                }
            } else if buf.first() == Some(&('?' as u16)) {
                loop {
                    let cont = self.get() != '?' as i32 || self.get() != '>' as i32;
                    if !(cont && !self.eof) {
                        break;
                    }
                }
            } else if buf.first() == Some(&('!' as u16)) {
                let mut h = 0;
                while !self.eof && h >= 0 {
                    let c = self.get();
                    if c == '>' as i32 {
                        h -= 1;
                    }
                    if c == '<' as i32 {
                        h += 1;
                    }
                }
            } else {
                return 0;
            }
        }
    }

    // ---- element level -----------------------------------------------

    fn new_elem(&mut self, name: &str, has_parent: bool) -> Elem {
        if has_parent {
            match name {
                "cell" => Elem::Cell(Box::new(LegacyCellElem::new(CELL_CELL))),
                "foundation" => Elem::Cell(Box::new(LegacyCellElem::new(CELL_FOUNDATION))),
                "tableau" => Elem::Cell(Box::new(LegacyCellElem::new(CELL_TABLEAU))),
                "reserve" => Elem::Cell(Box::new(LegacyCellElem::new(CELL_RESERVE))),
                "stock" => Elem::Cell(Box::new(LegacyCellElem::new(CELL_STOCK))),
                "waste" => Elem::Cell(Box::new(LegacyCellElem::new(CELL_WASTE))),
                "init" => Elem::Rule(RuleSlot::Start, 0),
                "out" => Elem::Rule(RuleSlot::Out, 0),
                "same" => Elem::Rule(RuleSlot::Same, 0),
                "prev" => Elem::Rule(RuleSlot::Prev, 0),
                "game" => Elem::Game(Box::new(LegacyGame::new())),
                _ => {
                    self.error(None, format!("Unknown element <{name}>"));
                    Elem::Other
                }
            }
        } else if name == "xmsol" {
            Elem::Xmsol(Vec::new())
        } else {
            Elem::Other
        }
    }

    fn parse_elem(&mut self, name: &[u16], has_parent: bool) -> Elem {
        let name_s = to_string(name);
        let mut elem = self.new_elem(&name_s, has_parent);
        self.stack.push(name_s);
        if self.stack.len() > MAX_DEPTH {
            self.error(None, "Elements nested too deeply");
            self.pos = self.chars.len();
            self.eof = true;
        }
        let mut text: Vec<u16> = Vec::new();
        let mut buf: Vec<u16> = Vec::new();
        let mut buf2: Vec<u16> = Vec::new();
        let mut empty_element = false;

        // attributes
        loop {
            self.skip_spaces();
            self.read_name(&mut buf);
            self.skip_spaces();
            let c = self.get();
            if buf.is_empty() {
                if c == '>' as i32 || c == EOF {
                    break;
                }
                if c == '/' as i32 {
                    empty_element = true;
                    break;
                }
            }
            if c != '=' as i32 {
                self.error(None, "= expected after attribute name");
                self.unget(c);
            } else {
                self.skip_spaces();
                self.read_str(&mut buf2);
                let (n, v) = (to_string(&buf), to_string(&buf2));
                self.add_attr(&mut elem, &n, &v);
            }
        }

        // child elements and text
        if !empty_element {
            loop {
                let c = self.read_tag(&mut buf);
                if c != 0 {
                    if c == EOF {
                        break;
                    }
                    let v = if c == '&' as i32 { self.read_amp() } else { c };
                    text.push(v as u16);
                } else {
                    if buf.is_empty() {
                        let c = self.get();
                        if c == '/' as i32 {
                            self.read_name(&mut buf);
                            if to_string(&buf) != *self.stack.last().unwrap() {
                                self.error(None, "end tag mismatch");
                            }
                            break;
                        }
                    }
                    let child_name = buf.clone();
                    let child = self.parse_elem(&child_name, true);
                    self.add_child(&mut elem, child);
                }
            }
        }
        self.read_end_bracket();
        let text = to_string(&text);
        self.set_text(&mut elem, &text);
        self.stack.pop();
        elem
    }

    /// Parse the whole document; returns the games of the `<xmsol>` root.
    pub fn parse(&mut self) -> Vec<LegacyGame> {
        let mut buf: Vec<u16> = Vec::new();
        loop {
            let c = self.read_tag(&mut buf);
            if c == 0 && !buf.is_empty() {
                let name = buf.clone();
                return match self.parse_elem(&name, false) {
                    Elem::Xmsol(g) => g,
                    _ => Vec::new(),
                };
            }
            if c != ' ' as i32 && c != '\n' as i32 && c != '\t' as i32 {
                return Vec::new();
            }
        }
    }

    fn add_child(&mut self, parent: &mut Elem, child: Elem) {
        match (parent, child) {
            (Elem::Xmsol(games), Elem::Game(mut g)) => {
                if g.check() {
                    games.push(*g);
                }
            }
            (Elem::Game(g), Elem::Cell(c)) => g.cells.push(*c),
            (Elem::Cell(c), Elem::Rule(slot, rule)) => match slot {
                RuleSlot::Start => c.cell.start_rule = rule,
                RuleSlot::Out => c.cell.out_rule = rule,
                RuleSlot::Same => c.cell.same_rule = rule,
                RuleSlot::Prev => c.cell.prev_rule = rule,
            },
            _ => {}
        }
    }

    fn set_text(&mut self, elem: &mut Elem, text: &str) {
        match elem {
            Elem::Cell(c) => {
                let (rule, mask) = self.parse_rule(text);
                c.cell.in_rule = (c.cell.in_rule & !mask) | rule;
            }
            Elem::Rule(_, r) => {
                *r = self.parse_rule(text).0;
            }
            _ => {}
        }
    }

    /// `parseRule`: returns (rule bits, mask of the fields that were set).
    fn parse_rule(&mut self, s: &str) -> (i32, i32) {
        let mut mask = 0;
        let mut rule = 0;
        for word in s.split([' ', '\t', '\n']).filter(|w| !w.is_empty()) {
            match WORDS.iter().find(|w| w.name == word) {
                None => self.error(None, format!("Unknown word `{word}`")),
                Some(w) => {
                    rule |= w.value << w.rot;
                    if mask & w.mask != 0 {
                        self.error(None, format!("Rules overlap at `{word}`"));
                    }
                    mask |= w.mask;
                }
            }
        }
        (rule, mask)
    }

    fn add_attr(&mut self, elem: &mut Elem, name: &str, value: &str) {
        match elem {
            Elem::Game(g) => self.game_attr(g, name, value),
            Elem::Cell(c) => self.cell_attr(c, name, value),
            _ => {}
        }
    }

    fn game_attr(&mut self, g: &mut LegacyGame, attr: &str, value: &str) {
        let i = atoi(value);
        match attr {
            "name" => g.name = value.to_string(),
            "decks" => g.decks = i,
            "autoplay" => g.autoplay = i,
            "pair" => {
                g.pair = i;
                match value {
                    "suit" => g.pair = PAIR_SUIT,
                    "rank" => g.pair = PAIR_RANK,
                    "rankcolor" => g.pair = PAIR_RANKCOLOR,
                    _ => {}
                }
            }
            "suit" => {
                g.suit = 0;
                for c in value.chars() {
                    g.suit |= match c {
                        's' => 1 << 3,
                        'c' => 1 << 2,
                        'h' => 1,
                        'd' => 1 << 1,
                        _ => 0,
                    };
                }
            }
            "rank" => {
                g.rank = 0;
                let v: Vec<char> = value.chars().collect();
                let mut k = 0;
                while k < v.len() {
                    let mut bit = 0;
                    let c = v[k];
                    if c == 'a' {
                        bit = 1;
                    }
                    if ('2'..='9').contains(&c) {
                        bit = 1 << (c as i32 - '0' as i32 - 1);
                    }
                    if c == '1' && v.get(k + 1) == Some(&'0') {
                        bit = 1 << 9;
                        k += 1;
                    }
                    match c {
                        'j' => bit = 1 << 10,
                        'q' => bit = 1 << 11,
                        'k' => bit = 1 << 12,
                        _ => {}
                    }
                    g.rank |= bit;
                    k += 1;
                }
            }
            _ => self.error(Some(attr), "Unknown attribute"),
        }
    }

    fn cell_attr(&mut self, e: &mut LegacyCellElem, name: &str, value: &str) {
        let i = atoi(value);
        let c = &mut e.cell;
        match name {
            "x" => c.x = i,
            "y" => c.y = i,
            "w" => e.w = i,
            "h" => e.h = i,
            "repeat" => e.repeat = i,
            "lines" => {
                if i == 0 {
                    self.error(
                        Some(name),
                        "lines must not be 0 (the original program would crash)",
                    );
                }
                e.lines = i;
            }
            "count" => c.start_count = i,
            "max" => c.max_count = i,
            "autoplay" => {
                c.autoplay = i;
                if value == "base" {
                    c.autoplay = AUTO_BASE;
                }
            }
            "deal" => {
                c.deal = i;
                match value {
                    "fill" => {
                        c.deal = DEAL_FILL;
                        if c.fill == 0 {
                            c.fill = 1;
                        }
                    }
                    "gaps" => c.deal = DEAL_GAPS,
                    "bottomtotop" => c.deal = DEAL_BOTTOMTOTOP,
                    "max" => c.deal = DEAL_MAX,
                    "start" => c.deal = DEAL_START,
                    "start1" => c.deal = DEAL_START1,
                    "start_col" => c.deal = DEAL_START_COL,
                    _ => {}
                }
            }
            "fill" => c.fill = i,
            "redeal" => {
                c.redeal = i;
                if value == "inf" {
                    c.redeal = REDEAL_INF;
                }
            }
            "shuffle" => {
                if value == "rand" {
                    c.shuffle = SHUFFLE_RAND;
                }
            }
            "dir" => match value {
                "left" => c.dir = DIR_LEFT,
                "right" => c.dir = DIR_RIGHT,
                "up" => c.dir = DIR_UP,
                "down" => c.dir = DIR_DOWN,
                "no" => c.dir = DIR_NO,
                _ => {}
            },
            "spacing" => c.spacing = i,
            "prev" => {
                c.prev_dir = i;
                match value {
                    "left" => c.prev_dir = PREV_LEFT,
                    "right" => c.prev_dir = PREV_RIGHT,
                    "up" => c.prev_dir = PREV_UP,
                    "down" => c.prev_dir = PREV_DOWN,
                    _ => {}
                }
            }
            "hide" => {
                c.hide_style = i;
                match value {
                    "all" => c.hide_style = HIDE_ALL,
                    "odd" => c.hide_style = HIDE_ODD,
                    "even" => c.hide_style = HIDE_EVEN,
                    _ => {}
                }
            }
            "onhid" => match value {
                "any" => c.onhid = ONHID_ANY,
                "k" => c.onhid = ONHID_K,
                _ => {}
            },
            "shape" => match value {
                "incr" => c.shape = SHAPE_INCR,
                "decr" => c.shape = SHAPE_DECR,
                "incr2" => c.shape = SHAPE_INCR2,
                "decr2" => c.shape = SHAPE_DECR2,
                "pyramid" => c.shape = SHAPE_PYRAMID,
                "braid" => c.shape = SHAPE_BRAID,
                "bind" => c.shape = SHAPE_BIND,
                "left" => c.shape = SHAPE_LEFT,
                "right" => c.shape = SHAPE_RIGHT,
                "center" => c.shape = SHAPE_CENTER,
                "side" => c.shape = SHAPE_SIDE,
                "first" => c.shape = SHAPE_FIRST,
                "last" => c.shape = SHAPE_LAST,
                _ => {}
            },
            "under" | "under2" => {
                // `under2` is blockedBy[0], `under` is blockedBy[1].
                let idx = usize::from(name == "under");
                let mut b = i;
                match value {
                    "next" => b = UNDER_NEXT,
                    "next+1" => b = UNDER_NEXT1,
                    "waste" => b = UNDER_WASTE,
                    _ => {}
                }
                c.blocked_by[idx] = b;
            }
            "show" => c.max_show = i,
            _ => self.error(Some(name), "Unknown attribute"),
        }
    }
}
