//! What every win animation on the 3D stage must do, whatever it shows; and what is special to
//! each of them.

use std::sync::Arc;
use std::time::{Duration, Instant};

use egui::{Color32, ColorImage, Context, Id, LayerId, Order, Painter, Pos2, RawInput, Rect};
use xmsol_app::theme::{CardFace, CardPainter, Suit, ThemeLibrary, ThemeSelection};
use xmsol_app::win_anim::card_bitmap::CardBitmap;
use xmsol_app::win_anim::cranes::Cranes;
use xmsol_app::win_anim::dominoes::Dominoes;
use xmsol_app::win_anim::galaxy::Galaxy;
use xmsol_app::win_anim::house::{self, House, tower_cards, tower_levels};
use xmsol_app::win_anim::magician::{Form, Magician};
use xmsol_app::win_anim::planes::Planes;
use xmsol_app::win_anim::scene::{Pose, Show};
use xmsol_app::win_anim::{
    AnimState, FIXED_DT, LaunchCard, PaintEnv, WinAnimation, WinOptions, WinSetup,
};

const BOARD: [usize; 2] = [1280, 720];
const CARD: [u32; 2] = [100, 145];

fn setup(n: usize, canvas: [usize; 2], card: [u32; 2], seed: u32, length: f32) -> WinSetup {
    let solid = |c| {
        Arc::new(CardBitmap {
            image: ColorImage::filled([card[0] as usize, card[1] as usize], c),
        })
    };
    let face = solid(Color32::from_rgb(240, 238, 230));
    WinSetup {
        canvas_px: canvas,
        card_px: card,
        ppp: 1.0,
        seed,
        cards: (0..n)
            .map(|i| LaunchCard {
                face: CardFace::new(1 + (i % 13) as u8, Suit::Heart),
                pos_px: [canvas[0] as f32 * (0.4 + 0.13 * (i % 4) as f32), 20.0],
                bitmap: face.clone(),
                cell: i % 4,
                ind: i / 4,
            })
            .collect(),
        back: solid(Color32::from_rgb(0, 110, 110)),
        options: WinOptions {
            flight_seconds: 5.0,
            length,
        },
    }
}

type Make = fn() -> Box<dyn Show>;

const SHOWS: [(&str, Make); 6] = [
    ("dominoes", || Box::new(Dominoes::default())),
    ("house", || Box::new(House::default())),
    ("magician", || Box::new(Magician::default())),
    ("galaxy", || Box::new(Galaxy::default())),
    ("cranes", || Box::new(Cranes::default())),
    ("planes", || Box::new(Planes::default())),
];

/// Play to the end; the time it took. Checks what must hold at every moment.
fn play(name: &str, f: &mut dyn Show, n: usize) -> f32 {
    let (mut steps, mut launched) = (0u32, 0);
    let cap = f.cap();
    loop {
        let done = f.step(FIXED_DT) == AnimState::Finished;
        steps += 1;
        let t = steps as f32 * FIXED_DT;
        assert!(
            f.launched() >= launched,
            "{name}: a card went back to its pile"
        );
        launched = f.launched();
        if steps.is_multiple_of(12) || done {
            let poses = f.poses();
            assert_eq!(poses.len(), n);
            assert!(poses.iter().all(Pose::finite), "{name} n={n} t={t}");
        }
        if done {
            assert_eq!(launched, n, "{name}: cards left on the table");
            return t;
        }
        assert!(t < cap + 0.1, "{name} n={n} is still running at {t}");
    }
}

#[test]
fn every_show_ends_with_any_number_of_cards_on_any_board() {
    std::thread::scope(|s| {
        for (name, make) in SHOWS {
            s.spawn(move || {
                for (n, canvas, card) in [
                    (1, BOARD, CARD),
                    (2, BOARD, CARD),
                    (7, BOARD, CARD),
                    (52, BOARD, CARD),
                    (104, BOARD, CARD),
                    (208, [1920, 1000], CARD),
                    (52, [320, 240], [30, 42]),
                    (52, [400, 1100], [44, 70]),
                    // cards wider than tall
                    (20, BOARD, [120, 90]),
                ] {
                    let mut f = make();
                    f.start(setup(n, canvas, card, 5, 1.0));
                    let t = play(name, &mut *f, n);
                    println!("{name}: {n} cards on {canvas:?}: {t:.1}s");
                    assert!((4.0..40.0).contains(&t), "{name} n={n}: {t}");
                }
            });
        }
    });
}

#[test]
fn the_same_seed_gives_the_same_show() {
    for (name, make) in SHOWS {
        let at = |seed| {
            let mut f = make();
            f.start(setup(30, BOARD, CARD, seed, 1.0));
            // deep into every show (the magician picks a side after ten seconds)
            for _ in 0..(12.0 / FIXED_DT) as usize {
                f.step(FIXED_DT);
            }
            f.poses()
        };
        assert_eq!(at(5), at(5), "{name}");
        // some of these seeds must differ (the magician only picks a side)
        assert!((6..14).any(|s| at(s) != at(5)), "{name}: always the same");
    }
}

#[test]
fn grand_wins_get_a_longer_show() {
    for (name, make) in &SHOWS[..4] {
        let len = |length| {
            let mut f = make();
            f.start(setup(52, BOARD, CARD, 5, length));
            play(name, &mut *f, 52)
        };
        assert!(len(1.4) > len(0.8) + 0.5, "{name}");
    }
}

#[test]
fn the_domino_wave_runs_from_the_first_card_to_the_last() {
    for seed in 0..12 {
        let mut f = Dominoes::default();
        f.start(setup(52, BOARD, CARD, seed, 1.0));
        let d = f.dominoes().to_vec();
        assert!(d.windows(2).all(|w| w[0].tip_at < w[1].tip_at));
        // nothing falls before every card stands
        assert!(d.iter().all(|c| c.deal_at + 0.75 < d[0].tip_at));
        while f.dominoes()[51].angle < 1.4 {
            f.step(FIXED_DT);
        }
        for c in f.dominoes() {
            assert!(c.angle > 1.3, "seed {seed}: a card is still standing");
            // face up
            assert!(c.pose.normal()[2] > 0.9);
        }
    }
}

#[test]
fn every_domino_lies_on_the_one_it_falls_on() {
    for n in [16, 20, 52, 104, 156, 208] {
        // enough seeds for all the shapes
        for seed in 0..16 {
            let mut f = Dominoes::default();
            f.start(setup(n, [1200, 725], CARD, seed, 1.0));
            while f.step(FIXED_DT) == AnimState::Running {}
            let order = f.draw_order();
            let at = |i, whole: bool| {
                let is = |&(j, share): &(usize, f32)| j == i && (share == 1.0) == whole;
                order.iter().position(is)
            };
            let cards = f.dominoes();
            for (i, c) in cards.iter().enumerate() {
                let whole = at(i, true).expect("every card is drawn");
                let Some(next) = c.next else { continue };
                // over it, if only with the part that is not covered by others
                let under = at(next, true).unwrap();
                assert!(
                    whole > under || at(i, false).is_some_and(|part| part > under),
                    "{n} cards, seed {seed}: {i} is under {next}"
                );
                // it does reach that card, and does not stick out beside it
                let o = &cards[next];
                let height = c.pose.scale * CARD[1] as f32;
                let head = |k: usize| c.base[k] + c.ahead[k] * height - o.base[k];
                let along = head(0) * o.ahead[0] + head(1) * o.ahead[1];
                let aside = (head(0) * o.ahead[1] - head(1) * o.ahead[0]).abs();
                assert!(
                    aside < 0.55 * height && (-0.55 * height..height).contains(&along),
                    "{n} cards, seed {seed}: {i} misses {next}, {along} {aside} of {height}"
                );
            }
        }
    }
}

#[test]
fn the_domino_shape_lies_inside_the_board() {
    for (n, canvas) in [
        (2, BOARD),
        (20, BOARD),
        (52, [1200, 725]),
        (104, [700, 900]),
    ] {
        for seed in 0..12 {
            let mut f = Dominoes::default();
            f.start(setup(n, canvas, CARD, seed, 1.0));
            while f.step(FIXED_DT) == AnimState::Running {}
            let ([x0, y0], [x1, y1]) = f.seen();
            assert!(
                x0 > -1.0
                    && y0 > -1.0
                    && x1 < canvas[0] as f32 + 1.0
                    && y1 < canvas[1] as f32 + 1.0,
                "{n} cards, seed {seed}: {x0} {y0} {x1} {y1}"
            );
        }
    }
}

#[test]
fn the_tower_uses_as_many_cards_as_it_can_then_comes_down() {
    assert_eq!([1, 2, 3, 5].map(tower_cards), [2, 7, 15, 40]);
    assert_eq!([1, 2, 6, 7, 51, 207].map(tower_levels), [0, 1, 1, 2, 5, 11]);
    let mut f = House::default();
    f.start(setup(52, BOARD, CARD, 5, 1.0));
    let mut t = 0.0;
    while t < f.last_lands + 0.05 {
        f.step(FIXED_DT);
        t += FIXED_DT;
    }
    let high = |f: &House| f.cards().iter().map(|c| c.pose.pos[2]).fold(0.0, f32::max);
    assert!(high(&f) > 300.0, "{}", high(&f));
    while f.step(FIXED_DT) == AnimState::Running {}
    assert!(f.cards().iter().all(|c| c.stage == house::Stage::Lying));
    assert!(high(&f) < 20.0, "{}", high(&f));
    assert!(f.cards().iter().all(|c| c.pose.normal()[2].abs() > 0.99));
}

#[test]
fn the_magician_ends_with_a_square_deck() {
    let mut f = Magician::default();
    f.start(setup(52, BOARD, CARD, 5, 1.0));
    let forms = f.forms();
    assert!(forms.contains(&Form::Fan) && forms.contains(&Form::Rosette));
    assert!(forms.contains(&Form::Ribbon { over: true }));
    while f.step(FIXED_DT) == AnimState::Running {}
    let p = f.poses();
    for c in &p {
        assert!((c.pos[0] - p[0].pos[0]).abs() < 20.0 && (c.pos[1] - p[0].pos[1]).abs() < 20.0);
        assert!(c.normal()[2] > 0.999, "face up");
    }
}

#[test]
fn the_galaxy_draws_together_before_it_bursts() {
    let mut f = Galaxy::default();
    f.start(setup(52, BOARD, CARD, 5, 1.0));
    let spread = |f: &Galaxy| {
        f.poses()
            .iter()
            .map(|p| p.pos[0].hypot(p.pos[1]))
            .fold(0.0, f32::max)
    };
    let run = |f: &mut Galaxy, s: f32| {
        for _ in 0..(s / FIXED_DT) as usize {
            f.step(FIXED_DT);
        }
    };
    let at = f.collapse;
    run(&mut f, at);
    assert!(spread(&f) > 200.0);
    run(&mut f, 1.48);
    assert!(spread(&f) < 20.0, "{}", spread(&f));
    run(&mut f, 1.5);
    assert!(spread(&f) > 500.0);
}

#[test]
fn planes_loop_and_bump_and_all_fly_off() {
    let (mut loops, mut bumps) = (0, 0);
    for seed in 0..4 {
        let mut f = Planes::default();
        f.start(setup(52, BOARD, CARD, seed, 1.0));
        let t = play("planes", &mut f, 52);
        assert!(t < f.cap() - 1.0, "had to be ended: {t}");
        loops += f.loops;
        bumps += f.bumps;
    }
    println!("{loops} loops, {bumps} bumps");
    assert!(loops > 20 && bumps > 0, "{loops} loops, {bumps} bumps");
}

#[test]
fn all_cranes_fly_off_once_their_time_is_up() {
    for n in [1, 52, 208] {
        let mut f = Cranes::default();
        f.start(setup(n, BOARD, CARD, 5, 1.0));
        while f.step(FIXED_DT) == AnimState::Running {
            assert!(f.gone() == 0 || f.poses().len() == n);
        }
        assert_eq!(f.gone(), n);
        let mut g = Cranes::default();
        g.start(setup(n, BOARD, CARD, 5, 1.0));
        let t = play("cranes", &mut g, n);
        assert!(t > g.flight_end && t < g.cap() - 1.0, "n={n}: {t}");
    }
}

#[test]
fn no_card_of_the_magician_jumps_or_pops_out_of_the_turning_ribbon() {
    for n in [52, 156] {
        let mut f = Magician::default();
        f.start(setup(n, [1200, 725], CARD, 7, 1.0));
        let mut last = f.poses();
        while f.step(FIXED_DT) == AnimState::Running {
            let now = f.poses();
            for (i, (a, b)) in last.iter().zip(&now).enumerate() {
                // the long side of a card never swings round within one step
                let side = |p: &Pose| p.rot.apply([0.0, 1.0, 0.0]);
                let (a, b) = (side(a), side(b));
                let cos = a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
                assert!(cos > 0.99, "{n}: card {i} jumps at {}", f.time());
            }
            last = now;
            // both turns of the ribbon: no card lies on both of its neighbours
            if (6.7..10.0).contains(&f.time()) {
                let mut place = vec![0; n];
                for (k, i) in f.draw_order().into_iter().enumerate() {
                    place[i] = k;
                }
                let peaks = place
                    .windows(3)
                    .filter(|w| w[1] > w[0] && w[1] > w[2])
                    .count();
                assert_eq!(peaks, 0, "{n}: at {}", f.time());
            }
        }
    }
}

#[test]
fn gathered_cards_lie_on_those_that_left_before_them() {
    for n in [1, 52, 156] {
        let s = setup(n, [1200, 725], CARD, 7, 1.0);
        let home: Vec<f32> = s.cards.iter().map(|c| c.pos_px[0]).collect();
        let mut f = Magician::default();
        f.start(s);
        let start = f.poses();
        // the cards of the setup come from the top of the piles down
        for (place, p) in start.iter().enumerate() {
            let x = home[n - 1 - place] + CARD[0] as f32 / 2.0 - 600.0;
            assert!((p.pos[0] - x).abs() < 0.01, "{n}: place {place}");
        }
        let mut left = vec![None; n];
        while f.time() < 2.0 {
            // the same order all the way: nothing pops above or below another card
            assert_eq!(f.draw_order(), (0..n).collect::<Vec<_>>());
            f.step(FIXED_DT);
            for (i, (a, b)) in start.iter().zip(f.poses()).enumerate() {
                if left[i].is_none() && a.pos != b.pos {
                    left[i] = Some(f.time());
                }
            }
        }
        // whoever leaves later is drawn later, that is above
        assert!(left.iter().all(Option::is_some));
        assert!(left.is_sorted(), "{n}: {left:?}");
    }
}

#[test]
fn nothing_sticks_out_of_cards_seen_from_the_edge() {
    let ctx = Context::default();
    let lib = ThemeLibrary::new(None);
    let cp = CardPainter::new(&ctx, lib.resolve(&ThemeSelection::with_theme("classic")));
    let layer = LayerId::new(Order::Foreground, Id::unique("spikes-test"));
    let mut f = Magician::default();
    f.start(setup(156, [1200, 725], CARD, 7, 1.0));
    // the arc, where every card passes its edge-on moments
    for _ in 0..(11.6 / FIXED_DT) as usize {
        f.step(FIXED_DT);
    }
    for _ in 0..60 {
        for _ in 0..5 {
            f.step(FIXED_DT);
        }
        let mut out = ctx.run_ui(RawInput::default(), |_| {
            let painter = Painter::new(ctx.clone(), layer, Rect::EVERYTHING);
            let env = PaintEnv {
                ctx: &ctx,
                cp: &cp,
                origin: Pos2::ZERO,
                ppp: 1.0,
            };
            f.paint(&painter, &env);
        });
        out.textures_delta.clear();
        let reach = f.poses().iter().fold(Rect::NOTHING, |r, p| {
            r.union(Rect::from_center_size(
                Pos2::new(600.0 + p.pos[0], 362.5 + p.pos[1]),
                egui::Vec2::splat(400.0),
            ))
        });
        for c in ctx.tessellate(out.shapes, 1.0) {
            if let egui::epaint::Primitive::Mesh(m) = c.primitive {
                // the soft shadows are one picture as large as the board
                if m.calc_bounds() == Rect::from_min_size(Pos2::ZERO, egui::vec2(1200.0, 725.0)) {
                    continue;
                }
                for v in m.vertices {
                    assert!(reach.contains(v.pos), "{:?} is outside {reach:?}", v.pos);
                }
            }
        }
    }
}

#[test]
fn frame_cost_with_four_decks() {
    let ctx = Context::default();
    let lib = ThemeLibrary::new(None);
    let cp = CardPainter::new(&ctx, lib.resolve(&ThemeSelection::with_theme("classic")));
    let layer = LayerId::new(Order::Foreground, Id::unique("shows-test"));
    for (name, make) in SHOWS {
        let mut f = make();
        f.start(setup(208, [1920, 1000], [110, 150], 2, 1.0));
        // the magician's cards tumble through their arc then
        let at = if name == "magician" { 13.0 } else { 7.0 };
        for _ in 0..(at / FIXED_DT) as usize {
            f.step(FIXED_DT);
        }
        let mut total = Duration::ZERO;
        let frames = 30;
        for _ in 0..frames {
            let t = Instant::now();
            f.step(FIXED_DT);
            f.step(FIXED_DT);
            let mut out = ctx.run_ui(RawInput::default(), |_| {
                let painter = Painter::new(ctx.clone(), layer, Rect::EVERYTHING);
                let env = PaintEnv {
                    ctx: &ctx,
                    cp: &cp,
                    origin: Pos2::ZERO,
                    ppp: 1.0,
                };
                f.paint(&painter, &env);
            });
            out.textures_delta.clear();
            total += t.elapsed();
        }
        let avg = total / frames;
        println!("{name}: 208 cards at 1920x1000: average frame {avg:?}");
        assert!(avg.as_secs_f32() < 0.1, "{name}: {avg:?}");
    }
}
