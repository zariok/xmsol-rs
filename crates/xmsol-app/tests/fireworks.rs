//! The fireworks win animation.

use std::sync::Arc;
use std::time::Instant;

use egui::{Color32, ColorImage, Context, Id, LayerId, Order, Painter, Pos2, RawInput, Rect, vec2};
use xmsol_app::theme::{CardFace, CardPainter, Suit, ThemeLibrary, ThemeSelection};
use xmsol_app::win_anim::card_bitmap::CardBitmap;
use xmsol_app::win_anim::fireworks::{
    CLIMB, Colors, DAWN, DROP, Fireworks, GATHER, PAD_SCALE, PAUSE, Sequence, Stage, Style,
    TOP_SCALE, in_suit, schedule, suit_outline,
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
            ..WinOptions::default()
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
fn the_show_starts_slowly_and_ends_in_a_grand_finale() {
    let canvas = [1280.0, 720.0];
    for (n, seed) in [(1, 1), (5, 2), (52, 3), (104, 4), (208, 5)] {
        let mut rng = Rng::new(seed);
        let s = schedule(n, canvas, &mut rng);
        assert_eq!(s.len(), n);
        assert!((s[0].launch - GATHER).abs() < 1e-4);
        assert!(s.windows(2).all(|w| w[0].launch <= w[1].launch), "{n}");
        for x in &s {
            let climb = x.burst_time - x.launch;
            assert!(
                climb >= CLIMB.0 - 1e-3 && climb <= CLIMB.1 + 1e-3,
                "{n}: {climb}"
            );
            assert!(x.at[1] < x.pad[1], "{n}: bursts above its launch spot");
        }
    }
    let mut rng = Rng::new(9);
    let s = schedule(52, canvas, &mut rng);
    let mut bursts: Vec<f32> = s.iter().map(|x| x.burst_time).collect();
    bursts.sort_by(f32::total_cmp);
    // single opening shells, a long pause apart
    assert!(s.iter().filter(|x| x.sequence == Sequence::Opening).count() >= 2);
    assert!(bursts[1] - bursts[0] >= PAUSE.0 - 0.1, "{bursts:?}");
    // the finale fires the last quarter or more in a few seconds, then the salute together
    let finale: Vec<f32> = s
        .iter()
        .filter(|x| x.sequence == Sequence::Finale)
        .map(|x| x.burst_time)
        .collect();
    assert!(finale.len() >= 13, "{}", finale.len());
    let span = finale.iter().copied().fold(0.0, f32::max)
        - finale.iter().copied().fold(f32::MAX, f32::min);
    assert!(span <= 8.0);
    let opening_rate = 3.0 / (bursts[2] - bursts[0]);
    let finale_rate = finale.len() as f32 / span;
    assert!(
        finale_rate > 3.0 * opening_rate,
        "{opening_rate} {finale_rate}"
    );
    let salute: Vec<f32> = s
        .iter()
        .filter(|x| x.sequence == Sequence::Salute)
        .map(|x| x.burst_time)
        .collect();
    assert_eq!(salute.len(), 5);
    assert!(salute.iter().all(|&t| t == salute[0]));
    assert_eq!(salute[0], *bursts.last().unwrap());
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
fn all_cards_go_down_first_then_only_climb_and_burst() {
    let (w, h) = (1280.0_f32, 720.0_f32);
    let mut f = started(52, 9);
    let mut peak = 0;
    let mut last_y = vec![f32::MAX; 52];
    while f.step(FIXED_DT) == AnimState::Running {
        let t = f.time();
        for r in f.rockets() {
            let age = t - r.leaves;
            // nothing comes down once the show has begun
            if t >= GATHER {
                assert!(!matches!(r.stage, Stage::Waiting | Stage::Dropping));
            } else {
                assert!(!matches!(r.stage, Stage::Climbing | Stage::Burst));
            }
            match r.stage {
                Stage::Waiting => assert!(age < 0.0),
                Stage::Dropping => assert!((0.0..DROP + 1e-4).contains(&age)),
                Stage::Ready => assert!(age >= DROP - 1e-4 && r.pos == r.slot.pad),
                Stage::Climbing => {
                    assert_eq!(r.folded(t), 1.0, "card {} is not folded yet", r.card);
                    assert!(
                        t >= r.slot.launch - 1e-4 && t < r.slot.burst_time + 1e-4,
                        "card {}",
                        r.card
                    );
                    // always going up
                    assert!(r.pos[1] <= last_y[r.card] + 1e-3, "card {} sank", r.card);
                    last_y[r.card] = r.pos[1];
                }
                Stage::Burst => assert!(t >= r.slot.burst_time - 1e-4),
            }
            if r.stage != Stage::Waiting {
                assert!((0.0..=w).contains(&r.pos[0]) && (0.0..=h).contains(&r.pos[1]));
            }
        }
        peak = peak.max(f.spark_count());
    }
    assert!(f.rockets().iter().all(|r| r.stage == Stage::Burst));
    assert!(peak > 1000, "{peak}");
}

/// The rockets fly off into the background: smaller and smaller until they burst far away.
#[test]
fn rockets_get_smaller_all_the_way_to_their_burst() {
    let mut f = started(52, 3);
    let mut last = [PAD_SCALE; 52];
    while f.step(FIXED_DT) == AnimState::Running {
        for (r, last) in f.rockets().iter().zip(&mut last) {
            if r.stage == Stage::Climbing {
                assert!(r.scale < *last, "{}: {} then {last}", r.card, r.scale);
                *last = r.scale;
            }
        }
    }
    for l in last {
        assert!(l < TOP_SCALE * 1.02, "{l}");
    }
}

#[test]
fn every_style_colouring_and_sequence_turns_up() {
    let mut styles = std::collections::HashSet::new();
    let mut colors = std::collections::HashSet::new();
    let mut seqs = std::collections::HashSet::new();
    for seed in 0..8 {
        let mut rng = Rng::new(seed);
        for s in schedule(52, [1280.0, 720.0], &mut rng) {
            styles.insert(s.style);
            colors.insert(s.colors);
            seqs.insert(s.sequence);
        }
    }
    for s in [
        Style::Outline,
        Style::Filled,
        Style::Double,
        Style::Streak,
        Style::Willow,
        Style::Crackle,
        Style::Crossette,
        Style::Pistil,
    ] {
        assert!(styles.contains(&s), "{s:?}");
    }
    for c in [
        Colors::Solid,
        Colors::Alternating,
        Colors::Rainbow,
        Colors::Change,
        Colors::SilverTips,
    ] {
        assert!(colors.contains(&c), "{c:?}");
    }
    for q in [
        Sequence::Opening,
        Sequence::MirrorPair,
        Sequence::Chase,
        Sequence::Fan,
        Sequence::Ladder,
        Sequence::WillowCurtain,
        Sequence::CracklingFront,
        Sequence::Finale,
        Sequence::Salute,
    ] {
        assert!(seqs.contains(&q), "{q:?}");
    }
}

#[test]
fn suit_shapes_fit_the_burst() {
    use xmsol_app::theme::Suit;
    for s in Suit::ALL {
        let pts = suit_outline(s, 90);
        assert_eq!(pts.len(), 90);
        assert!(
            pts.iter()
                .all(|(p, _)| p[0].abs() <= 1.05 && p[1].abs() <= 1.05),
            "{s:?}"
        );
        // evenly round the outline
        assert!(pts.windows(2).all(|w| w[0].1 < w[1].1), "{s:?}");
        assert!(in_suit(s, [0.0, 0.0]) || in_suit(s, [0.0, -0.4]), "{s:?}");
        assert!(
            !in_suit(s, [0.97, 0.97]) && !in_suit(s, [-0.97, -0.97]),
            "{s:?}"
        );
    }
    // the stem is part of spades and clubs only
    assert!(in_suit(Suit::Spade, [0.0, 0.9]) && in_suit(Suit::Club, [0.0, 0.9]));
    assert!(!in_suit(Suit::Heart, [0.0, 0.9]));
}

#[test]
fn the_show_ends_after_the_last_spark_and_the_sky_clears() {
    for (n, seed) in [(1, 1), (52, 2), (104, 3), (208, 4)] {
        let mut f = started(n, seed);
        let t = run_to_end(&mut f);
        println!("{n} cards: the show lasts {t:.1}s");
        assert_eq!(f.launched(), n);
        assert_eq!(f.spark_count() + f.shard_count(), 0);
        assert_eq!(f.night(), 0.0, "{n}: the sky is clear at the end");
        // it ended by itself, well before the safety cap
        assert!(t < f.cap() - 2.0, "{n} cards ended at {t}, cap {}", f.cap());
        assert!(t > DAWN, "{n}");
        assert!(t < 45.0, "{n} cards: the show lasts {t}s");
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
    let average = |f: &mut Fireworks, frames: u32| {
        let t = Instant::now();
        for _ in 0..frames {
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
        }
        t.elapsed() / frames
    };
    // while all cards fold
    for _ in 0..(0.8 / FIXED_DT) as usize {
        f.step(FIXED_DT);
    }
    average(&mut f, 1);
    let folding = average(&mut f, 30);
    println!("fireworks, 208 cards folding: average frame {folding:?}");
    assert!(folding.as_secs_f32() < 0.1, "{folding:?}");
    // run into the finale
    let finale = f
        .rockets()
        .iter()
        .filter(|r| r.slot.sequence == Sequence::Finale)
        .map(|r| r.slot.burst_time)
        .fold(f32::MAX, f32::min);
    while f.time() < finale + 1.5 {
        f.step(FIXED_DT);
    }
    let mut total = std::time::Duration::ZERO;
    let mut most = 0;
    let frames = 90;
    for _ in 0..frames {
        total += average(&mut f, 1);
        most = most.max(f.spark_count());
    }
    let avg = total / frames;
    println!(
        "fireworks finale, 208 cards at 1920x1000: average frame {avg:?}, up to {most} sparks"
    );
    assert!(most > 1000, "{most}");
    assert!(avg.as_secs_f32() < 0.1, "{avg:?}");
}
