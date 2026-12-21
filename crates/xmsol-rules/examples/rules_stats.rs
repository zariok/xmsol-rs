//! Development aid: which rule features the bundled games use.
use std::collections::BTreeMap;
use xmsol_core::board::Board;
use xmsol_core::rules::legacy::c::*;

fn main() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let games = xmsol_rules::load_file(root.join("assets/rules/standard.xml")).unwrap();
    let mut m: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut add = |k: String, g: &str| {
        let v = m.entry(k).or_default();
        if !v.iter().any(|x| x == g) {
            v.push(g.to_string());
        }
    };
    for g in &games {
        let mut b = Board::new();
        b.new_game_with_seed(g, 7);
        let lg = &b.game().unwrap().rules;
        let n = lg.name.as_str();
        add(format!("finish {:?}", b.game().unwrap().finish), n);
        if lg.pair != 0 {
            add(format!("pair {}", lg.pair), n);
        }
        for e in &lg.cells {
            let c = &e.cell;
            let k = ["cell", "found", "tab", "res", "stock", "waste"][c.kind as usize];
            for (rn, r) in [
                ("in", c.in_rule),
                ("out", c.out_rule),
                ("same", c.same_rule),
                ("prev", c.prev_rule),
                ("start", c.start_rule),
            ] {
                if r == 0 {
                    continue;
                }
                add(format!("{k} {rn} rank {}", (r & RANK_MASK) >> RANK_ROT), n);
                add(format!("{k} {rn} clr {}", (r & CLR_MASK) >> CLR_ROT), n);
                add(format!("{k} {rn} suit {}", (r & SUIT_MASK) >> SUIT_ROT), n);
                add(
                    format!(
                        "{k} {rn} seq {}{}",
                        (r & SEQ_MASK) >> SEQ_ROT,
                        if r & CONT_MASK != 0 { "c" } else { "" }
                    ),
                    n,
                );
                add(
                    format!("{k} {rn} group {}", (r & GROUP_MASK) >> GROUP_ROT),
                    n,
                );
                add(
                    format!("{k} {rn} dest {:#x}", (r & DEST_MASK) >> DEST_ROT),
                    n,
                );
            }
            add(format!("{k} deal {}", c.deal), n);
            add(format!("{k} redeal {}", c.redeal), n);
            add(format!("{k} hide {}", c.hide_style), n);
            add(format!("{k} onhid {}", c.onhid), n);
            add(format!("{k} blocked {:?}", c.blocked_by), n);
            add(format!("{k} fill {}", c.fill), n);
            add(format!("{k} max {}", c.max_count), n);
            add(format!("{k} show {}", c.max_show), n);
            add(format!("{k} shuffle {}", c.shuffle), n);
            add(format!("{k} shape {}", c.shape), n);
            add(format!("{k} autoplay {}", c.autoplay), n);
            add(format!("{k} prevdir {}", c.prev_dir), n);
        }
    }
    for (k, v) in &m {
        let s: Vec<_> = v.iter().take(4).cloned().collect();
        println!("{k:28} {:3} {}", v.len(), s.join(" | "));
    }
}
