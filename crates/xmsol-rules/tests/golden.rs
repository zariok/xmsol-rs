//! Comparison with the golden dumps of the original C++ engine
//! (`testdata/golden/rules/*.json`, format in `testdata/golden/FORMAT.md`).
//!
//! For every game it checks (a) the `Tgame` attributes, (b) the `TcellElem`
//! templates, (c) the cells instantiated by `newGame` and their `prevInd`.

use serde_json::Value;
use std::path::PathBuf;
use xmsol_core::rules::legacy::{LegacyCell, LegacyCellElem};
use xmsol_core::rules::previous_cell_indices;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn ints(v: &Value) -> Vec<i32> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|x| x.as_i64().unwrap() as i32)
        .collect()
}

fn cell(row: &[i32]) -> LegacyCell {
    LegacyCell::from_array(row[..25].try_into().unwrap())
}

#[test]
fn golden_rule_dumps() {
    let dir = root().join("testdata/golden");
    assert!(
        dir.join("rules").is_dir(),
        "golden data missing: {}",
        dir.display()
    );
    let index: Value =
        serde_json::from_str(&std::fs::read_to_string(dir.join("index.json")).unwrap()).unwrap();
    let games = xmsol_rules::load_file(root().join("assets/rules/standard.xml")).unwrap();
    let legacy = xmsol_rules::parse_legacy(
        &std::fs::read(root().join("assets/rules/standard.xml")).unwrap(),
        "standard.xml",
    )
    .unwrap();
    let entries = index.as_array().unwrap();
    assert_eq!(entries.len(), 200);
    assert_eq!(games.len(), 200);

    let mut failures: Vec<String> = Vec::new();
    for e in entries {
        let i = e["index"].as_u64().unwrap() as usize;
        let name = e["name"].as_str().unwrap();
        let stem = e["file"].as_str().unwrap();
        let j: Value = serde_json::from_str(
            &std::fs::read_to_string(dir.join("rules").join(format!("{stem}.json"))).unwrap(),
        )
        .unwrap();
        let (g, l) = (&games[i], &legacy[i]);
        let mut fail = |m: String| failures.push(format!("{name}: {m}"));
        if g.name != name {
            fail(format!("name {} != {name}", g.name));
            continue;
        }
        // (a) game attributes
        let ga = &j["game"];
        let want = |k: &str| ga[k].as_i64().unwrap() as i32;
        for (k, got) in [
            ("pair", l.pair),
            ("decks", l.decks),
            ("suit", l.suit),
            ("rank", l.rank),
            ("autoplay", l.autoplay),
            ("cards", l.cards),
            ("stocks", l.stocks),
            ("ruleSeq", l.rule_seq),
            ("ruleSuit", l.rule_suit),
            ("ruleGroup", l.rule_group),
            ("nsuit", l.n_suit()),
            ("nrank", l.n_rank()),
        ] {
            if want(k) != got {
                fail(format!("game.{k}: golden {} != {got}", want(k)));
            }
        }
        // typed -> legacy must agree as well
        let tl = g.to_legacy();
        if tl != *l {
            fail("GameDef::to_legacy differs from the parsed legacy game".into());
        }
        // (b) templates
        let templates = j["templates"].as_array().unwrap();
        if templates.len() != tl.cells.len() {
            fail(format!(
                "template count {} != {}",
                templates.len(),
                tl.cells.len()
            ));
        }
        for (k, (t, got)) in templates.iter().zip(&tl.cells).enumerate() {
            let row = ints(t);
            let exp = LegacyCellElem {
                cell: cell(&row),
                w: row[25],
                h: row[26],
                repeat: row[27],
                lines: row[28],
            };
            let mut d = got.cell.diff(&exp.cell);
            for (n, a, b) in [
                ("w", got.w, exp.w),
                ("h", got.h, exp.h),
                ("repeat", got.repeat, exp.repeat),
                ("lines", got.lines, exp.lines),
            ] {
                if a != b {
                    d.push(format!("{n}: {a} != {b}"));
                }
            }
            for m in d {
                fail(format!("template {k}: {m} (ours != golden)"));
            }
        }
        // (c) instantiated cells and prevInd
        let cells = j["cells"].as_array().unwrap();
        let expanded = tl.expand();
        if cells.len() != expanded.len() {
            fail(format!("cell count {} != {}", expanded.len(), cells.len()));
            continue;
        }
        let prev = previous_cell_indices(&expanded);
        for (k, c) in cells.iter().enumerate() {
            let row = ints(c);
            for m in expanded[k].diff(&cell(&row)) {
                fail(format!("cell {k}: {m} (ours != golden)"));
            }
            if prev[k] != row[25] {
                fail(format!("cell {k}: prevInd {} != {}", prev[k], row[25]));
            }
        }
        // typed expansion agrees with the raw one
        let typed: Vec<LegacyCell> = g.expand().iter().map(|c| c.to_legacy()).collect();
        if typed != expanded {
            fail("typed expand() differs from raw expand()".into());
        }
    }
    assert!(
        failures.is_empty(),
        "{} mismatches:\n{}",
        failures.len(),
        failures
            .iter()
            .take(60)
            .cloned()
            .collect::<Vec<_>>()
            .join("\n")
    );
}
