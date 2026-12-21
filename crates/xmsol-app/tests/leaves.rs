//! The falling-leaves win animation.

use std::sync::Arc;
use std::time::Instant;

use egui::{Color32, ColorImage, Context, Id, LayerId, Order, Painter, Pos2, RawInput, Rect, vec2};
use xmsol_app::theme::{CardFace, CardPainter, Suit, ThemeLibrary, ThemeSelection};
use xmsol_app::win_anim::card_bitmap::CardBitmap;
use xmsol_app::win_anim::leaves::{HEAP_MAX, HOLD, Leaves, PITCH, Stage, TIP, leaf_scale};
use xmsol_app::win_anim::{
    AnimState, FIXED_DT, LaunchCard, PaintEnv, Unlocks, WinAnimation, WinOptions, WinSetup, choose,
};

fn solid(w: usize, h: usize, c: Color32) -> Arc<CardBitmap> {
    Arc::new(CardBitmap {
        image: ColorImage::filled([w, h], c),
    })
}

fn setup(n: usize, canvas: [usize; 2], card: [u32; 2], seed: u32, flight: f32) -> WinSetup {
    let face = solid(
        card[0] as usize,
        card[1] as usize,
        Color32::from_rgb(240, 238, 230),
    );
    WinSetup {
        canvas_px: canvas,
        card_px: card,
        ppp: 1.0,
        seed,
        cards: (0..n)
            .map(|i| LaunchCard {
                face: CardFace::new(1 + (i % 13) as u8, Suit::Heart),
                // four foundations along the top, like most games
                pos_px: [canvas[0] as f32 * (0.4 + 0.13 * (i % 4) as f32), 20.0],
                bitmap: face.clone(),
                cell: i % 4,
                ind: i / 4,
            })
            .collect(),
        back: solid(
            card[0] as usize,
            card[1] as usize,
            Color32::from_rgb(0, 110, 110),
        ),
        options: WinOptions {
            flight_seconds: flight,
            ..WinOptions::default()
        },
    }
}

fn started(n: usize, seed: u32) -> Leaves {
    let mut f = Leaves::default();
    f.start(setup(n, [1280, 720], [100, 135], seed, 12.0));
    f
}

fn run_to_end(f: &mut Leaves) -> f32 {
    let mut t = 0.0;
    while f.step(FIXED_DT) == AnimState::Running {
        t += FIXED_DT;
        assert!(t < f.cap() + 1.0, "never finishes");
    }
    t
}

#[test]
fn is_offered_as_a_win_animation() {
    assert_eq!(choose("leaves", 1, Unlocks::ALL).unwrap().id, "leaves");
}

#[test]
fn same_seed_same_fall() {
    let (mut a, mut b, mut c) = (started(30, 5), started(30, 5), started(30, 6));
    let pos = |f: &Leaves| f.leaves().iter().map(|l| l.pos).collect::<Vec<_>>();
    let mut differed = false;
    for _ in 0..1500 {
        a.step(FIXED_DT);
        b.step(FIXED_DT);
        c.step(FIXED_DT);
        assert_eq!(pos(&a), pos(&b));
        differed |= pos(&a) != pos(&c);
    }
    assert!(differed);
}

#[test]
fn cards_let_go_in_order() {
    let mut f = started(52, 3);
    let mut last = 0;
    while f.launched() < 52 {
        f.step(FIXED_DT);
        assert!(f.launched() >= last);
        last = f.launched();
        assert!(f.time() < 12.5, "still letting go at {}", f.time());
    }
}

#[test]
fn cards_tip_forward_and_swing_from_side_to_side_as_they_fall() {
    let w = 1280.0_f32;
    let mut f = started(52, 9);
    let n = f.leaves().len();
    let mut last: Vec<Option<[f32; 2]>> = vec![None; n];
    let mut dir = vec![0.0f32; n];
    let mut turns = vec![0u32; n];
    let mut tipped = vec![false; n];
    while f.step(FIXED_DT) == AnimState::Running {
        let t = f.time();
        for l in f.leaves() {
            if l.stage != Stage::Falling {
                continue;
            }
            assert!(
                l.pos[0] >= 0.0 && l.pos[0] <= w,
                "card {} off the side",
                l.card
            );
            if let Some(p) = last[l.card] {
                assert!(l.pos[1] >= p[1] - 1e-3, "card {} rose", l.card);
                let dx = l.pos[0] - p[0];
                if dx.abs() > 1e-3 {
                    if dir[l.card] != 0.0 && dx.signum() != dir[l.card] {
                        turns[l.card] += 1;
                    }
                    dir[l.card] = dx.signum();
                }
            }
            last[l.card] = Some(l.pos);
            if t - l.release > TIP {
                assert!(
                    l.pitch.abs() > PITCH * 0.6,
                    "card {} not tipped: {}",
                    l.card,
                    l.pitch
                );
                tipped[l.card] = true;
            }
        }
    }
    assert!(tipped.iter().all(|&x| x));
    // back and forth on the way down
    let swinging = turns.iter().filter(|&&t| t >= 2).count();
    assert!(swinging >= n * 3 / 4, "{turns:?}");
}

#[test]
fn every_card_lands_in_a_heap_at_the_bottom() {
    for (n, seed) in [(1, 1), (52, 2), (104, 3), (208, 4)] {
        let mut f = started(n, seed);
        let t = run_to_end(&mut f);
        assert_eq!(f.launched(), n);
        assert!(f.leaves().iter().all(|l| l.stage == Stage::Landed), "{n}");
        // it ended by itself, a moment after the last card settled
        let last = f
            .leaves()
            .iter()
            .filter_map(|l| l.landed_at)
            .fold(0.0, f32::max);
        assert!(t < f.cap() - 1.0, "{n}: ended at {t}, cap {}", f.cap());
        assert!(t >= last + HOLD - 0.1, "{n}");
        // the heap stays low on the board
        let h = 720.0;
        assert!(
            f.heap_top() > h * (1.0 - HEAP_MAX - 0.1),
            "{n}: heap top {}",
            f.heap_top()
        );
        for l in f.leaves() {
            assert!(
                l.pos[1] > h * 0.4 && l.pos[1] <= h,
                "{n}: card {} at {:?}",
                l.card,
                l.pos
            );
        }
        println!("{n} cards: {t:.1}s, heap top {:.0} of 720", f.heap_top());
    }
}

#[test]
fn the_pile_covers_the_whole_bottom_and_lies_flat() {
    for (n, seed) in [(52, 2), (104, 3), (156, 4)] {
        let mut f = started(n, seed);
        run_to_end(&mut f);
        // cards in every twelfth of the width
        let mut columns = [0; 12];
        for l in f.leaves() {
            columns[((l.pos[0] / 1280.0 * 12.0) as usize).min(11)] += 1;
            let off = (l.pitch.abs() - std::f32::consts::FRAC_PI_2).abs();
            assert!(off < 0.11, "{n}: card {} is off level by {off}", l.card);
        }
        assert!(columns.iter().all(|&c| c >= n / 24), "{n}: {columns:?}");
        // some face up, some face down
        let up = f.leaves().iter().filter(|l| l.pitch < 0.0).count();
        assert!(up > n / 3 && up < n, "{n}: {up}");
    }
}

#[test]
fn landed_cards_stay_put() {
    let mut f = started(52, 6);
    let mut rest = std::collections::HashMap::new();
    while f.step(FIXED_DT) == AnimState::Running {
        for l in f.leaves() {
            if l.stage == Stage::Landed {
                let p = *rest.entry(l.card).or_insert((l.pos, l.pitch, l.turn));
                assert_eq!(p, (l.pos, l.pitch, l.turn), "card {} moved", l.card);
            }
        }
    }
    assert_eq!(rest.len(), 52);
}

#[test]
fn crowded_boards_get_smaller_cards() {
    let (canvas, card) = ([1280.0, 720.0], [100.0, 135.0]);
    let few = leaf_scale(52, canvas, card);
    let many = leaf_scale(208, canvas, card);
    assert!(many < few, "{few} {many}");
    assert!(few <= 0.95 && many >= 0.35);
}

fn frame<R>(ctx: &Context, f: impl FnOnce() -> R) -> R {
    let mut out = None;
    let mut f = Some(f);
    let mut o = ctx.run_ui(
        RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1920.0, 1080.0))),
            ..Default::default()
        },
        |_| out = Some((f.take().unwrap())()),
    );
    o.textures_delta.clear();
    out.unwrap()
}

/// Cost of a frame with 208 cards, most of them on the heap, at 1920x1000 (reported).
#[test]
fn frame_cost_with_four_decks() {
    let ctx = Context::default();
    let lib = ThemeLibrary::new(None);
    let cp = CardPainter::new(&ctx, lib.resolve(&ThemeSelection::with_theme("classic")));
    let mut f = Leaves::default();
    f.start(setup(208, [1920, 1000], [110, 150], 2, 12.0));
    for _ in 0..(14.0 / FIXED_DT) as usize {
        f.step(FIXED_DT);
    }
    let layer = LayerId::new(Order::Foreground, Id::unique("leaves-test"));
    let mut total = std::time::Duration::ZERO;
    let frames = 60;
    for _ in 0..frames {
        let t = Instant::now();
        f.step(FIXED_DT);
        f.step(FIXED_DT);
        frame(&ctx, || {
            let painter = Painter::new(ctx.clone(), layer, Rect::EVERYTHING);
            let env = PaintEnv {
                ctx: &ctx,
                cp: &cp,
                origin: Pos2::ZERO,
                ppp: 1.0,
            };
            f.paint(&painter, &env);
        });
        total += t.elapsed();
    }
    let avg = total / frames;
    println!("208 falling cards at 1920x1000: average frame {avg:?}");
    assert!(avg.as_secs_f32() < 0.1, "{avg:?}");
}
