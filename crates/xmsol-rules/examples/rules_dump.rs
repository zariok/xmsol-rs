//! Development aid: the parsed definition and one deal of the named games.
//! `cargo run -p xmsol-rules --example rules_dump -- Freecell Pyramid`
use xmsol_core::board::Board;
use xmsol_core::rules::legacy::c::*;

fn main() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let games = xmsol_rules::load_file(root.join("assets/rules/standard.xml")).unwrap();
    for name in std::env::args().skip(1) {
        let g = xmsol_rules::find_game(&games, &name).expect("game");
        let mut b = Board::new();
        b.new_game_with_seed(g, 7);
        let lg = &b.game().unwrap().rules;
        println!(
            "== {} pair={} decks={} finish={:?}",
            lg.name,
            lg.pair,
            lg.decks,
            b.game().unwrap().finish
        );
        let mut ci = 0;
        for e in &lg.cells {
            let c = &e.cell;
            let lens: Vec<String> = (0..e.repeat)
                .map(|k| {
                    let cell = b.cell(ci + k as usize);
                    let hid = (0..cell.len()).filter(|&j| cell.is_hidden(j)).count();
                    format!("{}/{}", cell.len(), hid)
                })
                .collect();
            ci += e.repeat as usize;
            println!(
                "  kind={} x{} lens(len/hidden)={:?}\n    in={:#010x} out={:#010x} same={:#010x} prev={:#010x} start={:#010x}\n    deal={} redeal={} max={} show={} blocked={:?} onhid={} hide={} shape={} fill={} startcount={} dir={} auto={}",
                c.kind,
                e.repeat,
                lens,
                c.in_rule,
                c.out_rule,
                c.same_rule,
                c.prev_rule,
                c.start_rule,
                c.deal,
                c.redeal,
                c.max_count,
                c.max_show,
                c.blocked_by,
                c.onhid,
                c.hide_style,
                c.shape,
                c.fill,
                c.start_count,
                c.dir,
                c.autoplay
            );
            let r = c.in_rule;
            println!(
                "    in: rank={} clr={} suit={} seq={} cont={} group={} dest={:#x}",
                (r & RANK_MASK) >> RANK_ROT,
                (r & CLR_MASK) >> CLR_ROT,
                (r & SUIT_MASK) >> SUIT_ROT,
                (r & SEQ_MASK) >> SEQ_ROT,
                (r & CONT_MASK) != 0,
                (r & GROUP_MASK) >> GROUP_ROT,
                (r & DEST_MASK) >> DEST_ROT
            );
        }
    }
}
