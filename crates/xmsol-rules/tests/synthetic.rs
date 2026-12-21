use xmsol_core::rules::legacy::c::*;
use xmsol_core::rules::*;
use xmsol_rules::*;

fn one(xml: &str) -> GameDef {
    let mut g = parse_str(xml, "t.xml").unwrap();
    assert_eq!(g.len(), 1);
    g.remove(0)
}

fn err(xml: &str) -> String {
    parse_str(xml, "t.xml").unwrap_err().to_string()
}

fn arr(g: &GameDef) -> Vec<[i32; 25]> {
    g.expand()
        .iter()
        .map(|c| c.to_legacy().to_array())
        .collect()
}

#[test]
fn braid_layout() {
    let g = one(
        r#"<xmsol><game name="b"><tableau shape="braid" repeat="4" lines="3" w="1000" h="1000" y="0"/></game></xmsol>"#,
    );
    let a = arr(&g);
    let pos: Vec<_> = a.iter().map(|c| (c[1], c[2], c[15], c[16])).collect();
    assert_eq!(
        pos,
        [
            (500, 0, 1, 2),
            (0, 500, 0, 2),
            (1000, 500, 1, 0),
            (500, 1000, 0, 0)
        ]
    );
}

#[test]
fn bind_layout() {
    let g = one(
        r#"<xmsol><game name="b"><tableau shape="bind" repeat="5" lines="2" y="0"/></game></xmsol>"#,
    );
    let a = arr(&g);
    let pos: Vec<_> = a.iter().map(|c| (c[1], c[2], c[15], c[16])).collect();
    assert_eq!(
        pos,
        [
            (0, 0, 0, 3),
            (400, 0, 2, 3),
            (800, 0, 2, 3),
            (200, 1000, 0, 0),
            (600, 1000, 0, 0)
        ]
    );
}

#[test]
fn under_next_and_waste() {
    let g = one(
        r#"<xmsol><game name="u"><reserve repeat="3" under="next"/><reserve repeat="2" under="next+1" under2="1"/><waste/><cell under="waste"/></game></xmsol>"#,
    );
    let a = arr(&g);
    // first batch: repeat-j; second: repeat-j+1; the cell after the waste at index 5 gets 5-6 = -1
    assert_eq!(
        a.iter().map(|c| c[16]).collect::<Vec<_>>(),
        [3, 2, 1, 3, 2, 0, -1]
    );
}

#[test]
fn hdcs_colours() {
    let g = one(
        r#"<xmsol><game name="h"><foundation repeat="4">hsdc</foundation><foundation repeat="4"><init>cdhs</init></foundation></game></xmsol>"#,
    );
    let a = arr(&g);
    let col = |r: i32| (r & CLR_MASK) >> CLR_ROT;
    assert_eq!(
        a[..4].iter().map(|c| col(c[20])).collect::<Vec<_>>(),
        [CLR_HEART, CLR_SPADE, CLR_DIAMOND, CLR_CLUB]
    );
    assert_eq!(
        a[4..].iter().map(|c| col(c[24])).collect::<Vec<_>>(),
        [CLR_CLUB, CLR_DIAMOND, CLR_HEART, CLR_SPADE]
    );
}

#[test]
fn shapes() {
    let counts = |shape: &str, repeat: i32, count: i32| -> Vec<i32> {
        let g = one(&format!(
            r#"<xmsol><game name="s"><tableau shape="{shape}" repeat="{repeat}" count="{count}"/></game></xmsol>"#
        ));
        arr(&g).iter().map(|c| c[11]).collect()
    };
    assert_eq!(counts("left", 4, 10), [3, 3, 2, 2]);
    assert_eq!(counts("right", 4, 10), [2, 2, 3, 3]);
    assert_eq!(counts("center", 4, 10), [2, 3, 3, 2]);
    assert_eq!(counts("side", 4, 10), [3, 2, 2, 3]);
    assert_eq!(counts("first", 4, 10), [1, 3, 3, 3]);
    assert_eq!(counts("last", 4, 10), [3, 3, 3, 1]);
    assert_eq!(counts("incr", 4, 10), [1, 2, 3, 4]);
    assert_eq!(counts("decr", 4, 10), [4, 3, 2, 1]);
    assert_eq!(counts("incr2", 4, 12), [0, 2, 4, 6]);
    assert_eq!(counts("decr2", 4, 12), [6, 4, 2, 0]);
    assert_eq!(counts("incr", 4, 14), [2, 3, 4, 5]);
}

#[test]
fn defaults_per_kind() {
    let g = one(
        r#"<xmsol><game><cell/><foundation/><tableau/><reserve/><stock/><waste/></game></xmsol>"#,
    );
    assert_eq!(g.name, "Unknown");
    let k = |i: usize| g.cells[i].cell.to_legacy();
    assert_eq!(k(2).dir, DIR_DOWN);
    assert_eq!(k(2).y, 320);
    assert_eq!(k(2).start_count, 0x7fff);
    assert_eq!(
        k(2).in_rule,
        (SEQ_DOWN << SEQ_ROT) | (GROUP_NO << GROUP_ROT)
    );
    assert_eq!(k(4).hide_style, HIDE_ALL);
    assert_eq!(k(4).onhid, ONHID_BLOCKED);
    assert_eq!(k(4).deal, 1);
    assert_eq!(k(0).in_rule, (SEQ_NO << SEQ_ROT) | (GROUP_NO << GROUP_ROT));
    assert_eq!(k(0).out_rule, GROUP_NO << GROUP_ROT); // dir none
    assert_eq!(k(2).out_rule, 0); // dir down
    assert_eq!(
        (k(0).spacing, k(0).max_count, k(0).max_show, k(0).prev_dir),
        (100, 255, 255, PREV_LEFT)
    );
    assert_eq!(g.cells[0].width, 1000);
    assert_eq!(g.stats().stocks, 1);
    assert_eq!(g.card_count(), 52);
}

#[test]
fn check_adjustments() {
    // lines>1 with repeat==1 sets repeat; w/h clamp to the board; prev osmosis gets "no"
    let g = one(
        r#"<xmsol><game name="c"><cell x="900" y="800" lines="3"><prev>osmosis</prev></cell>
           <foundation repeat="4">up cont</foundation></game></xmsol>"#,
    );
    let c = &g.cells[0];
    assert_eq!((c.repeat, c.width, c.height), (3, 100, 200));
    assert_eq!(c.cell.prev_rule.rank, RankRule::NoFill);
    assert_eq!(c.cell.prev_rule.sequence, SeqRule::Osmosis);
    // cont foundation, repeat == decks*suits, suit same by default and decks==1: unchanged
    assert_eq!(g.cells[1].cell.max_count, 255);
    let g = one(
        r#"<xmsol><game name="c" decks="2"><foundation repeat="8">up cont</foundation></game></xmsol>"#,
    );
    assert_eq!(g.cells[0].cell.max_count, 13);
    let g = one(
        r#"<xmsol><game name="c"><foundation repeat="4">up cont anysuit</foundation></game></xmsol>"#,
    );
    assert_eq!(g.cells[0].cell.max_count, 13);
}

#[test]
fn game_without_cells_is_dropped() {
    let g = parse_str(
        r#"<xmsol><game name="empty"/><game name="x"><cell/></game></xmsol>"#,
        "t",
    )
    .unwrap();
    assert_eq!(g.len(), 1);
    assert_eq!(g[0].name, "x");
}

#[test]
fn suit_rank_pair_attributes() {
    let g = one(
        r#"<xmsol><game name="a" suit="hd" rank="a 10jqk92" pair="rankcolor" autoplay="0"><cell/></game></xmsol>"#,
    );
    assert_eq!(g.suits.to_legacy(), 0b0011);
    assert!(
        g.ranks.contains(1) && g.ranks.contains(10) && g.ranks.contains(11) && g.ranks.contains(13)
    );
    assert!(g.ranks.contains(9) && g.ranks.contains(2) && !g.ranks.contains(3));
    assert_eq!(g.ranks.count(), 7);
    assert_eq!(g.pair, Pair::SameRankAndColor);
    assert_eq!(g.autoplay, 0);
    let g = one(r#"<xmsol><game name="a" pair="13"><cell/></game></xmsol>"#);
    assert_eq!(g.pair, Pair::SumTo(13));
}

#[test]
fn deal_fill_sets_fill_once() {
    let g = one(
        r#"<xmsol><game name="a"><stock deal="fill"/><stock fill="3" deal="fill"/><stock deal="fill" fill="3"/></game></xmsol>"#,
    );
    let f: Vec<_> = g.cells.iter().map(|c| c.cell.fill).collect();
    assert_eq!(f, [1, 3, 3]);
    assert_eq!(g.cells[0].cell.deal, Deal::Fill);
}

#[test]
fn xml_quirks() {
    // unquoted values, character references, comments, BOM, UTF-8 names, CR LF
    let src = "\u{feff}<?xml version=\"1.0\"?>\r\n<!-- c -->\r\n<xmsol>\r\n<game name='Caf\u{e9} &amp; &#x41;&#66;&bogus;' decks=2>\r\n<cell repeat=2 />\r\n</game></xmsol>";
    let bytes = src.as_bytes();
    // unquoted values are reported (as the original does) but still understood
    let (games, errors) = parse_legacy_lenient(bytes, "t");
    assert_eq!(errors.len(), 2, "{errors:?}"); // decks=2 and repeat=2
    assert!(errors.iter().all(|e| e.message.contains("quotation")));
    let g = &games[0];
    assert_eq!(g.name, "Caf\u{e9} & AB&");
    assert_eq!(g.decks, 2);
    assert_eq!(g.cells[0].repeat, 2);
}

#[test]
fn non_xmsol_root_yields_nothing() {
    assert!(
        parse_str("<foo><game name='x'><cell/></game></foo>", "t")
            .unwrap()
            .is_empty()
    );
    assert!(parse_str("", "t").unwrap().is_empty());
    assert!(parse_str("garbage", "t").unwrap().is_empty());
}

#[test]
fn error_messages() {
    let e = err("<xmsol>\n<game name=\"x\" bogus=\"1\"><cell/></game></xmsol>");
    assert!(e.starts_with("t.xml:2:"), "{e}");
    assert!(
        e.contains("Unknown attribute") && e.contains("`bogus`") && e.contains("<game>"),
        "{e}"
    );

    let e = err("<xmsol><game name=\"x\">\n<tableau>\n  alter frobnicate</tableau></game></xmsol>");
    assert!(
        e.contains("Unknown word `frobnicate`")
            && e.contains("<tableau>")
            && e.starts_with("t.xml:3:"),
        "{e}"
    );

    let e = err("<xmsol><game name=\"x\"><foundation>up down</foundation></game></xmsol>");
    assert!(e.contains("Rules overlap at `down`"), "{e}");
    let e = err("<xmsol><game name=\"x\"><foundation>noseq cont</foundation></game></xmsol>");
    assert!(e.contains("Rules overlap"), "{e}");

    let e = err("<xmsol><game name=\"x\"><cell foo=\"1\"/></game></xmsol>");
    assert!(e.contains("`foo`") && e.contains("<cell>"), "{e}");

    let e = err("<xmsol><game><bogus/></game></xmsol>");
    assert!(e.contains("Unknown element <bogus>"), "{e}");

    let e = err("<xmsol><game name=\"x></game></xmsol>");
    assert!(e.contains("Unterminated string"), "{e}");

    let e = err("<xmsol><game name=\"x\"><cell/></gam></xmsol>");
    assert!(e.contains("end tag mismatch"), "{e}");

    let e = err("<xmsol><game name x><cell/></game></xmsol>");
    assert!(e.contains("= expected after attribute name"), "{e}");

    let e = err("<xmsol><game name=\"a&amp b\"><cell/></game></xmsol>");
    assert!(e.contains("Semicolon expected"), "{e}");

    let e = err("<xmsol><game name=\"x\"><cell lines=\"0\"/></game></xmsol>");
    assert!(e.contains("lines"), "{e}");

    match load_file("does/not/exist.xml").unwrap_err() {
        RulesError::Io { path, .. } => assert!(path.ends_with("exist.xml")),
        e => panic!("{e}"),
    }
}

#[test]
fn lenient_collects_everything() {
    let (games, errors) = parse_legacy_lenient(
        b"<xmsol><game name=\"x\" bogus=\"1\"><cell wat=\"1\"/></game></xmsol>",
        "t",
    );
    assert_eq!(games.len(), 1);
    assert_eq!(errors.len(), 2);
}

#[test]
fn invalid_legacy_values_are_rejected() {
    assert!(Rule::from_legacy(0x1000000).is_err()); // unused bit 24
    assert!(Rule::from_legacy(20).is_err()); // rank 20
    assert!(Rule::from_legacy(-1).is_err());
    assert!(CellKind::from_legacy(6).is_err());
    assert!(SuitSet::from_legacy(16).is_err());
    assert!(RankSet::from_legacy(0x2000).is_err());
    let e = Shape::from_legacy(99).unwrap_err();
    assert_eq!(e.to_string(), "invalid value 99 (0x63) for shape");
}

#[test]
fn rule_round_trip_exhaustive_fields() {
    for rank in (0..=19).chain([0x100]) {
        for clr in 0..=9 {
            for suit in 0..=4 {
                for seq in 0..=15 {
                    for (cont, grp, dest) in [
                        (0, 0, 0),
                        (1, 7, 0x7e00_0000),
                        (0, 3, 1 << 27),
                        (1, 4, 1 << 30),
                    ] {
                        let v = rank
                            | (clr << 8)
                            | (suit << 12)
                            | (seq << 16)
                            | (cont << 20)
                            | (grp << 21)
                            | dest;
                        match Rule::from_legacy(v) {
                            Ok(r) => assert_eq!(r.to_legacy(), v),
                            Err(_) => assert!(rank > 19),
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn prev_cell_indices() {
    let g = one(
        r#"<xmsol><game name="p"><cell repeat="3" x="0" w="500"/><cell y="500" prev="up"/><cell x="500" prev="-2"/></game></xmsol>"#,
    );
    // cells: (0,0) (250,0) (500,0) then (0,500) prev=up -> cell 0 ; (500,0)? last: relative -2
    let p = g.previous_cell_indices();
    assert_eq!(p[0], -1); // nothing to the left
    assert_eq!(p[1], 0);
    assert_eq!(p[2], 1);
    assert_eq!(p[3], 0);
    assert_eq!(p[4], 2);
}
