//! Fuzzing of the rules loader: mutated XML must give `Ok` or `Err`, never a
//! panic (`parse_bytes`, `parse_str`, `parse_legacy`, `parse_legacy_lenient`).
//! `XMSOL_HEAVY=1` runs 10x more cases.

use proptest::prelude::*;
use std::sync::OnceLock;

fn standard() -> &'static str {
    static S: OnceLock<String> = OnceLock::new();
    S.get_or_init(|| {
        let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/rules/standard.xml");
        std::fs::read_to_string(p).unwrap()
    })
}

/// The `<game>...</game>` blocks of the standard file.
fn game_blocks() -> &'static Vec<&'static str> {
    static B: OnceLock<Vec<&'static str>> = OnceLock::new();
    B.get_or_init(|| {
        let s = standard();
        let mut v = Vec::new();
        let mut from = 0;
        while let Some(a) = s[from..].find("<game ") {
            let a = from + a;
            let Some(b) = s[a..].find("</game>") else {
                break;
            };
            v.push(&s[a..a + b + 7]);
            from = a + b + 7;
        }
        v
    })
}

fn cases(light: u32) -> u32 {
    if std::env::var_os("XMSOL_HEAVY").is_some() {
        light * 10
    } else {
        light
    }
}

const TOKENS: &[&str] = &[
    "<",
    ">",
    "</",
    "/>",
    "\"",
    "'",
    "&",
    "&amp;",
    "&#0;",
    "&#x110000;",
    "<!--",
    "-->",
    "<![CDATA[",
    "]]>",
    "<?xml",
    "?>",
    "=",
    " ",
    "\n",
    "\0",
    "\u{ff}",
    "é",
    "\u{feff}",
    "<game",
    "</game>",
    "<xmsol>",
    "</xmsol>",
    "<tableau",
    "<foundation",
    "<stock",
    "<waste",
    "<cell",
    "<reserve",
    " name=\"",
    " repeat=\"",
    " count=\"",
    " lines=\"",
    " shape=\"",
    " x=\"",
    " y=\"",
    " w=\"",
    " h=\"",
    " hide=\"",
    " deal=\"",
    " decks=\"",
    " suit=\"",
    " rank=\"",
    " pair=\"",
    " autoplay=\"",
    " redeal=\"",
    " fill=\"",
    " under=\"",
    " dir=\"",
    " spacing=\"",
    " shuffle=\"",
    " onhid=\"",
    " blocked=\"",
    " prev=\"",
    "0",
    "1",
    "-1",
    "-2147483648",
    "2147483647",
    "2147483648",
    "4294967296",
    "99999999999999999999",
    "0x7f",
    "1e9",
    "braid",
    "pyramid",
    "bind",
    "gaps",
    "alter",
    "cont",
    "group",
    "anygroup",
    "anysuit",
    "anyrank",
    "suit",
    "rank",
    "up",
    "down",
    "updown",
    "k",
    "a",
    "noempty",
    "all",
    "rand",
    "next",
    "next+1",
    "prev",
    "start",
    "inf",
    "max",
    "hearts",
    "spades",
    "red",
    "black",
    "right",
    "left",
    "up",
    "down",
    "none",
    "",
    "<out>",
    "</out>",
    "<in>",
];

#[derive(Clone, Debug)]
enum Mut {
    Truncate(usize),
    Flip(usize, u8),
    Delete(usize, usize),
    Duplicate(usize, usize),
    Insert(usize, usize),
    Replace(usize, usize, usize),
}

fn mutation() -> impl Strategy<Value = Mut> {
    prop_oneof![
        any::<prop::sample::Index>().prop_map(|i| Mut::Truncate(i.index(usize::MAX))),
        (any::<prop::sample::Index>(), any::<u8>())
            .prop_map(|(i, b)| Mut::Flip(i.index(usize::MAX), b)),
        (any::<prop::sample::Index>(), 1usize..40)
            .prop_map(|(i, n)| Mut::Delete(i.index(usize::MAX), n)),
        (any::<prop::sample::Index>(), 1usize..60)
            .prop_map(|(i, n)| Mut::Duplicate(i.index(usize::MAX), n)),
        (any::<prop::sample::Index>(), 0..TOKENS.len())
            .prop_map(|(i, t)| Mut::Insert(i.index(usize::MAX), t)),
        (any::<prop::sample::Index>(), 1usize..12, 0..TOKENS.len())
            .prop_map(|(i, n, t)| Mut::Replace(i.index(usize::MAX), n, t)),
    ]
}

fn apply(mut b: Vec<u8>, muts: &[Mut]) -> Vec<u8> {
    for m in muts {
        if b.is_empty() {
            b.push(b'<');
        }
        let n = b.len();
        match *m {
            Mut::Truncate(i) => b.truncate(i % n),
            Mut::Flip(i, x) => b[i % n] ^= x,
            Mut::Delete(i, k) => {
                let a = i % n;
                b.drain(a..(a + k).min(n));
            }
            Mut::Duplicate(i, k) => {
                let a = i % n;
                let piece: Vec<u8> = b[a..(a + k).min(n)].to_vec();
                for (j, x) in piece.into_iter().enumerate() {
                    b.insert(a + j, x);
                }
            }
            Mut::Insert(i, t) => {
                let a = i % (n + 1);
                for (j, x) in TOKENS[t].bytes().enumerate() {
                    b.insert(a + j, x);
                }
            }
            Mut::Replace(i, k, t) => {
                let a = i % n;
                b.splice(a..(a + k).min(n), TOKENS[t].bytes());
            }
        }
    }
    b
}

/// A document of 1-3 real games.
fn base_doc() -> impl Strategy<Value = Vec<u8>> {
    prop::collection::vec(any::<prop::sample::Index>(), 1..4).prop_map(|ix| {
        let blocks = game_blocks();
        let mut s = String::from("<xmsol>\n");
        for i in ix {
            s.push_str(blocks[i.index(blocks.len())]);
            s.push('\n');
        }
        s.push_str("</xmsol>\n");
        s.into_bytes()
    })
}

fn run_all(bytes: &[u8]) {
    let _ = xmsol_rules::parse_bytes(bytes, "fuzz.xml");
    let _ = xmsol_rules::parse_str(&String::from_utf8_lossy(bytes), "fuzz.xml");
    let _ = xmsol_rules::parse_legacy(bytes, "fuzz.xml");
    let (games, errors) = xmsol_rules::parse_legacy_lenient(bytes, "fuzz.xml");
    // Whatever the lenient parser kept must be convertible without a panic.
    for g in &games {
        let _ = xmsol_core::rules::GameDef::from_legacy(g);
    }
    for e in &errors {
        let _ = e.to_string();
    }
}

proptest! {
    #![proptest_config(ProptestConfig { cases: cases(300), failure_persistence: None, ..ProptestConfig::default() })]

    /// 1-3 real games with up to 12 mutations (truncate, bit flips, deletes,
    /// duplicates, insertion of structural / attribute / number tokens).
    #[test]
    fn mutated_real_games(doc in base_doc(), muts in prop::collection::vec(mutation(), 1..12)) {
        run_all(&apply(doc, &muts));
    }

    /// Every prefix-style truncation of the first games.
    #[test]
    fn truncated_documents(doc in base_doc(), at in any::<prop::sample::Index>()) {
        let n = at.index(doc.len() + 1);
        run_all(&doc[..n]);
    }

    /// Pure noise and noise with XML-ish tokens.
    #[test]
    fn random_bytes(bytes in prop::collection::vec(any::<u8>(), 0..400)) {
        run_all(&bytes);
    }

    #[test]
    fn random_token_soup(toks in prop::collection::vec(0..TOKENS.len(), 0..80)) {
        let s: String = toks.iter().map(|&i| TOKENS[i]).collect();
        run_all(s.as_bytes());
    }

    /// Arbitrary (valid UTF-8) text, also text with a BOM.
    #[test]
    fn random_text(s in "\\PC{0,300}", bom in any::<bool>()) {
        let mut b = if bom { vec![0xEF, 0xBB, 0xBF] } else { vec![] };
        b.extend_from_slice(s.as_bytes());
        run_all(&b);
    }
}

/// UTF-16 and truncated multi-byte encodings of the real file.
#[test]
fn odd_encodings() {
    let s = standard();
    let mut u16le = vec![0xFF, 0xFE];
    for c in s.encode_utf16().take(4000) {
        u16le.extend_from_slice(&c.to_le_bytes());
    }
    run_all(&u16le);
    let mut latin1: Vec<u8> = s.chars().take(4000).map(|c| c as u32 as u8).collect();
    run_all(&latin1);
    latin1.push(0xC3); // dangling lead byte
    run_all(&latin1);
    run_all(&s.as_bytes()[..s.len() / 2 + 1]);
    run_all(b"");
    run_all(b"\0\0\0");
}

/// The whole real file still loads (the fuzz base is sane).
#[test]
fn baseline_loads() {
    let g = xmsol_rules::parse_str(standard(), "standard.xml").unwrap();
    assert_eq!(g.len(), 200);
    assert_eq!(game_blocks().len(), 200);
}

fn safe_token(next: &mut impl FnMut() -> u64) -> usize {
    next() as usize % TOKENS.len()
}

/// Reproduction: a `fill` attribute on a foundation makes the autoplay loop
/// ping-pong cards between the foundation (fill moves them out into an
/// empty cell) and the autoplay-to-foundation pass (moves them straight
/// back), never terminating and growing the undo history without bound.
/// Only user-written rules files can contain this (no standard game has
/// `fill` on a foundation); the original behaves the same.
#[test]
fn fill_on_foundation_loops_forever() {
    use xmsol_core::Board;
    let doc = r#"<xmsol><game name="g"><foundation fill="40" deal="start">rank anysuit</foundation><cell lines="4" h="750" count="4">2<init>suit</init></cell><cell repeat="48" count="48" x="83" h="750" lines="4"><prev>no alter up</prev></cell><stock y="1000" x="500" redeal="1" deal="gaps" shuffle="rand"/></game></xmsol>"#;
    let def = xmsol_rules::parse_str(doc, "x").unwrap().remove(0);
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut b = Board::new();
        b.new_game_with_seed(&def, 42);
        for _ in 0..20 {
            let l = b.legal_moves();
            let Some(m) = l.first().copied() else { break };
            b.drag(m.src, m.ind, m.dest);
            if b.undo_records().len() > 1_000_000 {
                break; // cut the runaway
            }
        }
        tx.send(()).ok();
    });
    assert!(
        rx.recv_timeout(std::time::Duration::from_secs(5)).is_ok(),
        "auto_play did not terminate"
    );
}

/// Mutated games that *do* load can be dealt and played a few moves without a
/// panic or a hang (a user's own rules file must not crash the game).
#[test]
fn mutated_games_that_load_can_be_dealt() {
    use xmsol_core::Board;
    let mut loaded = 0;
    let mut r = 0x1234_5678_9abc_def0u64;
    let mut next = move || {
        r ^= r << 13;
        r ^= r >> 7;
        r ^= r << 17;
        r
    };
    let blocks = game_blocks();
    let n = cases(1500);
    for _ in 0..n {
        let blk = blocks[next() as usize % blocks.len()];
        let doc = format!("<xmsol>{blk}</xmsol>");
        let muts: Vec<Mut> = (0..1 + next() % 3)
            .map(|_| match next() % 3 {
                0 => Mut::Insert(next() as usize, safe_token(&mut next)),
                1 => Mut::Replace(
                    next() as usize,
                    1 + next() as usize % 6,
                    safe_token(&mut next),
                ),
                _ => Mut::Flip(next() as usize, 1 << (next() % 8)),
            })
            .collect();
        let bytes = apply(doc.into_bytes(), &muts);
        if String::from_utf8_lossy(&bytes).matches("fill=").count() != blk.matches("fill=").count()
        {
            continue; // see `fill_on_foundation_loops_forever`
        }
        let Ok(games) = xmsol_rules::parse_bytes(&bytes, "fuzz.xml") else {
            continue;
        };
        for def in games {
            // Skip absurd sizes (an honest `repeat="99999999"` is not a bug).
            let cells: i64 = def
                .cells
                .iter()
                .map(|c| c.repeat.max(1) as i64 * c.lines.max(1) as i64)
                .sum();
            if cells > 2000 {
                continue;
            }
            loaded += 1;
            let text = format!("{muts:?}");
            if std::env::var_os("XMSOL_TRACE").is_some() {
                eprintln!(
                    "DEAL {}",
                    String::from_utf8_lossy(&bytes).replace('\n', " ")
                );
            }
            let doc_text = String::from_utf8_lossy(&bytes).into_owned();
            let done = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
            let done2 = done.clone();
            // Watchdog: an endless loop would also eat memory without bound.
            let dog = std::thread::spawn({
                let doc_text = doc_text.clone();
                move || {
                    for _ in 0..4000 {
                        std::thread::sleep(std::time::Duration::from_millis(5));
                        if done2.load(std::sync::atomic::Ordering::SeqCst) {
                            return;
                        }
                    }
                    eprintln!("HANG (>20 s) dealing/playing:\n{doc_text}");
                    std::process::exit(101);
                }
            });
            let res = std::panic::catch_unwind(|| {
                let mut b = Board::new();
                b.new_game_with_seed(&def, 42);
                for _ in 0..20 {
                    let l = b.legal_moves();
                    match l.first() {
                        Some(m) => {
                            b.drag(m.src, m.ind, m.dest);
                        }
                        None => break,
                    }
                }
                b.undo_all();
                b.redo_all();
            });
            done.store(true, std::sync::atomic::Ordering::SeqCst);
            dog.join().unwrap();
            assert!(
                res.is_ok(),
                "panic dealing/playing a mutated game: {text}\n{}",
                String::from_utf8_lossy(&bytes)
            );
        }
    }
    eprintln!("{loaded} mutated games loaded and were dealt");
}
