//! Stress test: a few thousand random legal actions per game (with periodic
//! undo / redo / undo_all / redo_all and new deals after a win), invariants
//! checked as it goes. Reports the time per action; in release builds a game
//! slower than 20 ms/action fails (the 1 ms/action target is only reported).
//!
//! `XMSOL_HEAVY=1` plays 10x more actions.
//! `cargo test --release -p xmsol-core --test stress_games -- --nocapture`
//! prints the timing table.

mod prop_common;
use prop_common::*;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use xmsol_core::Board;
use xmsol_core::rules::legacy::c::CELL_STOCK;

#[derive(Default, Clone)]
struct Timing {
    name: String,
    actions: u32,
    act_time: Duration,
    legal_time: Duration,
    wins: u32,
}

fn run_game(
    i: usize,
    def: &xmsol_core::rules::GameDef,
    n_actions: u32,
    out: &Mutex<Vec<Timing>>,
) -> Result<(), String> {
    let mut rnd = Rnd(0xC0FFEE ^ (i as u64) << 8);
    let mut b = Board::new();
    let mut seed = 1000 + i as u32;
    b.new_game_with_seed(def, seed);
    let mut initial = multiset(&b);
    let mut t = Timing {
        name: def.name.clone(),
        ..Default::default()
    };
    for step in 0..n_actions {
        b.take_events();
        let was_finished = b.is_finished();
        let k = rnd.below(100);
        let desc;
        if b.is_finished() {
            t.wins += 1;
            seed = seed.wrapping_add(7919);
            b.new_game_with_seed(def, seed);
            initial = multiset(&b);
            desc = "new game".to_string();
        } else if k < 4 {
            let t0 = Instant::now();
            b.undo_all();
            t.act_time += t0.elapsed();
            let dealt = b.undo_pos() == 0 && b.moves() == 0;
            if !dealt {
                return Err(format!(
                    "step {step}: undo_all left undo_pos={} moves={}",
                    b.undo_pos(),
                    b.moves()
                ));
            }
            b.redo_all();
            desc = "undo_all/redo_all".into();
        } else if k < 14 {
            let t0 = Instant::now();
            for _ in 0..1 + rnd.below(5) {
                b.undo();
            }
            t.act_time += t0.elapsed();
            desc = "undo xN".into();
        } else if k < 20 {
            let t0 = Instant::now();
            for _ in 0..1 + rnd.below(3) {
                b.redo();
            }
            t.act_time += t0.elapsed();
            desc = "redo xN".into();
        } else if k < 22 {
            let t0 = Instant::now();
            b.fast_forward();
            t.act_time += t0.elapsed();
            desc = "fast_forward".into();
        } else {
            let t0 = Instant::now();
            let legal = b.legal_moves();
            t.legal_time += t0.elapsed();
            let t1 = Instant::now();
            if legal.is_empty() || k > 95 {
                // stock click / double click / right click on something
                let c = rnd.next() as u32;
                let stock = (0..b.cells().len())
                    .find(|&c| b.cell(c).kind() == CELL_STOCK)
                    .unwrap_or(0) as u32;
                match rnd.below(3) {
                    0 => apply(&mut b, &Act::Click(stock, 0)),
                    1 => apply(&mut b, &Act::Double(c, 0)),
                    _ => apply(&mut b, &Act::Right(c, u32::MAX)),
                }
                desc = "click".into();
            } else {
                let m = legal[rnd.below(legal.len())];
                {
                    b.drag(m.src, m.ind, m.dest);
                }
                desc = format!("{m:?}");
            }
            t.act_time += t1.elapsed();
        }
        t.actions += 1;
        let ev = b.take_events();
        if b.is_finished()
            && !was_finished
            && !ev.iter().any(|e| matches!(e, xmsol_core::Event::Won))
            && desc != "new game"
        {
            return Err(format!(
                "step {step} ({desc}): finished without a Won event"
            ));
        }
        if step % 8 == 0 || b.is_finished() {
            check_invariants(&b, &initial).map_err(|e| format!("step {step} ({desc}): {e}"))?;
        }
    }
    check_invariants(&b, &initial)?;
    out.lock().unwrap().push(t);
    Ok(())
}

#[test]
fn random_play_all_games() {
    let n = cases(3000, 30000);
    let out = Mutex::new(Vec::new());
    let wall = Instant::now();
    let errs = for_all_games(|i, def| run_game(i, def, n, &out));
    let wall = wall.elapsed();
    assert!(
        errs.is_empty(),
        "{} failures:\n{}",
        errs.len(),
        errs.join("\n")
    );

    let mut v = out.into_inner().unwrap();
    v.sort_by(|a, b| {
        let pa = (a.act_time.as_secs_f64() / a.actions as f64) as f32;
        let pb = (b.act_time.as_secs_f64() / b.actions as f64) as f32;
        pb.partial_cmp(&pa).unwrap()
    });
    let total: u32 = v.iter().map(|t| t.actions).sum();
    let wins: u32 = v.iter().map(|t| t.wins).sum();
    println!(
        "{} games, {total} actions, {wins} wins/new deals, wall {wall:.2?}",
        v.len()
    );
    println!(
        "{:<28} {:>9} {:>14} {:>16}",
        "game (slowest first)", "actions", "us/action", "us/legal_moves"
    );
    let mut slow = Vec::new();
    for t in v.iter().take(12) {
        println!(
            "{:<28} {:>9} {:>14.1} {:>16.1}",
            t.name,
            t.actions,
            t.act_time.as_secs_f64() * 1e6 / t.actions as f64,
            t.legal_time.as_secs_f64() * 1e6 / t.actions as f64
        );
    }
    for t in &v {
        let per = t.act_time.as_secs_f64() * 1e3 / t.actions as f64;
        if per > 1.0 {
            slow.push(format!("{} {per:.2} ms/action", t.name));
        }
    }
    println!(
        "games above 1 ms/action: {}",
        if slow.is_empty() {
            "none".into()
        } else {
            slow.join("; ")
        }
    );
    if !cfg!(debug_assertions) {
        let hard: Vec<_> = v
            .iter()
            .filter(|t| t.act_time.as_secs_f64() * 1e3 / t.actions as f64 > 20.0)
            .map(|t| t.name.clone())
            .collect();
        assert!(
            hard.is_empty(),
            "slower than 20 ms/action in release: {hard:?}"
        );
    }
}
