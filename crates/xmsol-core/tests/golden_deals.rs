mod common;
use common::*;
use xmsol_core::Board;
use xmsol_core::rules::legacy::LegacyCell;

static DEALS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

fn state_arr(b: &Board) -> Vec<i64> {
    b.state_vector().to_array().to_vec()
}

#[test]
fn golden_deals_and_expanded_cells() {
    let games = games();
    let failures = for_all_games(|i, name, stem| {
        let mut fails = Vec::new();
        let g = &games[i];
        // rules JSON: instantiated cells
        let r = read_json(golden().join("rules").join(format!("{stem}.json")));
        let mut b = Board::new();
        b.new_game_with_seed(g, 1);
        let want_cells: Vec<Vec<i64>> = r["cells"].as_array().unwrap().iter().map(ints).collect();
        if want_cells.len() != b.cells().len() {
            fails.push(format!(
                "{name}: cell count {} != {}",
                b.cells().len(),
                want_cells.len()
            ));
            return fails;
        }
        for (ci, w) in want_cells.iter().enumerate() {
            let arr: [i32; 25] = std::array::from_fn(|k| w[k] as i32);
            let want = LegacyCell::from_array(arr);
            let got = b.cell(ci).def;
            let d = got.diff(&want);
            if !d.is_empty() {
                fails.push(format!("{name}: cell {ci}: {}", d.join(", ")));
            }
            if b.cell(ci).prev_ind as i64 != w[25] {
                fails.push(format!(
                    "{name}: cell {ci}: prevInd {} != {}",
                    b.cell(ci).prev_ind,
                    w[25]
                ));
            }
        }
        let want_finish = r["game"]["checkFinish"].as_str().unwrap();
        let got_finish = format!("{:?}", b.game().unwrap().finish);
        let norm = |s: &str| s.to_lowercase();
        if norm(want_finish) != norm(&got_finish) {
            fails.push(format!("{name}: checkFinish {got_finish} != {want_finish}"));
        }
        // deals
        let d = read_json(golden().join("deals").join(format!("{stem}.json")));
        for deal in d["deals"].as_array().unwrap() {
            DEALS.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            let seed = deal["seed"].as_u64().unwrap() as u32;
            let mut b = Board::new();
            b.new_game_with_seed(g, seed);
            let mut bad = Vec::new();
            if b.number() as u64 != deal["number"].as_u64().unwrap() {
                bad.push(format!("number {} != {}", b.number(), deal["number"]));
            }
            if b.random_rank() as i64 != deal["randomRank"].as_i64().unwrap() {
                bad.push(format!(
                    "randomRank {} != {}",
                    b.random_rank(),
                    deal["randomRank"]
                ));
            }
            if b.waste() as i64 != deal["waste"].as_i64().unwrap() {
                bad.push(format!("waste {} != {}", b.waste(), deal["waste"]));
            }
            let ws = ints(&deal["state"]);
            if state_arr(&b) != ws {
                bad.push(format!("state {:?} != {:?}", state_arr(&b), ws));
            }
            let wc: Vec<&str> = deal["cells"]
                .as_array()
                .unwrap()
                .iter()
                .map(|x| x.as_str().unwrap())
                .collect();
            let gc = b.cell_strings();
            for (ci, (a, w)) in gc.iter().zip(&wc).enumerate() {
                if a != w {
                    bad.push(format!("cell {ci}: {a} != {w}"));
                }
            }
            if gc.len() != wc.len() {
                bad.push(format!("cell count {} != {}", gc.len(), wc.len()));
            }
            if !bad.is_empty() {
                fails.push(format!("{name} seed {seed}: {}", bad.join("; ")));
            }
        }
        fails
    });
    for f in failures.iter().take(40) {
        eprintln!("{f}");
    }
    assert!(failures.is_empty(), "{} deal failures", failures.len());
    assert_eq!(DEALS.load(std::sync::atomic::Ordering::SeqCst), 1000);
}
