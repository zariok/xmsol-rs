//! Property tests of the engine over all 200 standard games.
//!
//! Every proptest case plays one random script (a seed plus a list of user
//! gestures) on *every* game of `assets/rules/standard.xml` in parallel.
//! `XMSOL_HEAVY=1` multiplies the case counts and script lengths.

mod prop_common;
use prop_common::*;
use proptest::prelude::*;
use xmsol_core::Board;

fn act() -> impl Strategy<Value = Act> {
    prop_oneof![
        8 => any::<u32>().prop_map(Act::Legal),
        2 => (any::<u32>(), any::<u32>(), any::<u32>()).prop_map(|(a, b, c)| Act::Drag(a, b, c)),
        1 => (any::<u32>(), any::<u32>()).prop_map(|(a, b)| Act::Click(a, b)),
        1 => (any::<u32>(), any::<u32>()).prop_map(|(a, b)| Act::Double(a, b)),
        1 => (any::<u32>(), any::<u32>()).prop_map(|(a, b)| Act::Right(a, b)),
        2 => Just(Act::Undo),
        1 => Just(Act::Redo),
        1 => Just(Act::UndoAll),
        1 => Just(Act::RedoAll),
        1 => Just(Act::Fast),
    ]
}

fn script() -> impl Strategy<Value = (u32, Vec<Act>)> {
    let len = if heavy() { 20..200 } else { 10..60 };
    (any::<u32>(), prop::collection::vec(act(), len))
}

fn cfg() -> ProptestConfig {
    ProptestConfig {
        cases: cases(12, 120),
        max_shrink_iters: 200,
        failure_persistence: None,
        ..ProptestConfig::default()
    }
}

/// No stale records: the saved history ends exactly where the live one does.
fn history_is_clean(b: &Board) -> bool {
    let end = if b.redo_pos() != 0 {
        b.redo_pos()
    } else {
        b.undo_pos()
    };
    end == b.undo_records().len()
}

fn fail(errs: Vec<String>) -> Result<(), TestCaseError> {
    if errs.is_empty() {
        Ok(())
    } else {
        Err(TestCaseError::fail(
            errs.into_iter().take(5).collect::<Vec<_>>().join("\n"),
        ))
    }
}

proptest! {
    #![proptest_config(cfg())]

    /// Card conservation, hidden/cards parity, done_percent range, finish
    /// rule at the moment of winning, deck subset: checked after every
    /// action by `play`.
    #[test]
    fn invariants_hold_for_all_games((seed, acts) in script()) {
        fail(for_all_games(|i, def| {
            play(def, seed.wrapping_add(i as u32), &acts).map(|_| ())
        }))?;
    }

    /// `undo_all` returns to the dealt position, `redo_all` to the end of the
    /// redo range (the position `redo_all` reaches from the pre-undo state).
    #[test]
    fn undo_all_redo_all_roundtrip((seed, acts) in script()) {
        fail(for_all_games(|i, def| {
            let seed = seed.wrapping_add(i as u32);
            let mut dealt = Board::new();
            dealt.new_game_with_seed(def, seed);
            let dealt_cells = snap(&dealt);
            let (mut b, _) = play(def, seed, &acts)?;
            let mut end = b.clone();
            end.redo_all();
            let end_cells = snap(&end);
            b.undo_all();
            if snap(&b) != dealt_cells {
                return Err("undo_all did not return to the dealt position".into());
            }
            if b.undo_pos() != 0 || b.moves() != 0 {
                return Err(format!("after undo_all undo_pos={} moves={}", b.undo_pos(), b.moves()));
            }
            b.redo_all();
            if snap(&b) != end_cells {
                return Err("redo_all did not return to the pre-undo end position".into());
            }
            Ok(())
        }))?;
    }

    /// Every entry of `legal_moves()` is accepted by `test_move` and applied
    /// by `drag` (moving exactly `count` cards); `test_move == 0` means a drag
    /// does not change any cell.
    #[test]
    fn legal_moves_agree_with_actions((seed, acts) in script()) {
        use xmsol_core::rules::legacy::c::CELL_STOCK;
        fail(for_all_games(|i, def| {
            let (b, _) = play(def, seed.wrapping_add(i as u32), &acts)?;
            if b.is_finished() {
                return Ok(());
            }
            let n = b.cells().len() as i32;
            for m in b.legal_moves() {
                if b.test_move(m.dest, m.src, m.ind, 0) != m.count {
                    return Err(format!("{m:?}: test_move disagrees with legal_moves"));
                }
                if b.cell(m.src as usize).kind() == CELL_STOCK {
                    continue; // a drag from a stock is a stock click
                }
                let mut c = b.clone();
                let r = c.drag(m.src, m.ind, m.dest);
                if r != m.count {
                    return Err(format!("{m:?}: drag returned {r}"));
                }
                if snap(&c) == snap(&b) {
                    return Err(format!("{m:?}: drag changed nothing"));
                }
            }
            // Illegal drops leave the cells untouched. Only face-up cards of
            // non-stock cells (a face-down top card is turned up by a click,
            // a stock click deals).
            for s in 0..n {
                let sc = b.cell(s as usize);
                if sc.kind() == CELL_STOCK { continue; }
                for ind in 0..sc.len() {
                    if sc.is_hidden(ind) { continue; }
                    for d in 0..n {
                        if d == s || b.test_move(d, s, ind, 0) != 0 { continue; }
                        let mut c = b.clone();
                        c.drag(s, ind, d);
                        if snap(&c) != snap(&b) {
                            return Err(format!("illegal drop {s}[{ind}]->{d} changed the cells"));
                        }
                    }
                }
            }
            Ok(())
        }))?;
    }

    /// Same game + seed + script => same cells, state vector and event stream;
    /// a saved position loads back to the same cells.
    #[test]
    fn deterministic_and_saveable((seed, acts) in script()) {
        fail(for_all_games(|i, def| {
            let seed = seed.wrapping_add(i as u32);
            let (a, ea) = play(def, seed, &acts)?;
            let (b, eb) = play(def, seed, &acts)?;
            if snap(&a) != snap(&b) { return Err("cells differ between runs".into()); }
            if a.state_vector() != b.state_vector() { return Err("state vectors differ".into()); }
            if ea != eb { return Err("event streams differ".into()); }

            // The history is "clean" unless a new move followed an undo: the
            // records after `undo_pos` are then stale leftovers that are
            // saved too (see `stale_history_*` below for what that breaks).
            let clean = history_is_clean(&a);
            let pos = a.save_position();
            let moves = a.export_saved_moves();
            if moves != pos.moves { return Err("export_saved_moves != save_position().moves".into()); }
            if !clean {
                return Ok(());
            }
            let mut c = Board::new();
            c.load_position(def, &pos);
            if snap(&c) != snap(&a) {
                return Err("load_position(save_position()) differs".into());
            }
            if c.moves() != a.moves() {
                return Err(format!("moves {} != {}", c.moves(), a.moves()));
            }
            Ok(())
        }))?;
    }

    /// Different seeds really give different deals (the seed is the game id).
    #[test]
    fn same_seed_same_deal(seed in any::<u32>()) {
        fail(for_all_games(|_, def| {
            let mut a = Board::new();
            let mut b = Board::new();
            a.new_game_with_seed(def, seed);
            b.new_game_with_seed(def, seed);
            if snap(&a) != snap(&b) { return Err("deal not deterministic".into()); }
            if a.number() != seed { return Err("number() != seed".into()); }
            Ok(())
        }))?;
    }
}

#[derive(PartialEq, Clone, Copy)]
enum Probe {
    /// Indices within +-1000, except `double_click` on a cell that does not exist.
    Realistic,
    /// Only `double_click` on a cell that does not exist (known bug).
    DoubleClickOob,
    /// Adds `i32::MIN` / `i32::MAX` (known bug).
    Extreme,
}

/// Probe every public action with out-of-range arguments drawn from `vals`.
fn probe_out_of_range(mode: Probe) -> Vec<String> {
    let extreme = mode == Probe::Extreme;
    for_all_games(|_, def| {
        let mut b0 = Board::new();
        b0.new_game_with_seed(def, 12345);
        let n = b0.cells().len() as i32;
        let longest = b0.cells().iter().map(|c| c.len()).max().unwrap_or(0);
        let mut vals = vec![
            -1000,
            -2,
            -1,
            0,
            1,
            longest,
            longest + 1,
            n - 1,
            n,
            n + 1,
            1000,
        ];
        if extreme {
            vals.extend([i32::MIN, i32::MIN + 1, i32::MAX - 1, i32::MAX]);
        }
        let mut bad: Vec<String> = Vec::new();
        let mut try_it = |name: &str, args: (i32, i32, i32), f: &dyn Fn(&mut Board)| {
            let mut c = b0.clone();
            if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(&mut c))).is_err() {
                let cell_ok = (0..n).contains(&args.0);
                let kind = if cell_ok {
                    "cell in range"
                } else {
                    "cell out of range"
                };
                bad.push(format!("{name}: {kind}"));
            }
        };
        for &x in &vals {
            for &y in &vals {
                try_it("click", (x, y, 0), &|b| {
                    b.click(x, y);
                });
                if mode != Probe::Realistic || (0..n).contains(&x) {
                    try_it("double_click", (x, y, 0), &|b| {
                        b.double_click(x, y);
                    });
                }
                if mode == Probe::DoubleClickOob {
                    continue;
                }
                try_it("right_click", (x, y, 0), &|b| {
                    b.right_click(x, y);
                });
                for &z in &vals {
                    if mode == Probe::DoubleClickOob {
                        break;
                    }
                    try_it("drag", (x, y, z), &|b| {
                        b.drag(x, y, z);
                    });
                    try_it("test_drag", (x, y, z), &|b| {
                        b.test_drag(x, y, z);
                    });
                    try_it("test_move", (x, y, z), &|b| {
                        b.test_move(x, y, z, 0);
                        b.test_move(x, y, z, 1);
                    });
                }
            }
        }
        if bad.is_empty() {
            Ok(())
        } else {
            let k = bad.len();
            bad.sort();
            bad.dedup();
            Err(format!("{k} panicking calls: {}", bad.join(", ")))
        }
    })
}

/// Out-of-range cell / card indices (up to +-1000) are rejected, never panic.
#[test]
fn out_of_range_arguments_do_not_panic() {
    let errs = probe_out_of_range(Probe::Realistic);
    assert!(
        errs.is_empty(),
        "{} games panic:\n{}",
        errs.len(),
        errs.join("\n")
    );
}

/// `double_click(cell, ..)` with `cell >= cells().len()` panics (index out of
/// bounds in `dblclk_move`); `drag`/`click`/`right_click` reject it.
#[test]
fn double_click_out_of_range_cell_does_not_panic() {
    let errs = probe_out_of_range(Probe::DoubleClickOob);
    assert!(
        errs.is_empty(),
        "{} games panic:\n{}",
        errs.len(),
        errs.join("\n")
    );
}

/// Same with `i32::MIN` / `i32::MAX` (arithmetic overflow in debug builds).
#[test]
fn extreme_i32_arguments_do_not_panic() {
    let errs = probe_out_of_range(Probe::Extreme);
    assert!(
        errs.is_empty(),
        "{} games panic:\n{}",
        errs.len(),
        errs.join("\n")
    );
}

/// Actions on a board without a game (before any `new_game`) are harmless.
#[test]
fn actions_on_empty_board() {
    let mut b = Board::new();
    assert!(b.is_finished());
    b.click(0, 0);
    b.drag(0, 0, 1);
    b.double_click(3, 3);
    b.right_click(-1, 5);
    b.undo();
    b.redo();
    b.undo_all();
    b.redo_all();
    b.fast_forward();
    assert!(b.legal_moves().is_empty());
    assert_eq!(b.test_move(0, 0, 0, 0), 0);
}

/// Run `f` on a thread; false if it does not finish within `secs`.
fn finishes_within<F: FnOnce() + Send + 'static>(secs: u64, f: F) -> bool {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        f();
        tx.send(()).ok();
    });
    rx.recv_timeout(std::time::Duration::from_secs(secs))
        .is_ok()
}

fn repro_script() -> Vec<Act> {
    vec![
        Act::Legal(1703865447),
        Act::Legal(3997354251),
        Act::Legal(2417296000),
        Act::RedoAll,
        Act::Legal(897465768),
        Act::UndoAll,
        Act::Legal(349146110),
        Act::Double(2430050954, 1867274152),
        Act::Legal(3086814051),
    ]
}

/// Reproduction: "Reserved Thirteens", seed 99 + 160 (index in the file is
/// looked up), after the script above the undo history has a stale tail
/// (`undo_pos` 4 of 9 records, `redo_pos` 0, group 1 spans records 2..=4).
/// `load_position` of the saved position never returns: `redo1` replays the
/// stale record `src 2 -> 0, ind 13`, which is a no-op now, so `undo_pos`
/// does not advance and the `while undo_pos < redo_pos && same group` loop
/// spins forever. The original C++ saves the stale tail the same way
/// (`savePosition` writes `undoRec.len` records), so this is a latent bug of
/// the original that the port reproduces. In the app it freezes "restore
/// saved game" after: play, undo, play on, quit.
#[test]
fn stale_history_load_position_terminates() {
    let defs = games();
    let i = defs
        .iter()
        .position(|g| g.name == "Reserved Thirteens")
        .unwrap();
    let def = defs[i].clone();
    let (a, _) = play(&def, 99 + i as u32, &repro_script()).unwrap();
    assert_eq!(
        (a.undo_pos(), a.redo_pos(), a.undo_records().len()),
        (4, 0, 9)
    );
    let pos = a.save_position();
    assert!(
        finishes_within(5, move || {
            let mut c = Board::new();
            c.load_position(&def, &pos);
        }),
        "load_position did not return within 5 s"
    );
}

/// Reproduction (no hang): "Pyramid", after a stale tail the saved game
/// loads into a different (still card-conserving) position than the one saved.
#[test]
fn stale_history_roundtrip_is_exact() {
    let defs = games();
    let mut bad = 0;
    let mut tried = 0;
    for s in 0..6u64 {
        let mut r = Rnd(s);
        let acts: Vec<Act> = (0..50)
            .map(|_| match r.below(10) {
                0..=3 => Act::Legal(r.next() as u32),
                4 => Act::Undo,
                5 => Act::Redo,
                6 => Act::UndoAll,
                7 => Act::RedoAll,
                8 => Act::Fast,
                _ => Act::Double(r.next() as u32, r.next() as u32),
            })
            .collect();
        for (i, def) in defs.iter().enumerate().take(80) {
            let (a, _) = play(def, 99 + i as u32, &acts).unwrap();
            if history_is_clean(&a) {
                continue;
            }
            tried += 1;
            let pos = a.save_position();
            let d = def.clone();
            let sa = snap(&a);
            let ok = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
            let ok2 = ok.clone();
            if !finishes_within(3, move || {
                let mut c = Board::new();
                c.load_position(&d, &pos);
                ok2.store(snap(&c) == sa, std::sync::atomic::Ordering::SeqCst);
            }) || !ok.load(std::sync::atomic::Ordering::SeqCst)
            {
                bad += 1;
            }
        }
    }
    assert_eq!(
        bad, 0,
        "{bad} of {tried} stale-tail saves did not round-trip"
    );
}

/// Reproduction: "Scorpion II" seed 1. `click(4, 0)` deals 3 cards (undo
/// group of 3 records). A second `click(4, 0)` on the now empty stock
/// returns 0 and changes no card, yet `stock_click` records 15 junk
/// `MOVE_UNHIDE` undo records (and emits 15 `Revealed` events) because its
/// "unhide the dealt cards" loop runs whenever the stock is empty, even when
/// no redeal is allowed. `undo()` then undoes that junk group, which turns
/// the top cards of the three hidden-start tableaus face down: a position
/// that never existed. The C++ original has the same code (`game.cpp`
/// `stockClick`, `if(isRedeal){ ... move1(i, i, MOVE_UNHIDE)`), so the port
/// is faithful; it is still a user-visible defect (clicking an exhausted
/// stock then Undo).
#[test]
fn empty_stock_click_pollutes_history() {
    let def = xmsol_rules::find_game(games(), "Scorpion II").unwrap();
    let mut b = Board::new();
    b.new_game_with_seed(def, 1);
    let initial = snap(&b);
    assert_eq!(b.click(4, 0), 3);
    let after_deal = snap(&b);
    let recs = b.undo_records().len();
    assert_eq!(b.click(4, 0), 0);
    assert_eq!(
        b.undo_records().len(),
        recs,
        "a no-op click must not add undo records"
    );
    assert_eq!(snap(&b), after_deal);
    // Undo takes back the real deal (not a junk group that hides face-up cards).
    b.undo();
    assert_eq!(snap(&b), initial);
}

/// Reproduction: "Pyramid" seed 1, draw the stock empty and redeal once
/// (23 stock clicks). `stock_click` marks the redealt stock cards face down
/// by writing the flags directly, not via undo records, so after
/// `undo_all()` + `redo_all()` (or `save_position` + `load_position`) the
/// stock cards are face up. (Same in the C++ code: `game.cpp` stockClick's
/// waste-to-stock loop.) Cosmetic: the stock pile shows its top card.
#[test]
fn redeal_hidden_flags_survive_redo() {
    let def = xmsol_rules::find_game(games(), "Pyramid").unwrap();
    let mut b = Board::new();
    b.new_game_with_seed(def, 1);
    let stock = b.cells().iter().position(|c| c.kind() == 4).unwrap() as i32;
    while b.score_redeal() == 0 {
        b.click(stock, 0);
    }
    let s = snap(&b);
    b.undo_all();
    b.redo_all();
    assert_eq!(snap(&b), s);
}
