mod common;
use common::*;
use xmsol_core::describe::{english, generate_rules};

#[test]
fn golden_rule_texts() {
    let games = games();
    let failures = for_all_games(|i, name, stem| {
        let r = read_json(golden().join("rules").join(format!("{stem}.json")));
        let want = r["rules_text"].as_str().unwrap();
        let got = generate_rules(&games[i], &english);
        if got != want {
            vec![format!("{name}:\n--- want\n{want:?}\n--- got\n{got:?}")]
        } else {
            vec![]
        }
    });
    for f in failures.iter().take(5) {
        eprintln!("{f}");
    }
    assert!(failures.is_empty(), "{} rule text failures", failures.len());
}
