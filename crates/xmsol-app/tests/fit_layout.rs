//! Fill-the-window layout: for every game in the library and a range of window shapes, cards are
//! never smaller than the original's formula would make them, the cards as dealt stay on the
//! board, and piles that were apart in the original game's default layout (800x570 window,
//! 71x96 cards) do not run into each other.

use egui::{Pos2, Rect, vec2};
use xmsol_app::board_view::Geometry;
use xmsol_app::session::load_games;
use xmsol_core::Board;
use xmsol_core::layout::{LayoutParams, column_coord};
use xmsol_store::Settings;

/// Boxes `[l, t, r, b]` of each pile's dealt cards.
fn boxes(p: &LayoutParams, b: &Board) -> Vec<Option<[i32; 4]>> {
    (0..b.cells().len())
        .map(|i| {
            let n = b.cell(i).len();
            if n == 0 {
                return None;
            }
            let mut r = [i32::MAX, i32::MAX, i32::MIN, i32::MIN];
            for ind in 0..n {
                let (x, y) = column_coord(p, b, i, ind);
                r = [
                    r[0].min(x),
                    r[1].min(y),
                    r[2].max(x + p.card_w),
                    r[3].max(y + p.card_h),
                ];
            }
            Some(r)
        })
        .collect()
}

fn overlap(a: [i32; 4], b: [i32; 4]) -> bool {
    a[0] < b[2] && b[0] < a[2] && a[1] < b[3] && b[1] < a[3]
}

#[test]
fn every_game_fills_the_window_without_collisions() {
    let (games, _) = load_games(None);
    assert!(games.len() > 50);
    let settings = Settings::default();
    let mut grew = 0;
    let mut cases = 0;
    for g in &games {
        let mut board = Board::new();
        board.new_game_with_seed(g, 1);
        for (w, h) in [
            (792.0, 450.0),
            (1280.0, 710.0),
            (1600.0, 400.0),
            (600.0, 800.0),
            (1920.0, 1000.0),
            (420.0, 320.0),
        ] {
            for aspect in [71.0 / 96.0, 0.64] {
                cases += 1;
                let rect = Rect::from_min_size(Pos2::ZERO, vec2(w, h));
                let fit = Geometry::new(rect, 1.0, aspect, &settings, &board).params;
                let (ocw, och) = LayoutParams::card_size_for_window(
                    w as i32,
                    h as i32,
                    (aspect * 1000.0_f32).round() as i32,
                    1000,
                );
                let orig = LayoutParams {
                    fit_fans: false,
                    fan_room: 0,
                    ..fit
                }
                .with_card(ocw.max(8), och.max(8));
                assert!(
                    fit.card_h >= orig.card_h,
                    "{} {w}x{h}: {} < {}",
                    g.name,
                    fit.card_h,
                    orig.card_h
                );
                if fit.card_h > orig.card_h {
                    grew += 1;
                }
                let (bf, bo) = (boxes(&fit, &board), boxes(&orig, &board));
                let br = boxes(&LayoutParams::default(), &board);
                let bottom = fit.height + fit.fan_room;
                for i in 0..bf.len() {
                    let (Some(a), Some(oa)) = (bf[i], bo[i]) else {
                        continue;
                    };
                    let inside = |r: [i32; 4], bot| {
                        r[0] >= 0 && r[1] >= 0 && r[2] <= fit.width && r[3] <= bot
                    };
                    assert!(
                        inside(a, bottom) || !inside(oa, orig.height),
                        "{} {w}x{h} aspect {aspect}: pile {i} leaves the board: {a:?}",
                        g.name
                    );
                    for j in i + 1..bf.len() {
                        let (Some(b), Some(ob)) = (bf[j], bo[j]) else {
                            continue;
                        };
                        let was = overlap(oa, ob) || overlap(br[i].unwrap(), br[j].unwrap());
                        assert!(
                            !overlap(a, b) || was,
                            "{} {w}x{h} aspect {aspect}: piles {i} and {j} collide: {a:?} {b:?}",
                            g.name
                        );
                    }
                }
            }
        }
    }
    // the point of it: most layouts get bigger cards
    assert!(grew * 2 > cases, "only {grew} of {cases} layouts grew");
}
