//! The fireworks win animation.

use std::sync::Arc;
use std::time::Instant;

use egui::{Color32, ColorImage, Context, Id, LayerId, Order, Painter, Pos2, RawInput, Rect, vec2};
use xmsol_app::theme::{CardFace, CardPainter, Suit, ThemeLibrary, ThemeSelection};
use xmsol_app::win_anim::card_bitmap::CardBitmap;
use xmsol_app::win_anim::fireworks::{
    Burst, CLIMB, DAWN, Fireworks, Stage, launch_times, suit_outline,
};
use xmsol_app::win_anim::{
    AnimState, FIXED_DT, LaunchCard, PaintEnv, Rng, WinAnimation, WinOptions, WinSetup, choose,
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
        },
    }
}

fn started(n: usize, seed: u32) -> Fireworks {
    let mut f = Fireworks::default();
    f.start(setup(n, [1280, 720], [100, 135], seed, 12.0));
    f
}

fn run_to_end(f: &mut Fireworks) -> f32 {
    let mut t = 0.0;
    while f.step(FIXED_DT) == AnimState::Running {
        t += FIXED_DT;
        assert!(t < f.cap() + 1.0, "never finishes");
    }
    t
}

#[test]
fn is_offered_as_a_win_animation() {
    assert_eq!(choose("fireworks", 1).unwrap().id, "fireworks");
}

#[test]
fn launches_are_in_order_and_end_with_a_finale() {
    let mut rng = Rng::new(3);
    for n in [1, 9, 52, 104, 208] {
        let t = launch_times(n, &mut rng);
        assert_eq!(t.len(), n);
        assert_eq!(t[0], 0.0);
        assert!(t.windows(2).all(|w| w[0] <= w[1]), "{n}: {t:?}");
        assert!(*t.last().unwrap() <= 16.0, "{n}");
    }
    // the last fifth goes up within a second and a half
    let t = launch_times(52, &mut rng);
    assert!(t[51] - t[52 - 10] <= 1.4 + 1e-3, "{:?}", &t[40..]);
}

#[test]
fn same_seed_same_show() {
    let (mut a, mut b, mut c) = (started(30, 5), started(30, 5), started(30, 6));
    let pos = |f: &Fireworks| f.rockets().iter().map(|r| r.pos).collect::<Vec<_>>();
    let mut differed = false;
    for _ in 0..900 {
        a.step(FIXED_DT);
        b.step(FIXED_DT);
        c.step(FIXED_DT);
        assert_eq!(pos(&a), pos(&b));
        assert_eq!(a.spark_count(), b.spark_count());
        differed |= pos(&a) != pos(&c);
    }
    assert!(differed);
}

#[test]
fn cards_climb_into_the_sky_then_burst() {
    let (w, h) = (1280.0_f32, 720.0_f32);
    let mut f = started(52, 9);
    let mut peak = 0;
    while f.step(FIXED_DT) == AnimState::Running {
        let t = f.time();
        for r in f.rockets() {
            let age = t - r.launch;
            match r.stage {
                Stage::Waiting => assert!(age < 0.0),
                Stage::Climbing => {
                    assert!(age >= 0.0 && age < r.burst_after + 1e-4, "card {}", r.card);
                    assert!((0.0..=w).contains(&r.pos[0]) && (0.0..=h).contains(&r.pos[1]));
                }
                Stage::Burst => assert!(age >= r.burst_after - 1e-4),
            }
            assert!(r.burst_after <= r.climb && r.climb <= CLIMB.1);
        }
        peak = peak.max(f.spark_count());
    }
    assert!(f.rockets().iter().all(|r| r.stage == Stage::Burst));
    assert!(peak > 500, "{peak}");
    // the bursts are in the middle of the board
    let mut f = started(52, 9);
    let mut at = vec![None; 52];
    while f.step(FIXED_DT) == AnimState::Running {
        for r in f.rockets() {
            if r.stage == Stage::Burst && at[r.card].is_none() {
                at[r.card] = Some(r.pos);
            }
        }
    }
    for p in at.into_iter().map(Option::unwrap) {
        assert!(
            p[0] > w * 0.1 && p[0] < w * 0.9 && p[1] > h * 0.05 && p[1] < h * 0.7,
            "{p:?}"
        );
    }
}

#[test]
fn every_kind_of_burst_turns_up() {
    let mut seen = std::collections::HashSet::new();
    for seed in 0..6 {
        for r in started(52, seed).rockets() {
            seen.insert(format!("{:?}", r.burst));
        }
    }
    for b in [
        Burst::Peony,
        Burst::Chrysanthemum,
        Burst::Willow,
        Burst::Ring,
        Burst::Crossette,
        Burst::Crackle,
        Burst::Suit,
    ] {
        assert!(seen.contains(&format!("{b:?}")), "{b:?} never chosen");
    }
}

#[test]
fn suit_shapes_fit_the_burst() {
    use xmsol_app::theme::Suit;
    for s in Suit::ALL {
        let pts = suit_outline(s, 90);
        assert_eq!(pts.len(), 90);
        assert!(
            pts.iter().all(|p| p[0].abs() <= 1.05 && p[1].abs() <= 1.05),
            "{s:?}"
        );
    }
}

#[test]
fn the_show_ends_after_the_last_spark_and_the_sky_clears() {
    for (n, seed) in [(1, 1), (52, 2), (104, 3), (208, 4)] {
        let mut f = started(n, seed);
        let mut dark = 0.0f32;
        let t = run_to_end(&mut f);
        dark = dark.max(f.night());
        assert_eq!(f.launched(), n);
        assert_eq!(f.spark_count() + f.shard_count(), 0);
        assert_eq!(dark, 0.0, "{n}: the sky is clear at the end");
        // it ended by itself, well before the safety cap
        assert!(t < f.cap() - 2.0, "{n} cards ended at {t}, cap {}", f.cap());
        assert!(t > DAWN, "{n}");
    }
    // and the sky is dark in the middle of the show
    let mut f = started(52, 2);
    for _ in 0..(4.0 / FIXED_DT) as usize {
        f.step(FIXED_DT);
    }
    assert!(f.night() > 0.99);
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

/// Cost of a frame in the finale of a four-deck game at 1920x1000: two simulation steps and
/// building the meshes (reported; the release figure is what matters).
#[test]
fn frame_cost_in_a_four_deck_finale() {
    let ctx = Context::default();
    let lib = ThemeLibrary::new(None);
    let cp = CardPainter::new(&ctx, lib.resolve(&ThemeSelection::with_theme("classic")));
    let mut f = Fireworks::default();
    f.start(setup(208, [1920, 1000], [110, 150], 2, 12.0));
    let layer = LayerId::new(Order::Foreground, Id::unique("fireworks-test"));
    // find the busiest second: run up to the finale
    for _ in 0..(15.5 / FIXED_DT) as usize {
        f.step(FIXED_DT);
    }
    let mut total = std::time::Duration::ZERO;
    let mut most = 0;
    let frames = 90;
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
        most = most.max(f.spark_count());
    }
    let avg = total / frames;
    println!(
        "fireworks finale, 208 cards at 1920x1000: average frame {avg:?}, up to {most} sparks"
    );
    assert!(most > 1000, "{most}");
    assert!(avg.as_secs_f32() < 0.1, "{avg:?}");
}
