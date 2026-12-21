mod common;
use common::*;
use xmsol_core::Board;
use xmsol_core::saved::SavedMove;

/// Play pseudo-random legal moves, save the position, load it into a fresh
/// board and compare.
#[test]
fn save_and_load_position_roundtrip() {
    let games = games();
    let mut checked = 0;
    for (gi, g) in games.iter().enumerate() {
        let mut b = Board::new();
        b.new_game_with_seed(g, 12345 + gi as u32);
        let mut x: u64 = 0x9e3779b97f4a7c15 ^ gi as u64;
        for step in 0..60 {
            x = x
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let r = (x >> 33) as usize;
            let legal = b.legal_moves();
            if step % 17 == 16 {
                b.undo();
            } else if step % 23 == 22 {
                b.redo();
            } else if let Some(m) = (!legal.is_empty()).then(|| legal[r % legal.len()]) {
                b.drag(m.src, m.ind, m.dest);
            } else {
                // try stock clicks
                for i in 0..b.cells().len() {
                    if b.cell(i).kind() == 4 {
                        b.click(i as i32, 0);
                    }
                }
            }
        }
        let pos = b.save_position();
        assert_eq!(pos.moves.len(), b.undo_records().len());
        let mut c = Board::new();
        c.load_position(g, &pos);
        assert_eq!(c.number(), b.number(), "{}", g.name);
        assert_eq!(
            c.cell_strings(),
            b.cell_strings(),
            "{}: cells differ after load",
            g.name
        );
        assert_eq!(c.moves(), b.moves(), "{}: moves", g.name);
        assert_eq!(c.is_finished(), b.is_finished(), "{}", g.name);
        checked += 1;
    }
    assert_eq!(checked, 200);
}

#[test]
fn move_rel_encoding() {
    let games = games();
    let g = xmsol_rules::find_game(&games, "Klondike").unwrap();
    let mut b = Board::new();
    let mut m = Vec::new();
    for seed in 1.. {
        b.new_game_with_seed(g, seed);
        m = b.legal_moves();
        if !m.is_empty() {
            break;
        }
    }
    b.take_events();
    b.drag(m[0].src, m[0].ind, m[0].dest);
    let ev = b.take_events();
    assert!(
        ev.iter()
            .any(|e| matches!(e, xmsol_core::Event::CardsMoved { .. }))
    );
    let moves = b.export_saved_moves();
    assert!(!moves.is_empty());
    assert_eq!(moves[0].move_rel, 0);
    assert_eq!(
        moves[0],
        SavedMove {
            src: m[0].src as u8,
            dest: m[0].dest as u8,
            ind: m[0].ind as u8,
            move_rel: 0
        }
    );
}
