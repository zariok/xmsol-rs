use std::path::PathBuf;
use xmsol_core::rules::legacy::c::*;
use xmsol_core::rules::*;
use xmsol_rules::*;

fn standard() -> Vec<GameDef> {
    let p = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets/rules/standard.xml");
    load_file(p).unwrap()
}

fn game(name: &str) -> GameDef {
    find_game(&standard(), name)
        .unwrap_or_else(|| panic!("no game {name}"))
        .clone()
}

#[test]
fn all_200_games_parse() {
    let games = standard();
    assert_eq!(games.len(), 200);
    let mut names: Vec<_> = games.iter().map(|g| g.name.to_lowercase()).collect();
    names.sort();
    names.dedup();
    assert_eq!(names.len(), 200, "duplicate names in standard.xml");
    for g in &games {
        assert!(!g.cells.is_empty());
        assert!(!g.expand().is_empty(), "{}", g.name);
    }
}

#[test]
fn legacy_round_trip_everything() {
    for g in standard() {
        let l = g.to_legacy();
        assert_eq!(GameDef::from_legacy(&l).unwrap(), g, "{}", g.name);
        for s in &g.cells {
            let e = s.to_legacy();
            assert_eq!(CellSpec::from_legacy(&e).unwrap(), *s);
            assert_eq!(CellDef::from_legacy(&e.cell).unwrap().to_legacy(), e.cell);
        }
        let exp = l.expand();
        assert_eq!(exp.len(), g.expand().len());
        for (raw, typed) in exp.iter().zip(g.expand()) {
            assert_eq!(CellDef::from_legacy(raw).unwrap(), typed);
            assert_eq!(typed.to_legacy(), *raw);
            assert_eq!(LegacyCellFromArray(raw.to_array()), *raw);
        }
        // parse -> legacy -> typed is the identity too
        assert!(g.diff_expanded(&exp).is_empty());
    }
}

#[allow(non_snake_case)]
fn LegacyCellFromArray(a: [i32; 25]) -> xmsol_core::rules::legacy::LegacyCell {
    xmsol_core::rules::legacy::LegacyCell::from_array(a)
}

fn arr(g: &GameDef) -> Vec<[i32; 25]> {
    g.expand()
        .iter()
        .map(|c| c.to_legacy().to_array())
        .collect()
}

#[test]
fn freecell() {
    let g = game("Freecell");
    assert_eq!((g.decks, g.autoplay, g.pair), (1, 1, Pair::None));
    assert_eq!(g.card_count(), 52);
    let a = arr(&g);
    assert_eq!(a.len(), 16);
    // foundations: x spread over w=410 (clamped to 1000-590), maxCount 13
    let fx: Vec<i32> = a[..4].iter().map(|c| c[1]).collect();
    assert_eq!(fx, [590, 726, 863, 1000]);
    assert!(
        a[..4]
            .iter()
            .all(|c| c[0] == CELL_FOUNDATION && c[13] == 13)
    );
    // in rule: ace, same suit, up, no group
    assert_eq!(
        a[0][20],
        (1 << RANK_ROT) | (SUIT_SAME << SUIT_ROT) | (SEQ_UP << SEQ_ROT) | (GROUP_NO << GROUP_ROT)
    );
    // tableau: 8 piles, 7/7/7/7/6/6/6/6 cards, alternating colour descending
    let counts: Vec<i32> = a[4..12].iter().map(|c| c[11]).collect();
    assert_eq!(counts, [7, 7, 7, 7, 6, 6, 6, 6]);
    assert_eq!(
        a[4][20],
        (SUIT_DIFFCOLOR << SUIT_ROT) | (SEQ_DOWN << SEQ_ROT) | (GROUP_NO << GROUP_ROT)
    );
    assert_eq!((a[4][2], a[4][3]), (320, DIR_DOWN));
    // 4 free cells: x spread over w=400, out rule group "no" because dir is none
    let cx: Vec<i32> = a[12..].iter().map(|c| c[1]).collect();
    assert_eq!(cx, [0, 133, 266, 400]);
    assert_eq!(a[12][21], GROUP_NO << GROUP_ROT);
    assert_eq!(a[12][20], (SEQ_NO << SEQ_ROT) | (GROUP_NO << GROUP_ROT));
}

#[test]
fn klondike() {
    let g = game("Klondike");
    let a = arr(&g);
    // 4 foundations, 7 tableau, stock, waste
    assert_eq!(a.len(), 13);
    assert_eq!(
        a[4..11].iter().map(|c| c[11]).collect::<Vec<_>>(),
        [1, 2, 3, 4, 5, 6, 7]
    );
    assert!(a[4..11].iter().all(|c| c[6] == -1)); // hide="-1"
    // stock takes the remaining 24 cards, hidden, redeal 2, deal 1
    let stock = a[11];
    assert_eq!(
        (stock[0], stock[11], stock[6], stock[8], stock[7]),
        (CELL_STOCK, 24, HIDE_ALL, 2, 1)
    );
    assert_eq!(stock[19], ONHID_BLOCKED);
    // tableau accepts any group of an alternating-colour descending sequence
    assert_eq!(a[4][20] & GROUP_MASK, 0);
    assert_eq!(g.stats().stocks, 1);
    assert_eq!(g.stats().rule_seq, SEQ_DOWN);
    assert_eq!(g.stats().rule_suit, SUIT_DIFFCOLOR);
    assert_eq!(g.stats().rule_group, 0);
    // waste is placed at x=120 and accepts only from the stock
    assert_eq!(a[12][1], 120);
    assert_eq!(a[12][20] & DEST_MASK, 1 << (CELL_STOCK as u32 + DEST_ROT));
}

#[test]
fn spider_two_suits() {
    let g = game("Spider Two Suits");
    assert_eq!(g.decks, 4);
    assert_eq!(
        g.suits,
        SuitSet {
            hearts: true,
            diamonds: false,
            clubs: false,
            spades: true
        }
    );
    assert_eq!(g.card_count(), 4 * 2 * 13);
    let a = arr(&g);
    assert_eq!(a.len(), 8 + 10 + 1);
    // 44 cards over 10 piles: first 4 get 5, others 4 ("left" shape)
    let counts: Vec<i32> = a[8..18].iter().map(|c| c[11]).collect();
    assert_eq!(counts, [5, 5, 5, 5, 4, 4, 4, 4, 4, 4]);
    assert_eq!(a[8][6], -1);
    // stock gets the remaining 104 - 44 = 60 cards; deals 10 per click
    assert_eq!(a[18][11], 60);
    assert_eq!(a[18][7], 10);
    // foundation: k all down, same suit: maxCount clamped to ranks*decks
    assert_eq!(a[0][13], 52);
    assert_eq!(a[0][20] & RANK_MASK, 13);
}

#[test]
fn pyramid_game() {
    let g = game("Pyramid");
    assert_eq!(g.pair, Pair::SumTo(13));
    let a = arr(&g);
    // pair!=0: the first foundation's inRule is overwritten ("no", noseq, no group bits)
    assert_eq!(a[0][20], (RANK_NO << RANK_ROT) | (SEQ_NO << SEQ_ROT));
    // second foundation: "k rank anysuit": maxCount clamped to suits*decks = 4
    assert_eq!(a[1][13], 4);
    // 28 reserve cells in a 7-row pyramid
    let r = &a[2..30];
    assert!(
        r.iter()
            .all(|c| c[0] == CELL_RESERVE && c[12] == SHAPE_PYRAMID && c[11] == 1)
    );
    assert_eq!((r[0][1], r[0][2]), (500, 0));
    assert_eq!((r[1][1], r[2][1]), (437, 562));
    assert_eq!((r[1][2], r[3][2]), (166, 333));
    // row 1 is blocked by the two cells below; the last row is not blocked
    assert_eq!((r[0][15], r[0][16]), (1, 2));
    assert_eq!((r[1][15], r[1][16]), (2, 3));
    assert_eq!((r[21][15], r[21][16]), (0, 0));
    // stock keeps the other 24 cards
    assert_eq!(a[30][11], 24);
    assert_eq!(a[30][6], -1);
}

#[test]
fn gaps_game() {
    let g = game("Gaps");
    let a = arr(&g);
    assert_eq!(a.len(), 1 + 4 + 48 + 1);
    assert_eq!(a[0][7], DEAL_START);
    // 4 cells on 4 lines, h=750: y spread 0,250,500,750; 'init' rule is "suit"
    assert_eq!(
        a[1..5].iter().map(|c| c[2]).collect::<Vec<_>>(),
        [0, 250, 500, 750]
    );
    assert_eq!(a[1][24], SUIT_SAME << SUIT_ROT);
    // 48 cells, 12 per line; prev rule "no suit up"
    assert_eq!(a[5][1], 83);
    assert_eq!(a[16][1], 1000);
    assert_eq!(
        a[5][23],
        (SEQ_UP << SEQ_ROT) | (SUIT_SAME << SUIT_ROT) | (RANK_NO << RANK_ROT)
    );
}
