#![allow(dead_code)]
//! Shared helpers of the property and stress suites (not a test target).

use std::sync::OnceLock;
use xmsol_core::rules::GameDef;
use xmsol_core::rules::legacy::c::CELL_STOCK;
use xmsol_core::{Board, Event, FinishKind};

pub fn games() -> &'static [GameDef] {
    static G: OnceLock<Vec<GameDef>> = OnceLock::new();
    G.get_or_init(|| {
        let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../assets/rules/standard.xml");
        xmsol_rules::load_file(p).unwrap()
    })
}

/// True if `XMSOL_HEAVY` is set: run the big case counts.
pub fn heavy() -> bool {
    std::env::var_os("XMSOL_HEAVY").is_some()
}

/// `light` cases normally, `heavy` with `XMSOL_HEAVY=1`.
pub fn cases(light: u32, heavy_n: u32) -> u32 {
    if heavy() { heavy_n } else { light }
}

/// splitmix64.
pub struct Rnd(pub u64);
impl Rnd {
    pub fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e3779b97f4a7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
        z ^ (z >> 31)
    }
    pub fn below(&mut self, n: usize) -> usize {
        if n == 0 {
            0
        } else {
            (self.next() >> 11) as usize % n
        }
    }
}

/// One user gesture. Indices are raw numbers resolved against the board
/// (modulo) when applied, so the same script is meaningful on any game.
#[derive(Clone, Debug)]
pub enum Act {
    /// Pick the `n`-th legal move and drag it.
    Legal(u32),
    Drag(u32, u32, u32),
    Click(u32, u32),
    Double(u32, u32),
    Right(u32, u32),
    Undo,
    Redo,
    UndoAll,
    RedoAll,
    Fast,
}

/// Snapshot of cards and hidden flags.
pub type Cells = Vec<(Vec<u8>, Vec<bool>)>;

pub fn snap(b: &Board) -> Cells {
    b.cells()
        .iter()
        .map(|c| (c.cards.iter().map(|x| x.0).collect(), c.hidden.clone()))
        .collect()
}

pub fn multiset(b: &Board) -> Vec<u8> {
    let mut v: Vec<u8> = b
        .cells()
        .iter()
        .flat_map(|c| c.cards.iter().map(|x| x.0))
        .collect();
    v.sort_unstable();
    v
}

/// Apply a gesture. Resolves raw indices to valid ones.
pub fn apply(b: &mut Board, a: &Act) {
    let n = b.cells().len();
    if n == 0 {
        return;
    }
    let cell = |x: u32| (x as usize % n) as i32;
    let ind =
        |b: &Board, c: i32, x: u32| (x as usize % (b.cell(c as usize).cards.len() + 1)) as i32;
    match *a {
        Act::Legal(k) => {
            let l = b.legal_moves();
            if let Some(m) = l.get(k as usize % l.len().max(1)) {
                b.drag(m.src, m.ind, m.dest);
            } else if !(0..n).any(|i| b.cell(i).kind() == CELL_STOCK) {
                // nothing to do
            } else {
                // nothing legal: click the first stock, else a random cell
                let s = (0..n).find(|&i| b.cell(i).kind() == CELL_STOCK).unwrap();
                b.click(s as i32, 0);
            }
        }
        Act::Drag(s, i, d) => {
            let s = cell(s);
            let i = ind(b, s, i);
            b.drag(s, i, cell(d));
        }
        Act::Click(c, i) => {
            let c = cell(c);
            let i = ind(b, c, i);
            b.click(c, i);
        }
        Act::Double(c, i) => {
            let c = cell(c);
            let i = ind(b, c, i);
            b.double_click(c, i);
        }
        Act::Right(c, i) => {
            let c = cell(c);
            let i = ind(b, c, i);
            b.right_click(c, i);
        }
        Act::Undo => {
            b.undo();
        }
        Act::Redo => {
            b.redo();
        }
        Act::UndoAll => {
            b.undo_all();
        }
        Act::RedoAll => {
            b.redo_all();
        }
        Act::Fast => {
            b.fast_forward();
        }
    }
}

/// Check the structural invariants that must hold at every moment.
/// `initial` is the sorted multiset of the dealt cards.
pub fn check_invariants(b: &Board, initial: &[u8]) -> Result<(), String> {
    for (i, c) in b.cells().iter().enumerate() {
        if c.cards.len() != c.hidden.len() {
            return Err(format!("cell {i}: cards/hidden length mismatch"));
        }
    }
    if multiset(b) != initial {
        return Err("card multiset changed (card lost or duplicated)".into());
    }
    if b.total_cards() as usize != initial.len() {
        return Err("total_cards changed".into());
    }
    let p = b.done_percent();
    if !(0..=100).contains(&p) {
        return Err(format!("done_percent {p} out of 0..=100"));
    }
    if b.undo_pos() > b.undo_records().len() || b.redo_pos() > b.undo_records().len() {
        return Err("undo/redo position beyond history".into());
    }
    if b.moves() < 0 {
        return Err("negative move count".into());
    }
    Ok(())
}

/// The dealt deck must be a sub-multiset of the game's deck: only the game's
/// ranks and suits, at most `decks` copies of each (rank, suit).
pub fn check_deck(def: &GameDef, b: &Board) -> Result<(), String> {
    let mut count = [[0i32; 4]; 14];
    for c in b.cells().iter().flat_map(|c| c.cards.iter()) {
        let (r, s) = (c.rank(), c.suit());
        if !def.ranks.contains(r as u8) {
            return Err(format!("rank {r} is not in the game"));
        }
        let ok = [
            def.suits.hearts,
            def.suits.diamonds,
            def.suits.clubs,
            def.suits.spades,
        ][s as usize];
        if !ok {
            return Err(format!("suit {s} is not in the game"));
        }
        count[r as usize][s as usize] += 1;
    }
    for (r, row) in count.iter().enumerate().skip(1).take(13) {
        for (s, &n) in row.iter().enumerate().take(4) {
            if n > def.decks {
                return Err(format!(
                    "{n} copies of rank {r} suit {s}, decks={}",
                    def.decks
                ));
            }
        }
    }
    Ok(())
}

/// The documented finish rule, for the kinds that can be checked from the
/// public API (`Fan` needs the private `cell_finished`).
pub fn finish_rule_holds(b: &Board) -> bool {
    use xmsol_core::rules::legacy::c::CELL_FOUNDATION;
    match b.game().map(|g| g.finish) {
        Some(FinishKind::Foundation) => b
            .cells()
            .iter()
            .all(|c| c.is_empty() || c.kind() == CELL_FOUNDATION),
        Some(FinishKind::FullFoundation) => b
            .cells()
            .iter()
            .all(|c| c.kind() != CELL_FOUNDATION || c.len() == c.def.max_count),
        Some(FinishKind::Fan) => true,
        None => false,
    }
}

/// Play a script on a fresh game; returns the final board and event stream.
/// Checks invariants after every action.
pub fn play(def: &GameDef, seed: u32, script: &[Act]) -> Result<(Board, Vec<Event>), String> {
    let mut b = Board::new();
    b.new_game_with_seed(def, seed);
    check_deck(def, &b).map_err(|e| format!("deal: {e}"))?;
    let initial = multiset(&b);
    let mut events = b.take_events();
    for (k, a) in script.iter().enumerate() {
        let was_finished = b.is_finished();
        apply(&mut b, a);
        let ev = b.take_events();
        let won_ev = ev.iter().any(|e| matches!(e, Event::Won));
        events.extend(ev);
        check_invariants(&b, &initial).map_err(|e| format!("after action #{k} {a:?}: {e}"))?;
        if b.is_finished() && !was_finished {
            if !finish_rule_holds(&b) {
                return Err(format!(
                    "after action #{k} {a:?}: finished but finish rule fails"
                ));
            }
            if !won_ev {
                return Err(format!(
                    "after action #{k} {a:?}: finished without Won event"
                ));
            }
        }
    }
    Ok((b, events))
}

/// Run `f(game_index)` for all games on several threads; return failures.
pub fn for_all_games<F>(f: F) -> Vec<String>
where
    F: Fn(usize, &GameDef) -> Result<(), String> + Sync,
{
    let g = games();
    let n = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4)
        .min(16);
    let next = std::sync::atomic::AtomicUsize::new(0);
    let out = std::sync::Mutex::new(Vec::new());
    std::thread::scope(|s| {
        for _ in 0..n {
            s.spawn(|| {
                loop {
                    let k = next.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    if k >= g.len() {
                        break;
                    }
                    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(k, &g[k])));
                    match r {
                        Ok(Ok(())) => {}
                        Ok(Err(e)) => out
                            .lock()
                            .unwrap()
                            .push(format!("[{k}] {}: {e}", g[k].name)),
                        Err(p) => {
                            let m = p
                                .downcast_ref::<String>()
                                .cloned()
                                .or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string()))
                                .unwrap_or_default();
                            out.lock()
                                .unwrap()
                                .push(format!("[{k}] {}: PANIC {m}", g[k].name));
                        }
                    }
                }
            });
        }
    });
    let mut v = out.into_inner().unwrap();
    v.sort();
    v
}
