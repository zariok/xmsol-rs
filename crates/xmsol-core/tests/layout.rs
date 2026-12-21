mod common;
use common::*;
use xmsol_core::Board;
use xmsol_core::layout::*;

fn klondike() -> Board {
    let games = games();
    let g = xmsol_rules::find_game(&games, "Klondike").unwrap();
    let mut b = Board::new();
    b.new_game_with_seed(g, 1);
    b
}

#[test]
fn scaling() {
    let p = LayoutParams::default();
    assert_eq!(p.scale_x(0), 15);
    assert_eq!(p.scale_x(1000), 792 - 71 - 30 + 15);
    assert_eq!(p.scale_y(0), 10 + 50);
    assert_eq!(p.scale_y(1000), 518 - 96 - 20 - 68 + 10 + 50);
    let f = LayoutParams {
        flip_x: true,
        flip_y: true,
        ..p
    };
    assert_eq!(f.scale_x(0), p.scale_x(1000));
    assert_eq!(f.scale_y(1000), p.scale_y(0));
    assert_eq!(LayoutParams::card_size_for_window(792, 518, 0, 0), (71, 96));
    assert_eq!(
        LayoutParams::card_size_for_window(792, 518, 71, 96),
        (71, 96)
    );
}

#[test]
fn spacing_and_coords() {
    let b = klondike();
    let p = LayoutParams::default();
    // find a tableau pile with several cards
    let (ti, t) = b
        .cells()
        .iter()
        .enumerate()
        .filter(|(_, c)| c.kind() == 2)
        .nth(3)
        .unwrap();
    let sp = p.spacing(t);
    assert_eq!(sp.dx, 0);
    assert_eq!(sp.dy, 20 * 100 * 96 / 9600);
    assert_eq!(sp.hdy, 7 * 100 * 96 / 9600);
    let (x0, y0) = column_coord(&p, &b, ti, 0);
    assert_eq!((x0, y0), (p.scale_x(t.def.x), p.scale_y(t.def.y)));
    // card 1 of the 4th pile: card 0 is face down
    assert!(t.is_hidden(0));
    let (_, y1) = column_coord(&p, &b, ti, 1);
    assert_eq!(y1, y0 + sp.hdy);
    let (_, y3) = column_coord(&p, &b, ti, 3);
    assert_eq!(y3, y0 + 3 * sp.hdy);
}

#[test]
fn hit_testing() {
    let b = klondike();
    let p = LayoutParams::default();
    for (ci, c) in b.cells().iter().enumerate() {
        for ind in 0..c.len().max(1) {
            let (x, y) = column_coord(&p, &b, ci, ind);
            let h = hit_test(&p, &b, x + 3, y + 4, None).expect("hit");
            // a later card of the same pile or later pile may cover the corner
            // only if it overlaps; the top card of every pile is always found
            if ind == c.len() - 1 || c.is_empty() {
                assert_eq!(
                    (h.cell, h.ind),
                    (ci, ind.max(0) as usize),
                    "pile {ci} card {ind}"
                );
                assert_eq!(h.offset, (-3, -4));
            }
        }
    }
    assert!(hit_test(&p, &b, 0, 0, None).is_none());
    // dragging: the centre of the dragged card decides
    let (ci, c) = b
        .cells()
        .iter()
        .enumerate()
        .find(|(_, c)| c.kind() == 2 && c.len() > 1)
        .unwrap();
    let (x, y) = column_coord(&p, &b, ci, c.len() - 1);
    let h = hit_test(
        &p,
        &b,
        x + p.card_w / 2 - 10,
        y + 5,
        Some((10 - p.card_w / 2, -p.card_h / 2 + 3 - 5 + 5)),
    );
    assert!(h.is_some());
}
