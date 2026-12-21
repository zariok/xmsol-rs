mod common;
use common::*;
use serde_json::Value;
use xmsol_core::Board;
use xmsol_core::rules::GameDef;

/// Intentional differences from the C++ traces (see "Intentional differences"
/// in `testdata/golden/FORMAT.md`): `(game, run, step, kind)`.
///
/// * `A`: a click on an exhausted stock no longer records junk `MOVE_UNHIDE`
///   undo records (in C++ they also re-enabled autoplay after an undo from a
///   foundation, which changes the following state).
/// * `B`: a redeal turns the stock cards face down through the undo-recorded
///   moves, so redo / load reproduce the flags (C++ wrote them directly).
///
/// The step must differ from the trace and satisfy the new behaviour; the
/// rest of that run is then not replayed (it has diverged on purpose).
const INTENTIONAL: &[(&str, usize, u64, char)] = &[
    ("Big Spider", 1, 128, 'A'),
    ("Big Spider", 2, 109, 'A'),
    ("Big Spider", 3, 26, 'A'),
    ("Easthaven", 1, 73, 'A'),
    ("Easthaven", 2, 69, 'A'),
    ("Easthaven", 3, 76, 'A'),
    ("Pyramid", 1, 43, 'B'),
    ("Rouge Et Noir", 1, 136, 'A'),
    ("Rouge Et Noir", 2, 84, 'A'),
    ("Rouge Et Noir", 3, 55, 'A'),
    ("Scorpion II", 1, 75, 'A'),
    ("Scorpion II", 2, 23, 'A'),
    ("Scorpion II", 3, 34, 'A'),
    ("Spider Two Suits", 2, 56, 'A'),
    ("Triple Easthaven", 1, 119, 'A'),
    ("Wasp Baby", 1, 70, 'A'),
    ("Wasp Baby", 2, 68, 'A'),
];

static HITS: std::sync::Mutex<Vec<(String, usize, u64)>> = std::sync::Mutex::new(Vec::new());

static STEPS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
static LEGAL: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

fn arr_i(v: &Value) -> Vec<i64> {
    ints(v)
}

fn diff_cells(got: &[String], want: &[String]) -> Vec<String> {
    let mut d = Vec::new();
    for (i, (g, w)) in got.iter().zip(want).enumerate() {
        if g != w {
            d.push(format!("  cell {i}: got {g:?} want {w:?}"));
        }
    }
    if got.len() != want.len() {
        d.push(format!("  cell count {} != {}", got.len(), want.len()));
    }
    d
}

thread_local! {
    static CONTEXT: std::cell::RefCell<String> = const { std::cell::RefCell::new(String::new()) };
}

fn replay_game(def: &GameDef, name: &str, stem: &str) -> Vec<String> {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        replay_game1(def, name, stem)
    })) {
        Ok(v) => v,
        Err(e) => {
            let msg = e
                .downcast_ref::<String>()
                .cloned()
                .or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string()))
                .unwrap_or_default();
            vec![format!(
                "{name}: PANIC {msg} at {}",
                CONTEXT.with(|c| c.borrow().clone())
            )]
        }
    }
}

fn replay_game1(def: &GameDef, name: &str, stem: &str) -> Vec<String> {
    let path = golden().join("traces").join(format!("{stem}.jsonl"));
    let text = std::fs::read_to_string(&path).unwrap();
    let mut b = Board::new();
    let mut want_cells: Vec<String> = Vec::new();
    let mut run = 0usize;
    let mut skip_run = false;
    let mut fails = Vec::new();
    for line in text.lines() {
        let v: Value = serde_json::from_str(line).unwrap();
        if v["k"] == "run" {
            run += 1;
            skip_run = false;
            let seed = v["seed"].as_u64().unwrap() as u32;
            b.set_seed(seed);
            b.new_game(def);
            want_cells = v["cells"]
                .as_array()
                .unwrap()
                .iter()
                .map(|x| x.as_str().unwrap().to_string())
                .collect();
            let gc = b.cell_strings();
            let d = diff_cells(&gc, &want_cells);
            if !d.is_empty() || b.state_vector().to_array().to_vec() != arr_i(&v["state"]) {
                fails.push(format!(
                    "{name} run {run} (seed {seed}) header mismatch\n{}",
                    d.join("\n")
                ));
                skip_run = true;
            }
            continue;
        }
        if skip_run {
            continue;
        }
        let i = v["i"].as_u64().unwrap();
        let a = v["a"].as_array().unwrap();
        let act = a[0].as_str().unwrap();
        let p = |k: usize| a[k].as_i64().unwrap() as i32;
        CONTEXT.with(|c| *c.borrow_mut() = format!("run {run} step {i} action {a:?}"));
        // legal moves before the action
        let mut bad: Vec<String> = Vec::new();
        if let Some(l) = v.get("l") {
            LEGAL.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            let got: Vec<[i32; 4]> = b
                .legal_moves()
                .iter()
                .map(|m| [m.src, m.ind, m.dest, m.count])
                .collect();
            let want: Vec<[i32; 4]> = l
                .as_array()
                .unwrap()
                .iter()
                .map(|m| {
                    let m = arr_i(m);
                    [m[0] as i32, m[1] as i32, m[2] as i32, m[3] as i32]
                })
                .collect();
            if got != want {
                let missing: Vec<_> = want.iter().filter(|m| !got.contains(m)).collect();
                let extra: Vec<_> = got.iter().filter(|m| !want.contains(m)).collect();
                bad.push(format!(
                    "  legal moves differ: missing {missing:?} extra {extra:?}"
                ));
            }
        }
        let pos_before = b.undo_pos();
        let r = match act {
            "drag" => b.drag(p(1), p(2), p(3)),
            "click" => b.click(p(1), p(2)),
            "dblclick" => b.double_click(p(1), p(2)),
            "rclick" => b.right_click(p(1), p(2)),
            "undo" => b.undo(),
            "redo" => b.redo(),
            "undoall" => b.undo_all(),
            "redoall" => b.redo_all(),
            "ff" => b.fast_forward(),
            other => panic!("unknown action {other}"),
        };
        STEPS.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        if r as i64 != v["r"].as_i64().unwrap() {
            bad.push(format!("  return code {r} want {}", v["r"]));
        }
        let ws = arr_i(&v["s"]);
        let gs = b.state_vector().to_array().to_vec();
        if gs != ws {
            bad.push(format!("  state got {gs:?}\n        want {ws:?}"));
        }
        for (k, c) in v["c"].as_object().unwrap() {
            want_cells[k.parse::<usize>().unwrap()] = c.as_str().unwrap().to_string();
        }
        bad.extend(diff_cells(&b.cell_strings(), &want_cells));
        if let Some(&(_, _, _, kind)) = INTENTIONAL
            .iter()
            .find(|e| e.0 == name && e.1 == run && e.2 == i)
        {
            if bad.is_empty() {
                fails.push(format!(
                    "{name}: run {run} step {i} is allowlisted but matches the trace"
                ));
            } else if kind == 'A' {
                let junk = b
                    .undo_records()
                    .get(pos_before..b.undo_pos())
                    .unwrap_or(&[])
                    .iter()
                    .any(|u| u.src == u.dest);
                if junk {
                    fails.push(format!("{name}: run {run} step {i} still records junk"));
                } else {
                    HITS.lock().unwrap().push((name.to_string(), run, i));
                }
            } else {
                // B: the stock cards are as in the trace, and undo_all +
                // redo_all restores exactly this position (flags included).
                let now = b.cell_strings();
                let mut c = b.clone();
                c.undo_all();
                c.redo_all();
                let cards_only = |v: &[String]| -> Vec<String> {
                    v.iter()
                        .map(|x| x.split('/').next().unwrap().to_string())
                        .collect()
                };
                if c.cell_strings() != now || cards_only(&now) != cards_only(&want_cells) {
                    fails.push(format!("{name}: run {run} step {i} B check failed"));
                } else {
                    HITS.lock().unwrap().push((name.to_string(), run, i));
                }
            }
            skip_run = true;
            continue;
        }
        if !bad.is_empty() {
            fails.push(format!(
                "{name}: run {run} step {i} action {a:?}\n{}",
                bad.join("\n")
            ));
            skip_run = true;
        }
    }
    fails
}

#[test]
fn golden_trace_replay() {
    let games = games();
    let failures = for_all_games(|i, name, stem| replay_game(&games[i], name, stem));
    for f in failures.iter().take(25) {
        eprintln!("{f}");
    }
    let mut hits = HITS.lock().unwrap().clone();
    hits.sort();
    let mut want: Vec<_> = INTENTIONAL
        .iter()
        .map(|e| (e.0.to_string(), e.1, e.2))
        .collect();
    want.sort();
    assert_eq!(hits, want, "intentional-difference steps changed");
    let steps = STEPS.load(std::sync::atomic::Ordering::SeqCst);
    let legal = LEGAL.load(std::sync::atomic::Ordering::SeqCst);
    println!("steps replayed: {steps}, legal-move lists checked: {legal}");
    assert!(
        failures.is_empty(),
        "{} trace failures (of 600 runs)",
        failures.len()
    );
    assert!(steps > 80_000);
}
