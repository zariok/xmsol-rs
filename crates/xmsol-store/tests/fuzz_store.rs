//! Fuzzing of the store parsers: random or mutated input to `import_xol`,
//! `Settings::from_toml`, `Profile::from_json` and the legacy INI parser
//! must give `Ok` or `Err`, never a panic, and whatever loads must be usable
//! (statistics, serialisation) without panicking.
//! `XMSOL_HEAVY=1` runs 10x more cases.

use proptest::prelude::*;
use xmsol_store::*;

fn cases(light: u32) -> u32 {
    if std::env::var_os("XMSOL_HEAVY").is_some() {
        light * 10
    } else {
        light
    }
}

fn cfg() -> ProptestConfig {
    ProptestConfig {
        cases: cases(400),
        failure_persistence: None,
        ..ProptestConfig::default()
    }
}

const XOL: &[u8] = include_bytes!("fixtures/real_default.xol");

fn exercise_profile(p: &Profile) {
    let cfg = StatsConfig::default();
    let _ = p.all_stats(&cfg);
    for r in p.positions().iter().take(3) {
        let (g, seed) = (&r.record.game, r.record.seed);
        let _ = p.stats_for(g, &cfg);
        let _ = p.best_scores(g, &cfg);
        let _ = p.get_position(g, seed);
    }
    let _ = p.stats_for("Klondike", &cfg);
    let _ = p.best_scores("Freecell", &cfg);
    // A loaded profile must serialise and parse again.
    let json = p.to_json().expect("serialise a loaded profile");
    let back = Profile::from_json(&json).expect("reparse our own output");
    assert_eq!(back.to_json().unwrap(), json, "to_json is not stable");
}

#[derive(Clone, Debug)]
enum Mut {
    Truncate(usize),
    Flip(usize, u8),
    Set(usize, u8),
    Delete(usize, usize),
    Word(usize, u32),
    Dup(usize, usize),
}

fn mutation() -> impl Strategy<Value = Mut> {
    prop_oneof![
        any::<usize>().prop_map(Mut::Truncate),
        (any::<usize>(), any::<u8>()).prop_map(|(i, b)| Mut::Flip(i, b)),
        (any::<usize>(), any::<u8>()).prop_map(|(i, b)| Mut::Set(i, b)),
        (any::<usize>(), 1usize..64).prop_map(|(i, n)| Mut::Delete(i, n)),
        // overwrite 4 bytes with an interesting word (offsets / counts / lengths)
        (
            any::<usize>(),
            prop_oneof![
                Just(0u32),
                Just(1),
                Just(0xffff),
                Just(0xffff_ffff),
                Just(0x7fff_ffff),
                Just(0x8000_0000),
                any::<u32>()
            ]
        )
            .prop_map(|(i, w)| Mut::Word(i, w)),
        (any::<usize>(), 1usize..200).prop_map(|(i, n)| Mut::Dup(i, n)),
    ]
}

fn mutate(mut b: Vec<u8>, muts: &[Mut]) -> Vec<u8> {
    for m in muts {
        if b.is_empty() {
            b.push(0);
        }
        let n = b.len();
        match *m {
            Mut::Truncate(i) => b.truncate(i % n),
            Mut::Flip(i, x) => b[i % n] ^= x,
            Mut::Set(i, x) => b[i % n] = x,
            Mut::Delete(i, k) => {
                let a = i % n;
                b.drain(a..(a + k).min(n));
            }
            Mut::Word(i, w) => {
                let a = i % n;
                for (j, x) in w.to_le_bytes().into_iter().enumerate() {
                    if a + j < b.len() {
                        b[a + j] = x;
                    }
                }
            }
            Mut::Dup(i, k) => {
                let a = i % n;
                let piece: Vec<u8> = b[a..(a + k).min(n)].to_vec();
                b.splice(a..a, piece);
            }
        }
    }
    b
}

proptest! {
    #![proptest_config(cfg())]

    // ---------------------------------------------------------- .xol

    #[test]
    fn xol_random_bytes(bytes in prop::collection::vec(any::<u8>(), 0..2000)) {
        let _ = import_xol(&bytes);
    }

    /// Random bytes behind a valid signature, so the structural code runs.
    #[test]
    fn xol_random_after_signature(tail in prop::collection::vec(any::<u8>(), 0..2000)) {
        let mut b = XOL[..11].to_vec();
        b.extend(tail);
        let _ = import_xol_with_report(&b);
    }

    /// The real file with header words, offsets and lengths damaged.
    #[test]
    fn xol_mutated_real_file(muts in prop::collection::vec(mutation(), 1..8)) {
        if let Ok((p, _)) = import_xol_with_report(&mutate(XOL.to_vec(), &muts)) {
            exercise_profile(&p);
        }
    }

    /// The same, damaging only the first 64 bytes (the section table).
    #[test]
    fn xol_mutated_header(i in 0usize..64, w in any::<u32>(), j in 0usize..64, x in any::<u8>()) {
        let mut b = XOL.to_vec();
        b[i.min(60)..i.min(60) + 4].copy_from_slice(&w.to_le_bytes());
        b[j] ^= x;
        if let Ok((p, _)) = import_xol_with_report(&b) {
            exercise_profile(&p);
        }
    }

    #[test]
    fn xol_every_truncation(at in any::<prop::sample::Index>()) {
        let n = at.index(XOL.len() + 1);
        let _ = import_xol(&XOL[..n]);
    }

    // ---------------------------------------------------------- settings TOML

    #[test]
    fn toml_random_text(s in "\\PC{0,400}") {
        let _ = Settings::from_toml(&s);
    }

    #[test]
    fn toml_random_bytes_lossy(bytes in prop::collection::vec(any::<u8>(), 0..400)) {
        let _ = Settings::from_toml(&String::from_utf8_lossy(&bytes));
    }

    /// Our own output with bytes damaged: wrong types, odd values.
    #[test]
    fn toml_mutated_default(muts in prop::collection::vec(mutation(), 1..8)) {
        let base = Settings::default().to_toml().unwrap().into_bytes();
        let text = String::from_utf8_lossy(&mutate(base, &muts)).into_owned();
        if let Ok(s) = Settings::from_toml(&text) {
            let out = s.to_toml().expect("a loaded settings value serialises");
            let _ = Settings::from_toml(&out);
        }
    }

    /// Random keys with random scalar values under the known section names.
    #[test]
    fn toml_random_key_values(
        pairs in prop::collection::vec(("[a-z_]{1,14}", prop_oneof![
            any::<i64>().prop_map(|n| n.to_string()),
            any::<bool>().prop_map(|b| b.to_string()),
            "[ -~]{0,12}".prop_map(|s| format!("\"{}\"", s.replace(['\\', '"'], ""))),
            Just("[1, 2, 3]".to_string()),
            Just("{ a = 1 }".to_string()),
            Just("1e400".to_string()),
            Just("nan".to_string()),
        ]), 0..12),
        section in prop::sample::select(vec!["", "[window]", "[animations]", "[spacing]", "[scoring]", "[last_game]"]),
    ) {
        let mut t = String::from(section);
        t.push('\n');
        for (k, v) in pairs {
            t.push_str(&format!("{k} = {v}\n"));
        }
        let _ = Settings::from_toml(&t);
    }

    #[test]
    fn ini_random_text(s in "\\PC{0,600}") {
        let _ = parse_legacy_ini(&s);
    }

    #[test]
    fn ini_random_lines(lines in prop::collection::vec(
        ("[A-Za-z0-9]{1,12}", "[ -~]{0,16}", any::<i64>().prop_map(|n| n.to_string())), 0..30)) {
        let mut t = String::from("[xmsol]\r\n");
        for (k, v, n) in lines {
            t.push_str(&format!("{k}={n}\r\n{k}={v}\r\n"));
        }
        let s = parse_legacy_ini(&t);
        let _ = s.to_toml();
    }

    // ---------------------------------------------------------- profile JSON

    #[test]
    fn json_random_bytes(bytes in prop::collection::vec(any::<u8>(), 0..600)) {
        let _ = Profile::from_json(&bytes);
    }

    /// Random JSON text behind a valid format header.
    #[test]
    fn json_random_body(body in "\\PC{0,300}") {
        let t = format!("{{\"format\":\"{FORMAT_NAME}\",\"version\":1,{body}");
        let _ = Profile::from_json(t.as_bytes());
    }

    /// A real profile (written by `Profile`) with bytes damaged.
    #[test]
    fn json_mutated_profile(muts in prop::collection::vec(mutation(), 1..8)) {
        let mut p = Profile::in_memory();
        p.record_game(GameRecord::from_counters("Klondike", 7, 120, 80, true, 3, 1, 2, 4, 52)).unwrap();
        p.record_game(GameRecord::from_counters("Freecell", 99, 900, 200, false, 0, 0, 5, 0, 20)).unwrap();
        p.save_position(SavedGame { record: GameRecord::new("Klondike", 5), history: vec![SavedMove { src: 1, dest: 2, ind: 3, move_rel: 0 }] }).unwrap();
        let json = p.to_json().unwrap();
        if let Ok(q) = Profile::from_json(&mutate(json, &muts)) {
            exercise_profile(&q);
        }
    }

    /// Deeply nested / huge-number JSON must not overflow the stack.
    #[test]
    fn json_nesting(depth in 1usize..400, ch in prop::sample::select(vec![('[', ']'), ('{', '}')])) {
        let mut s = format!("{{\"format\":\"{FORMAT_NAME}\",\"version\":1,\"x\":");
        for _ in 0..depth { s.push(ch.0); if ch.0 == '{' { s.push_str("\"a\":"); } }
        s.push('1');
        for _ in 0..depth { s.push(ch.1); }
        s.push('}');
        let _ = Profile::from_json(s.as_bytes());
    }
}

/// A profile file on disk containing garbage must give an error, not a panic.
#[test]
fn garbage_profile_file() {
    let dir = tempfile::tempdir().unwrap();
    for (i, data) in [&b""[..], b"\0\0\0", b"{", b"{\"format\":\"nope\"}", XOL]
        .iter()
        .enumerate()
    {
        let p = dir.path().join(format!("p{i}.json"));
        std::fs::write(&p, data).unwrap();
        assert!(Profile::open(&p).is_err(), "case {i}");
    }
}
