#![allow(dead_code)]
//! Shared helpers of the golden tests.

use serde_json::Value;
use std::path::PathBuf;
use xmsol_core::rules::GameDef;

pub fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

pub fn golden() -> PathBuf {
    root().join("testdata/golden")
}

pub fn read_json(path: PathBuf) -> Value {
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

pub fn games() -> Vec<GameDef> {
    xmsol_rules::load_file(root().join("assets/rules/standard.xml")).unwrap()
}

/// `(index, name, stem)` of the golden games.
pub fn index() -> Vec<(usize, String, String)> {
    let v = read_json(golden().join("index.json"));
    v.as_array()
        .unwrap()
        .iter()
        .map(|e| {
            (
                e["index"].as_u64().unwrap() as usize,
                e["name"].as_str().unwrap().to_string(),
                e["file"].as_str().unwrap().to_string(),
            )
        })
        .collect()
}

pub fn ints(v: &Value) -> Vec<i64> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|x| x.as_i64().unwrap())
        .collect()
}

/// Run `f(game_index)` for all games on several threads; collect failures.
pub fn for_all_games<F>(f: F) -> Vec<String>
where
    F: Fn(usize, &str, &str) -> Vec<String> + Sync,
{
    let idx = index();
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
                    if k >= idx.len() {
                        break;
                    }
                    let (i, name, stem) = &idx[k];
                    let r = f(*i, name, stem);
                    out.lock().unwrap().extend(r);
                }
            });
        }
    });
    let mut v = out.into_inner().unwrap();
    v.sort();
    v
}
