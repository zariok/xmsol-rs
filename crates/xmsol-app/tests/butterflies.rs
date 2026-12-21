//! The origami butterfly win animation.

use std::sync::Arc;
use std::time::Instant;

use egui::{Color32, ColorImage, Context, Id, LayerId, Order, Painter, Pos2, RawInput, Rect, vec2};
use xmsol_app::theme::{CardFace, CardPainter, Suit, ThemeLibrary, ThemeSelection};
use xmsol_app::win_anim::butterfly::{Butterflies, EXIT_SPREAD, FOLD, LIFT, Stage, flight_scale};
use xmsol_app::win_anim::card_bitmap::CardBitmap;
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

fn started(n: usize, seed: u32, flight: f32) -> Butterflies {
    let mut b = Butterflies::default();
    b.start(setup(n, [1280, 720], [100, 135], seed, flight));
    b
}

fn run_to_end(b: &mut Butterflies) -> f32 {
    let mut t = 0.0;
    while b.step(FIXED_DT) == AnimState::Running {
        t += FIXED_DT;
        assert!(t < b.cap() + 1.0, "never finishes");
    }
    t
}

#[test]
fn is_offered_as_a_win_animation() {
    assert_eq!(
        choose("butterflies", 1, Unlocks::ALL).unwrap().id,
        "butterflies"
    );
}

#[test]
fn same_seed_same_flight() {
    let (mut a, mut b, mut other) = (
        started(20, 5, 6.0),
        started(20, 5, 6.0),
        started(20, 6, 6.0),
    );
    let pos = |f: &Butterflies| f.flock().iter().map(|b| b.pos).collect::<Vec<_>>();
    let mut differed = false;
    for _ in 0..1200 {
        a.step(FIXED_DT);
        b.step(FIXED_DT);
        other.step(FIXED_DT);
        assert_eq!(pos(&a), pos(&b));
        differed |= pos(&a) != pos(&other);
    }
    assert!(differed);
}

#[test]
fn cards_leave_in_order_within_a_few_seconds() {
    for n in [1, 52, 208] {
        let mut b = started(n, 3, 5.0);
        let mut last = 0;
        let mut t = 0.0;
        while b.launched() < n {
            b.step(FIXED_DT);
            t += FIXED_DT;
            assert!(b.launched() >= last);
            last = b.launched();
            assert!(t < 3.2, "{n} cards: still launching at {t}s");
        }
        // launch order is setup order
        let launches: Vec<f32> = b.flock().iter().map(|f| f.launch).collect();
        assert!(launches.windows(2).all(|w| w[0] <= w[1]));
    }
}

#[test]
fn butterflies_fold_then_fly_and_stay_on_the_board() {
    let (w, h, cw) = (1280.0_f32, 720.0_f32, 100.0_f32);
    let mut b = started(52, 9, 10.0);
    let end = b.flight_end();
    let mut all_flying = false;
    while b.time_for_tests() < end {
        b.step(FIXED_DT);
        let t = b.time_for_tests();
        for f in b.flock() {
            let age = t - f.launch;
            let expect = if age < 0.0 {
                Stage::Waiting
            } else if age < LIFT {
                Stage::Lifting
            } else if age < LIFT + FOLD {
                Stage::Folding
            } else {
                Stage::Flying
            };
            assert_eq!(f.stage, expect, "card {} at {t}", f.card);
            if f.stage == Stage::Flying {
                assert!(
                    f.pos[0] >= -0.5 * cw
                        && f.pos[0] <= w + 0.5 * cw
                        && f.pos[1] >= -0.5 * cw
                        && f.pos[1] <= h + 0.5 * cw,
                    "card {} off the board at {t}: {:?}",
                    f.card,
                    f.pos
                );
            }
        }
        all_flying |= b.flock().iter().all(|f| f.stage == Stage::Flying);
    }
    assert!(all_flying);
    // spread over the board, not bunched up
    let xs: Vec<f32> = b.flock().iter().map(|f| f.pos[0]).collect();
    let ys: Vec<f32> = b.flock().iter().map(|f| f.pos[1]).collect();
    let spread = |v: &[f32]| {
        v.iter().copied().fold(f32::MIN, f32::max) - v.iter().copied().fold(f32::MAX, f32::min)
    };
    assert!(
        spread(&xs) > w * 0.5 && spread(&ys) > h * 0.5,
        "{} x {}",
        spread(&xs),
        spread(&ys)
    );
}

#[test]
fn the_flight_time_is_honoured() {
    let short = started(52, 4, 3.0);
    let long = started(52, 4, 20.0);
    assert!((long.flight_end() - short.flight_end() - 17.0).abs() < 1e-3);
    let mut b = started(52, 4, 3.0);
    while b.time_for_tests() < b.flight_end() - FIXED_DT {
        b.step(FIXED_DT);
        assert!(
            b.flock()
                .iter()
                .all(|f| f.stage != Stage::Leaving && f.stage != Stage::Gone)
        );
    }
    // and after the exit spread every one is on its way out
    while b.time_for_tests() < b.flight_end() + EXIT_SPREAD + FIXED_DT {
        b.step(FIXED_DT);
    }
    assert!(
        b.flock()
            .iter()
            .all(|f| matches!(f.stage, Stage::Leaving | Stage::Gone))
    );
}

#[test]
fn every_butterfly_flies_off_the_board_before_the_cap() {
    for (n, flight) in [(1, 3.0), (52, 3.0), (52, 60.0), (104, 12.0), (208, 12.0)] {
        let mut b = started(n, n as u32, flight);
        let t = run_to_end(&mut b);
        assert!(b.flock().iter().all(|f| f.stage == Stage::Gone));
        assert_eq!(b.launched(), n);
        // they left by flying away, not because the safety cap ended it
        assert!(
            t < b.flight_end() + EXIT_SPREAD + 4.0,
            "{n} cards, {flight}s: ended at {t}, flight end {}",
            b.flight_end()
        );
    }
}

#[test]
fn crowded_boards_get_smaller_butterflies() {
    let canvas = [1280.0, 720.0];
    let card = [100.0, 135.0];
    let few = flight_scale(52, canvas, card);
    let many = flight_scale(208, canvas, card);
    assert!(many < few, "{few} {many}");
    assert!(few <= 0.6 && many >= 0.3);
    assert_eq!(flight_scale(1, canvas, card), 0.6);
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

/// Cost of a frame with 208 butterflies at 1920x1000: two simulation steps and building the
/// meshes (reported; the release figure is what matters).
#[test]
fn frame_cost_with_four_decks() {
    let ctx = Context::default();
    let lib = ThemeLibrary::new(None);
    let cp = CardPainter::new(&ctx, lib.resolve(&ThemeSelection::with_theme("classic")));
    let mut b = Butterflies::default();
    b.start(setup(208, [1920, 1000], [110, 150], 2, 12.0));
    // into full flight
    for _ in 0..(6.0 / FIXED_DT) as usize {
        b.step(FIXED_DT);
    }
    let layer = LayerId::new(Order::Foreground, Id::unique("butterfly-test"));
    let mut total = std::time::Duration::ZERO;
    let frames = 60;
    for _ in 0..frames {
        let t = Instant::now();
        b.step(FIXED_DT);
        b.step(FIXED_DT);
        frame(&ctx, || {
            let painter = Painter::new(ctx.clone(), layer, Rect::EVERYTHING);
            let env = PaintEnv {
                ctx: &ctx,
                cp: &cp,
                origin: Pos2::ZERO,
                ppp: 1.0,
            };
            b.paint(&painter, &env);
        });
        total += t.elapsed();
    }
    let avg = total / frames;
    println!("208 butterflies at 1920x1000: average frame {avg:?}");
    assert!(avg.as_secs_f32() < 0.1, "{avg:?}");
}
