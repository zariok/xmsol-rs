//! Split an SVG sheet of playing cards into one SVG per card.
//!
//! `svg-cards regions <sheet.svg>` lists the card outlines it finds.
//! `svg-cards split <sheet.svg> <out-dir> <layout>` writes one file per card; `layout` names
//! the grid rows top to bottom, e.g. `club,heart,spade,diamond,jokers:joker-1,joker-2`.
//!
//! Cards are found by rendering the sheet and taking the outline of each opaque island. Each
//! card file keeps only the sheet's elements that reach into that card (their original XML,
//! byte for byte) and the definitions they use, with the viewBox set to the card.

use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;

use resvg::tiny_skia;
use resvg::usvg::{self, Node};

#[derive(Clone, Copy, Debug, PartialEq)]
struct Box2 {
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
}

impl Box2 {
    fn w(&self) -> f32 {
        self.x1 - self.x0
    }
    fn h(&self) -> f32 {
        self.y1 - self.y0
    }
    fn union(self, o: Box2) -> Box2 {
        Box2 {
            x0: self.x0.min(o.x0),
            y0: self.y0.min(o.y0),
            x1: self.x1.max(o.x1),
            y1: self.y1.max(o.y1),
        }
    }
    fn intersects(&self, o: &Box2) -> bool {
        self.x0 < o.x1 && o.x0 < self.x1 && self.y0 < o.y1 && o.y0 < self.y1
    }
    fn contains(&self, o: &Box2) -> bool {
        o.x0 >= self.x0 && o.x1 <= self.x1 && o.y0 >= self.y0 && o.y1 <= self.y1
    }
    fn grow(&self, d: f32) -> Box2 {
        Box2 {
            x0: self.x0 - d,
            y0: self.y0 - d,
            x1: self.x1 + d,
            y1: self.y1 + d,
        }
    }
}

fn from_rect(r: usvg::Rect) -> Box2 {
    Box2 {
        x0: r.left(),
        y0: r.top(),
        x1: r.right(),
        y1: r.bottom(),
    }
}

struct Sheet {
    text: String,
    /// viewBox origin and size, in user units
    vb: [f32; 4],
    tree: usvg::Tree,
}

/// Parse the sheet with its root width/height removed, so usvg's canvas is the viewBox
/// (bounding boxes are then user units, offset by the viewBox origin).
fn load(path: &str) -> Sheet {
    let text = with_temp_ids(&std::fs::read_to_string(path).expect("read sheet"));
    let doc = roxmltree::Document::parse_with_options(
        &text,
        roxmltree::ParsingOptions {
            allow_dtd: true,
            ..Default::default()
        },
    )
    .expect("parse sheet");
    let root = doc.root_element();
    let vb: Vec<f32> = root
        .attribute("viewBox")
        .expect("sheet has a viewBox")
        .split([' ', ','])
        .filter(|s| !s.is_empty())
        .map(|s| s.parse().unwrap())
        .collect();
    let mut stripped = text.clone();
    for a in ["width", "height"] {
        if let Some(at) = root
            .attributes()
            .find(|x| x.name() == a && x.namespace().is_none())
        {
            let r = at.range();
            let n = r.len();
            stripped.replace_range(r, &" ".repeat(n));
        }
    }
    let mut opt = usvg::Options::default();
    opt.fontdb_mut().load_system_fonts();
    let tree = usvg::Tree::from_str(&stripped, &opt).expect("usvg parse");
    Sheet {
        text,
        vb: [vb[0], vb[1], vb[2], vb[3]],
        tree,
    }
}

fn alpha_min() -> u8 {
    std::env::var("SVG_CARDS_ALPHA")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(200)
}

const TEMP_ID: &str = "__svgcards";

/// Give every element without an id a temporary one, so usvg's boxes can be matched to the
/// XML. They are removed again from the card files.
fn with_temp_ids(text: &str) -> String {
    let doc = roxmltree::Document::parse_with_options(
        text,
        roxmltree::ParsingOptions {
            allow_dtd: true,
            ..Default::default()
        },
    )
    .expect("parse sheet");
    let mut at: Vec<usize> = doc
        .descendants()
        .filter(|n| n.is_element() && n.attribute("id").is_none())
        .map(|n| {
            n.range().start
                + 1
                + text[n.range().start + 1..]
                    .find(|c: char| c.is_whitespace() || c == '/' || c == '>')
                    .unwrap()
        })
        .collect();
    at.sort_unstable();
    let mut out = String::with_capacity(text.len() + at.len() * 24);
    let mut last = 0;
    for (i, p) in at.into_iter().enumerate() {
        out.push_str(&text[last..p]);
        let _ = write!(out, " id=\"{TEMP_ID}{i}\"");
        last = p;
    }
    out.push_str(&text[last..]);
    out
}

fn strip_temp_ids(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    let pat = format!(" id=\"{TEMP_ID}");
    while let Some(p) = rest.find(&pat) {
        out.push_str(&rest[..p]);
        let after = &rest[p + pat.len()..];
        rest = &after[after.find('"').unwrap() + 1..];
    }
    out.push_str(rest);
    out
}

/// Card outlines: islands of opaque pixels in a render of the sheet, biggest first merged.
fn regions(sheet: &Sheet) -> Vec<Box2> {
    // render everything drawn, which may reach outside the viewBox
    let all = from_rect(sheet.tree.root().abs_layer_bounding_box().to_rect());
    let target = 6000.0;
    let k = target / all.w().max(all.h());
    let (w, h) = ((all.w() * k).ceil() as usize, (all.h() * k).ceil() as usize);
    let mut pm = tiny_skia::Pixmap::new(w as u32, h as u32).unwrap();
    resvg::render(
        &sheet.tree,
        tiny_skia::Transform::from_translate(-all.x0, -all.y0).post_scale(k, k),
        &mut pm.as_mut(),
    );
    let (ox, oy) = (all.x0 + sheet.vb[0], all.y0 + sheet.vb[1]);
    let alpha: Vec<bool> = pm
        .pixels()
        .iter()
        .map(|p| p.alpha() > alpha_min())
        .collect();
    let mut seen = vec![false; w * h];
    let mut boxes = Vec::new();
    let mut stack = Vec::new();
    for start in 0..w * h {
        if !alpha[start] || seen[start] {
            continue;
        }
        let (mut x0, mut y0, mut x1, mut y1) = (usize::MAX, usize::MAX, 0, 0);
        let mut n = 0usize;
        seen[start] = true;
        stack.push(start);
        while let Some(i) = stack.pop() {
            let (x, y) = (i % w, i / w);
            n += 1;
            x0 = x0.min(x);
            y0 = y0.min(y);
            x1 = x1.max(x);
            y1 = y1.max(y);
            let mut go = |j: usize| {
                if alpha[j] && !seen[j] {
                    seen[j] = true;
                    stack.push(j);
                }
            };
            if x > 0 {
                go(i - 1);
            }
            if x + 1 < w {
                go(i + 1);
            }
            if y > 0 {
                go(i - w);
            }
            if y + 1 < h {
                go(i + w);
            }
        }
        if n > 50 {
            boxes.push(Box2 {
                x0: x0 as f32 / k + ox,
                y0: y0 as f32 / k + oy,
                x1: (x1 + 1) as f32 / k + ox,
                y1: (y1 + 1) as f32 / k + oy,
            });
        }
    }
    // Keep the card-sized islands: the most common size, within 3 %.
    boxes.sort_by(|a, b| (b.w() * b.h()).total_cmp(&(a.w() * a.h())));
    let outer: Vec<Box2> = boxes
        .iter()
        .filter(|b| !boxes.iter().any(|o| o != *b && o.grow(0.5).contains(b)))
        .copied()
        .collect();
    if std::env::var("SVG_CARDS_DEBUG").is_ok() {
        for b in &outer {
            eprintln!(
                "island x {:8.2} y {:8.2} w {:7.2} h {:7.2}",
                b.x0,
                b.y0,
                b.w(),
                b.h()
            );
        }
    }
    let close = |a: f32, b: f32| (a - b).abs() <= 0.03 * a.max(b);
    let (mut best, mut best_n) = (outer[0], 0);
    for c in &outer {
        let n = outer
            .iter()
            .filter(|b| close(b.w(), c.w()) && close(b.h(), c.h()))
            .count();
        if n > best_n {
            (best, best_n) = (*c, n);
        }
    }
    let mut cards: Vec<Box2> = outer
        .into_iter()
        .filter(|b| close(b.w(), best.w()) && close(b.h(), best.h()))
        .collect();
    // one size for all: the median, centred on each island
    let mid = |mut v: Vec<f32>| {
        v.sort_by(f32::total_cmp);
        v[v.len() / 2]
    };
    let (cw, ch) = (
        mid(cards.iter().map(Box2::w).collect()),
        mid(cards.iter().map(Box2::h).collect()),
    );
    for c in &mut cards {
        let (cx, cy) = ((c.x0 + c.x1) * 0.5, (c.y0 + c.y1) * 0.5);
        *c = Box2 {
            x0: cx - cw * 0.5,
            y0: cy - ch * 0.5,
            x1: cx + cw * 0.5,
            y1: cy + ch * 0.5,
        };
    }
    // reading order: rows by centre y, then x
    cards.sort_by(|a, b| a.y0.total_cmp(&b.y0));
    let mut rows: Vec<Vec<Box2>> = Vec::new();
    for c in cards {
        match rows.last_mut() {
            Some(r) if (c.y0 - r[0].y0).abs() < best.h() * 0.5 => r.push(c),
            _ => rows.push(vec![c]),
        }
    }
    rows.iter_mut()
        .for_each(|r| r.sort_by(|a, b| a.x0.total_cmp(&b.x0)));
    rows.into_iter().flatten().collect()
}

/// Bounding boxes (user units) of every element usvg kept, by id.
fn boxes_by_id(sheet: &Sheet) -> HashMap<String, Box2> {
    fn walk(g: &usvg::Group, off: (f32, f32), out: &mut HashMap<String, Box2>) {
        for n in g.children() {
            let b = match n {
                Node::Group(g) => g.abs_layer_bounding_box().to_rect(),
                Node::Path(p) => p.abs_stroke_bounding_box(),
                Node::Image(i) => i.abs_bounding_box(),
                Node::Text(t) => t.abs_stroke_bounding_box(),
            };
            let b = from_rect(b);
            let b = Box2 {
                x0: b.x0 + off.0,
                y0: b.y0 + off.1,
                x1: b.x1 + off.0,
                y1: b.y1 + off.1,
            };
            if !n.id().is_empty() {
                out.entry(n.id().to_owned())
                    .and_modify(|e| *e = e.union(b))
                    .or_insert(b);
            }
            if let Node::Group(g) = n {
                walk(g, off, out);
            }
        }
    }
    let mut out = HashMap::new();
    walk(sheet.tree.root(), (sheet.vb[0], sheet.vb[1]), &mut out);
    out
}

fn is_svg(n: &roxmltree::Node, name: &str) -> bool {
    n.is_element() && n.tag_name().name() == name && n.tag_name().namespace() == Some(SVG_NS)
}

const SVG_NS: &str = "http://www.w3.org/2000/svg";

/// Box of an element: its own (if usvg kept it) or its children's.
fn elem_box(
    n: roxmltree::Node,
    ids: &HashMap<String, Box2>,
    memo: &mut HashMap<roxmltree::NodeId, Option<Box2>>,
) -> Option<Box2> {
    if let Some(b) = memo.get(&n.id()) {
        return *b;
    }
    let own = n.attribute("id").and_then(|id| ids.get(id)).copied();
    let b = own.or_else(|| {
        n.children()
            .filter(|c| c.is_element())
            .filter_map(|c| elem_box(c, ids, memo))
            .reduce(Box2::union)
    });
    memo.insert(n.id(), b);
    b
}

/// Copy the parts of `n` that reach into `card` to `out` (original bytes).
fn emit(
    text: &str,
    n: roxmltree::Node,
    card: &Box2,
    ids: &HashMap<String, Box2>,
    memo: &mut HashMap<roxmltree::NodeId, Option<Box2>>,
    out: &mut String,
) {
    if !n.is_element() {
        if n.is_text() {
            out.push_str(&text[n.range()]);
        }
        return;
    }
    let ns = n.tag_name().namespace();
    if ns != Some(SVG_NS) && ns.is_some() {
        return; // sodipodi:namedview, metadata payloads ...
    }
    let name = n.tag_name().name();
    if matches!(name, "defs" | "metadata" | "title" | "desc") {
        return;
    }
    let b = elem_box(n, ids, memo);
    match b {
        None => {
            // nothing renderable that usvg kept: skip empty groups, keep anything else as is
            if name == "g" || name == "text" {
                return;
            }
            out.push_str(&text[n.range()]);
        }
        Some(b) if !b.intersects(card) => {}
        Some(b) if card.grow(card.w() * 0.002).contains(&b) => out.push_str(&text[n.range()]),
        Some(_) => {
            let kids: Vec<_> = n.children().collect();
            if !kids.iter().any(|c| c.is_element())
                || matches!(name, "text" | "clipPath" | "mask" | "pattern")
            {
                out.push_str(&text[n.range()]);
                return;
            }
            let r = n.range();
            let open_end = kids[0].range().start;
            let close_start = kids.last().unwrap().range().end;
            out.push_str(&text[r.start..open_end]);
            for c in kids {
                emit(text, c, card, ids, memo, out);
            }
            out.push_str(&text[close_start..r.end]);
        }
    }
}

/// ids referenced by `url(#id)` and `href="#id"` in `s`
fn refs(s: &str) -> HashSet<String> {
    let mut out = HashSet::new();
    for pat in ["url(#", "href=\"#", "href='#"] {
        let mut i = 0;
        while let Some(p) = s[i..].find(pat) {
            let st = i + p + pat.len();
            let end = s[st..].find([')', '"', '\'']).map_or(s.len(), |e| st + e);
            out.insert(s[st..end].to_owned());
            i = end;
        }
    }
    out
}

fn write_card(
    sheet: &Sheet,
    doc: &roxmltree::Document,
    card: &Box2,
    ids: &HashMap<String, Box2>,
    credit: &str,
) -> String {
    let text = &sheet.text;
    let root = doc.root_element();
    let mut memo = HashMap::new();
    let mut body = String::new();
    for c in root.children() {
        emit(text, c, card, ids, &mut memo, &mut body);
    }
    // definitions: every element with an id inside any <defs>, kept if (transitively) used
    let mut defs: HashMap<&str, roxmltree::Node> = HashMap::new();
    for d in doc.descendants().filter(|n| is_svg(n, "defs")) {
        for c in d.children().filter(|c| c.is_element()) {
            if let Some(id) = c.attribute("id") {
                defs.insert(id, c);
            }
        }
    }
    let mut want: Vec<String> = refs(&body).into_iter().collect();
    let mut keep: HashSet<String> = HashSet::new();
    while let Some(id) = want.pop() {
        if let Some(n) = defs.get(id.as_str())
            && keep.insert(id)
        {
            want.extend(refs(&text[n.range()]));
        }
    }
    let mut kept: Vec<roxmltree::Node> = keep
        .iter()
        .filter_map(|id| defs.get(id.as_str()).copied())
        .collect();
    kept.sort_by_key(|n| n.range().start);

    let mut out = String::new();
    out.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    let _ = writeln!(out, "<!-- {credit} -->");
    let mut ns_attrs = String::new();
    for ns in root.namespaces() {
        match ns.name() {
            None => {}
            Some(p) => {
                let _ = write!(ns_attrs, " xmlns:{p}=\"{}\"", ns.uri());
            }
        }
    }
    // pixel-size card at the sheet's own scale; the game scales it anyway
    let _ = writeln!(
        out,
        "<svg xmlns=\"{SVG_NS}\"{ns_attrs} version=\"1.1\" width=\"{w:.3}\" height=\"{h:.3}\" viewBox=\"{x:.3} {y:.3} {w:.3} {h:.3}\">",
        x = card.x0,
        y = card.y0,
        w = card.w(),
        h = card.h()
    );
    if !kept.is_empty() {
        out.push_str("<defs>\n");
        for n in kept {
            out.push_str(&text[n.range()]);
            out.push('\n');
        }
        out.push_str("</defs>\n");
    }
    out.push_str(body.trim());
    out.push_str("\n</svg>\n");
    let out = strip_temp_ids(&out);
    if out.contains("<text") {
        flatten_text(&out, credit)
    } else {
        out
    }
}

/// Re-save a card through usvg, which turns text into paths (the game draws no fonts).
fn flatten_text(svg: &str, credit: &str) -> String {
    let mut opt = usvg::Options::default();
    opt.fontdb_mut().load_system_fonts();
    let tree = usvg::Tree::from_str(svg, &opt).expect("re-parse card");
    let body = tree.to_string(&usvg::WriteOptions::default());
    let body = body.trim_start_matches(|c| c != '<');
    let body = body
        .strip_prefix("<?xml")
        .map_or(body, |b| &b[b.find("?>").unwrap() + 2..]);
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!-- {credit} -->\n{}",
        body.trim_start()
    )
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    match a.get(1).map(String::as_str) {
        Some("regions") => {
            let sheet = load(&a[2]);
            for (i, b) in regions(&sheet).iter().enumerate() {
                println!(
                    "{i:3}: x {:9.2} y {:9.2}  w {:8.2} h {:8.2}",
                    b.x0,
                    b.y0,
                    b.w(),
                    b.h()
                );
            }
        }
        Some("split") => {
            let (path, dir, layout) = (&a[2], &a[3], &a[4]);
            let credit = a.get(5).cloned().unwrap_or_default();
            let sheet = load(path);
            let doc = roxmltree::Document::parse_with_options(
                &sheet.text,
                roxmltree::ParsingOptions {
                    allow_dtd: true,
                    ..Default::default()
                },
            )
            .unwrap();
            let cards = regions(&sheet);
            let ids = boxes_by_id(&sheet);
            // names in reading order from the layout rows
            let mut names = Vec::new();
            for row in layout.split(';') {
                if let Some(list) = row.strip_prefix("names:") {
                    names.extend(list.split(',').map(str::to_owned));
                } else {
                    // `suit` = A..K, `suit@10` = the first 10 ranks
                    let (suit, n) = row
                        .split_once('@')
                        .map_or((row, 13), |(s, n)| (s, n.parse().unwrap()));
                    for r in [
                        "a", "2", "3", "4", "5", "6", "7", "8", "9", "10", "j", "q", "k",
                    ]
                    .iter()
                    .take(n)
                    {
                        names.push(format!("{suit}-{r}"));
                    }
                }
            }
            std::fs::create_dir_all(dir).unwrap();
            let mut total = 0;
            for (card, name) in cards.iter().zip(&names) {
                if name == "-" {
                    continue;
                }
                let svg = write_card(&sheet, &doc, card, &ids, &credit);
                total += svg.len();
                std::fs::write(format!("{dir}/{name}.svg"), svg).unwrap();
            }
            println!(
                "{} cards found, {} names, {} KiB written",
                cards.len(),
                names.len(),
                total / 1024
            );
        }
        _ => eprintln!(
            "usage: svg-cards regions <sheet.svg> | split <sheet.svg> <out-dir> <layout> [credit]"
        ),
    }
}
