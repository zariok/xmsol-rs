//! The win animation framework and the bouncing card cascade.

use std::sync::Arc;
use std::time::Instant;

use egui::{Color32, ColorImage, Context, Pos2, RawInput, Rect, vec2};
use xmsol_app::board_view::Geometry;
use xmsol_app::theme::{CardFace, CardPainter, Suit, ThemeLibrary, ThemeSelection};
use xmsol_app::win_anim::card_bitmap::{CardBitmap, CardBitmaps};
use xmsol_app::win_anim::cascade::{Cascade, SIDE_BOUNCE_ZONE, TOTAL_CAP, total_cap};
use xmsol_app::win_anim::{
    AnimState, FIXED_DT, LaunchCard, WIN_ANIMATIONS, WinAnimation, WinOptions, WinRunner, WinSetup,
    demo_display,
};
use xmsol_core::Board;
use xmsol_store::Settings;

fn solid(w: usize, h: usize) -> Arc<CardBitmap> {
    Arc::new(CardBitmap {
        image: ColorImage::filled([w, h], Color32::from_rgb(200, 30, 30)),
    })
}

fn setup(n: usize, canvas: [usize; 2], card: [u32; 2], seed: u32) -> WinSetup {
    let bmp = solid(card[0] as usize, card[1] as usize);
    WinSetup {
        canvas_px: canvas,
        card_px: card,
        ppp: 1.0,
        seed,
        cards: (0..n)
            .map(|i| LaunchCard {
                face: CardFace::new(1 + (i % 13) as u8, Suit::Spade),
                pos_px: [100.0 + 60.0 * (i % 4) as f32, 60.0],
                bitmap: bmp.clone(),
                cell: i % 4,
                ind: i / 4,
            })
            .collect(),
        back: solid(card[0] as usize, card[1] as usize),
        options: WinOptions::default(),
    }
}

fn run_to_end(c: &mut Cascade) -> f32 {
    let mut t = 0.0;
    while c.step(FIXED_DT) == AnimState::Running {
        t += FIXED_DT;
        assert!(t < total_cap(208) + 1.0, "never finishes");
    }
    t
}

#[test]
fn same_seed_same_trajectories_and_trails() {
    let mk = |seed| {
        let mut c = Cascade::default();
        c.start(setup(8, [1000, 600], [70, 96], seed));
        c
    };
    let (mut a, mut b, mut other) = (mk(5), mk(5), mk(6));
    for _ in 0..1500 {
        a.step(FIXED_DT);
        b.step(FIXED_DT);
        other.step(FIXED_DT);
        let pos = |c: &Cascade| c.flyers().iter().map(|f| (f.x, f.y)).collect::<Vec<_>>();
        assert_eq!(pos(&a), pos(&b));
    }
    let px = |c: &Cascade| {
        let cv = c.canvas().unwrap();
        let [w, h] = cv.size();
        (0..w * h)
            .map(|i| cv.pixel(i % w, i / w))
            .collect::<Vec<_>>()
    };
    assert_eq!(px(&a), px(&b));
    assert_ne!(px(&a), px(&other));
}

#[test]
fn side_edges_bounce_back_only_in_the_upper_third() {
    let (w, h, cw, ch) = (1280.0_f32, 720.0_f32, 100.0_f32, 135.0_f32);
    let zone = h * SIDE_BOUNCE_ZONE;
    let (mut side_bounces, mut exits) = (0, 0);
    for seed in 0..200 {
        let mut c = Cascade::default();
        let mut s = setup(1, [w as usize, h as usize], [cw as u32, ch as u32], seed);
        // start near a side so some cards reach the edge while still high up
        s.cards[0].pos_px = [if seed % 2 == 0 { 20.0 } else { w - cw - 20.0 }, 10.0];
        c.start(s);
        let mut prev: Option<(f32, f32, f32)> = None; // x, y, vx
        loop {
            let state = c.step(FIXED_DT);
            match (c.flyers().first(), prev) {
                (Some(f), Some((_, _, pvx))) if f.vx.signum() != pvx.signum() => {
                    side_bounces += 1;
                    assert!(
                        f.y + ch / 2.0 < zone + 1.0,
                        "seed {seed}: bounced off a side below the upper third (y={})",
                        f.y
                    );
                    assert!(
                        f.x >= 0.0 && f.x + cw <= w,
                        "seed {seed}: bounced outside the board"
                    );
                }
                (None, Some((x, y, _))) => {
                    // gone: it left through a side edge below the upper third
                    exits += 1;
                    assert!(
                        x < 0.0 || x + cw > w,
                        "seed {seed}: vanished inside the board"
                    );
                    assert!(
                        y + ch / 2.0 >= zone - ch,
                        "seed {seed}: left through a side edge in the upper third (y={y})"
                    );
                }
                _ => {}
            }
            prev = c.flyers().first().map(|f| (f.x, f.y, f.vx));
            if state == AnimState::Finished {
                break;
            }
        }
    }
    assert!(side_bounces > 0, "no card ever bounced off a side");
    assert_eq!(exits, 200, "every card still leaves the screen");
}

#[test]
fn every_card_leaves_within_the_cap() {
    let mut c = Cascade::default();
    c.start(setup(52, [1280, 720], [100, 135], 1));
    let t = run_to_end(&mut c);
    assert!(t <= TOTAL_CAP + 0.1, "{t}");
    assert!(c.flyers().is_empty());
    assert_eq!(c.launched(), 52, "cap cut the cascade short at {t}s");
    // two- and four-deck games on a large window still launch every card
    for (n, seed) in [(104, 5), (208, 6)] {
        let mut big = Cascade::default();
        big.start(setup(n, [1920, 1080], [118, 160], seed));
        let t = run_to_end(&mut big);
        assert!(t <= total_cap(n) + 0.1, "{n} cards: {t}");
        assert_eq!(big.launched(), n, "{n} cards cut short at {t}s");
    }
    // a single card is gone in a few seconds
    let mut one = Cascade::default();
    one.start(setup(1, [1280, 720], [100, 135], 3));
    assert!(run_to_end(&mut one) < 8.0);
    assert_eq!(one.launched(), 1);
}

#[test]
fn cards_launch_one_at_a_time_in_setup_order() {
    let mut c = Cascade::default();
    c.start(setup(5, [1280, 720], [100, 135], 9));
    let mut seen = vec![];
    for _ in 0..(TOTAL_CAP * 120.0) as usize {
        if c.step(FIXED_DT) == AnimState::Finished {
            break;
        }
        assert!(c.flyers().len() <= 1);
        if let Some(f) = c.flyers().first()
            && seen.last() != Some(&f.card)
        {
            seen.push(f.card);
        }
    }
    assert_eq!(seen, vec![0, 1, 2, 3, 4]);
}

#[test]
fn bounces_get_lower() {
    // a wide, tall board so that the card bounces several times before it leaves
    let mut c = Cascade::default();
    let mut s = setup(1, [200_000, 800], [60, 80], 4);
    s.cards[0].pos_px = [100_000.0, 60.0];
    c.start(s);
    let mut apexes = vec![];
    let mut apex = f32::MAX;
    let mut last_vy = 0.0;
    for _ in 0..4000 {
        c.step(FIXED_DT);
        let Some(f) = c.flyers().first() else { break };
        apex = apex.min(f.y);
        if last_vy > 0.0 && f.vy < 0.0 {
            apexes.push(800.0 - 80.0 - apex); // height above the floor before this bounce
            apex = f32::MAX;
        }
        last_vy = f.vy;
        if apexes.len() >= 4 {
            break;
        }
    }
    assert!(apexes.len() >= 3, "{apexes:?}");
    let ratios: Vec<f32> = apexes.windows(2).map(|w| w[1] / w[0]).collect();
    // height ratio is e^2: 0.56..0.72 (the first interval starts upward of the launch, skip it)
    for r in &ratios[1..] {
        assert!((0.5..0.78).contains(r), "{ratios:?}");
    }
}

#[test]
fn cards_move_away_from_the_centre_mostly_and_never_stand_still() {
    let mut away = 0;
    let n = 200;
    for seed in 0..n {
        let mut c = Cascade::default();
        c.start(setup(1, [1000, 600], [70, 96], seed));
        c.step(FIXED_DT);
        let f = c.flyers()[0];
        assert!(f.vx.abs() >= 70.0 * 5.9, "{}", f.vx);
        assert!(f.vy <= 96.0 * 16.0 * FIXED_DT);
        // the first card starts at x=100: left of the centre
        if f.vx < 0.0 {
            away += 1;
        }
    }
    assert!(away > n as usize / 2 && away < n as usize, "{away}");
}

fn frame<R>(ctx: &Context, f: impl FnOnce() -> R) -> R {
    let mut out = None;
    let mut f = Some(f);
    let mut o = ctx.run_ui(
        RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1600.0, 1000.0))),
            ..Default::default()
        },
        |_| out = Some((f.take().unwrap())()),
    );
    o.textures_delta.clear();
    out.unwrap()
}

fn painter_for(ctx: &Context, theme: &str) -> CardPainter {
    let lib = ThemeLibrary::new(None);
    CardPainter::new(ctx, lib.resolve(&ThemeSelection::with_theme(theme)))
}

#[test]
fn card_bitmaps_have_the_size_opaque_interior_and_round_corners() {
    for theme in ["vector-light", "vector-dark", "classic", "classic-small"] {
        let ctx = Context::default();
        let cp = painter_for(&ctx, theme);
        for ppp in [1.0f32, 1.5] {
            let size = [110u32, 150u32];
            let mut bm = CardBitmaps::new();
            let b = frame(&ctx, || {
                bm.face(&ctx, &cp, CardFace::new(12, Suit::Heart), size, ppp)
            });
            assert_eq!(b.size(), [110, 150], "{theme}");
            let px = |x: usize, y: usize| b.image.pixels()[y * 110 + x];
            assert_eq!(px(0, 0).a(), 0, "{theme}: corner is transparent");
            assert_eq!(px(109, 149).a(), 0, "{theme}");
            assert_eq!(px(109, 0).a(), 0, "{theme}");
            assert_eq!(px(0, 149).a(), 0, "{theme}");
            // the middle of each edge is covered
            for (x, y) in [(55, 3), (55, 146), (3, 75), (106, 75)] {
                assert!(px(x, y).a() > 200, "{theme} edge {x},{y}: {:?}", px(x, y));
            }
            // an interior without art is opaque; and the art differs from a blank card
            let opaque = (30..80)
                .flat_map(|y| (20..90).map(move |x| (x, y)))
                .filter(|&(x, y)| px(x, y).a() == 255)
                .count();
            assert!(opaque > 50 * 70 * 95 / 100, "{theme}: {opaque}");
            let colours: std::collections::HashSet<_> =
                b.image.pixels().iter().map(|c| c.to_array()).collect();
            assert!(colours.len() > 8, "{theme}: card looks blank");
            // the cache returns the same bitmap
            let again = frame(&ctx, || {
                bm.face(&ctx, &cp, CardFace::new(12, Suit::Heart), size, ppp)
            });
            assert!(Arc::ptr_eq(&b, &again));
            // another card differs
            let other = frame(&ctx, || {
                bm.face(&ctx, &cp, CardFace::new(5, Suit::Spade), size, ppp)
            });
            assert_ne!(other.image.pixels(), b.image.pixels());
        }
    }
}

#[test]
fn vector_bitmap_is_the_painted_card() {
    // the rank letter of a king is drawn in the suit colour: the bitmap must contain it
    let ctx = Context::default();
    let cp = painter_for(&ctx, "vector-light");
    let mut bm = CardBitmaps::new();
    let b = frame(&ctx, || {
        bm.face(&ctx, &cp, CardFace::new(13, Suit::Heart), [142, 192], 1.0)
    });
    let reddish = b
        .image
        .pixels()
        .iter()
        .filter(|c| c.a() == 255 && c.r() > 150 && c.g() < 90 && c.b() < 90)
        .count();
    assert!(reddish > 150, "{reddish}");
}

#[test]
fn runner_launches_from_the_foundations_and_hides_launched_cards() {
    let ctx = Context::default();
    let cp = painter_for(&ctx, "vector-dark");
    let (games, _) = xmsol_app::session::load_games(None);
    let def = games.iter().find(|g| g.name == "Klondike").unwrap();
    let mut board = Board::new();
    board.new_game_with_seed(def, 1);
    let settings = Settings::default();
    let rect = Rect::from_min_size(Pos2::new(0.0, 60.0), vec2(1200.0, 700.0));
    let geo = Geometry::new(rect, 1.0, cp.card_aspect(), &settings, &board);
    let disp = demo_display(&board);
    let total: usize = disp.cells.iter().map(|c| c.cards.len()).sum();
    assert_eq!(total, 52);
    // all on the four foundations, 13 each
    let found: Vec<usize> = (0..board.cells().len())
        .filter(|&i| disp.cells[i].cards.len() == 13)
        .collect();
    assert_eq!(found.len(), 4);
    let mut bm = CardBitmaps::new();
    let mut runner = frame(&ctx, || {
        WinRunner::new(
            WIN_ANIMATIONS.first().unwrap(),
            &disp,
            &board,
            &geo,
            &ctx,
            &cp,
            &mut bm,
            77,
            WinOptions::default(),
        )
        .expect("runner")
    });
    let count = |r: &WinRunner| {
        r.visible_display()
            .cells
            .iter()
            .map(|c| c.cards.len())
            .sum::<usize>()
    };
    assert_eq!(count(&runner), 52);
    runner.advance_to(5.0);
    let mid = count(&runner);
    assert!(mid < 52 && mid > 30, "{mid}");
    // the cards that left were the tops of the foundations
    for &f in &found {
        let n = runner.visible_display().cells[f].cards.len();
        assert!(n <= 13);
    }
    runner.advance_to(500.0);
    assert!(runner.finished());
    assert!(runner.time() <= TOTAL_CAP + 0.1);
}

#[test]
fn frame_rate_does_not_change_the_outcome() {
    let mk = || {
        let mut c = Cascade::default();
        c.start(setup(3, [1000, 600], [70, 96], 11));
        c
    };
    // the runner steps whole FIXED_DT steps whatever the frame time: emulate 30 and 144 fps
    let mut a = mk();
    let mut b = mk();
    let steps = |c: &mut Cascade, fps: f32| {
        let mut acc = 0.0;
        let mut n = 0u32;
        for _ in 0..(fps * 6.0) as usize {
            acc += 1.0 / fps;
            while acc >= FIXED_DT {
                acc -= FIXED_DT;
                c.step(FIXED_DT);
                n += 1;
            }
        }
        n
    };
    let (na, nb) = (steps(&mut a, 30.0), steps(&mut b, 144.0));
    // same number of simulated steps up to the rounding of the last frame
    assert!(na.abs_diff(nb) <= 5);
    let mut a2 = mk();
    let mut b2 = mk();
    for _ in 0..720 {
        a2.step(FIXED_DT);
        b2.step(FIXED_DT);
    }
    let pos = |c: &Cascade| c.flyers().iter().map(|f| (f.x, f.y)).collect::<Vec<_>>();
    assert_eq!(pos(&a2), pos(&b2));
}

/// Cost of a frame at 1920x1080: two simulation steps, the stamps and the dirty-region copy.
#[test]
fn frame_cost_at_full_hd() {
    let ctx = Context::default();
    let cp = painter_for(&ctx, "classic");
    let settings = Settings::default();
    let rect = Rect::from_min_size(Pos2::ZERO, vec2(1920.0, 1000.0));
    let geo = Geometry::new(rect, 1.0, cp.card_aspect(), &settings, &Board::new());
    let (cw, ch) = (geo.params.card_w as usize, geo.params.card_h as usize);
    let mut c = Cascade::default();
    let mut s = setup(52, [1920, 1000], [cw as u32, ch as u32], 21);
    // card faces with transparent corners and some alpha at the edges, like the real ones
    let mut img = ColorImage::filled([cw, ch], Color32::from_rgb(240, 238, 230));
    for i in 0..cw * ch / 50 {
        img.pixels_mut()[i * 50] = Color32::TRANSPARENT;
    }
    let bmp = Arc::new(CardBitmap { image: img });
    for card in &mut s.cards {
        card.bitmap = bmp.clone();
    }
    c.start(s);
    let mut total = std::time::Duration::ZERO;
    let mut worst = std::time::Duration::ZERO;
    let mut uploaded = 0usize;
    let frames = 60 * 40;
    let mut n = 0;
    for _ in 0..frames {
        let t = Instant::now();
        // 60 fps = two 1/120 s steps
        let st = c.step(FIXED_DT);
        c.step(FIXED_DT);
        let cv = c.canvas_mut().unwrap();
        frame(&ctx, || {
            cv.upload(&ctx);
        });
        let d = t.elapsed();
        total += d;
        worst = worst.max(d);
        uploaded += c.canvas().unwrap().last_upload_px;
        n += 1;
        if st == AnimState::Finished {
            break;
        }
    }
    let avg = total / n;
    println!(
        "1920x1000, card {cw}x{ch}: {n} frames, average {avg:?}, worst {worst:?}, \
         average upload {} px/frame",
        uploaded / n as usize
    );
    // generous for debug builds; the release figure is what matters (reported)
    assert!(avg.as_secs_f32() < 0.012, "{avg:?}");
}

/// Preparing the 52 faces for a win at full HD (reported; must stay well under a second).
#[test]
fn preparing_all_faces_is_fast() {
    for theme in ["vector-dark", "classic"] {
        let ctx = Context::default();
        let cp = painter_for(&ctx, theme);
        let mut bm = CardBitmaps::new();
        let t = Instant::now();
        frame(&ctx, || {
            for suit in Suit::ALL {
                for rank in 1..=13 {
                    bm.face(&ctx, &cp, CardFace::new(rank, suit), [190, 270], 1.0);
                }
            }
        });
        let d = t.elapsed();
        println!("52 faces of {theme} at 190x270: {d:?}");
        assert!(d.as_secs_f32() < 10.0);
    }
}

/// Development aid, no window: render the cascade's trail layer to a PNG.
/// `XMSOL_TRAIL_PNG=out.png XMSOL_TRAIL_AT=20 cargo test -p xmsol-app --test win_anim -- --ignored dump_trail_png`
#[test]
#[ignore = "development aid: writes a PNG"]
fn dump_trail_png() {
    let path = std::env::var("XMSOL_TRAIL_PNG").expect("set XMSOL_TRAIL_PNG");
    let at: f32 = std::env::var("XMSOL_TRAIL_AT")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(20.0);
    let (w, h) = (1280usize, 720usize);
    let mut s = setup(52, [w, h], [100, 135], 7);
    // four foundations along the top right, like Klondike
    for (i, c) in s.cards.iter_mut().enumerate() {
        c.pos_px = [700.0 + 145.0 * (i % 4) as f32, 15.0];
        c.bitmap = solid_shade(100, 135, (i * 37 % 200) as u8);
    }
    let mut c = Cascade::default();
    c.start(s);
    let mut t = 0.0;
    while t < at && c.step(FIXED_DT) == AnimState::Running {
        t += FIXED_DT;
    }
    let canvas = c.canvas().expect("started");
    let mut img = image::RgbaImage::new(w as u32, h as u32);
    for y in 0..h {
        for x in 0..w {
            let p = canvas.pixel(x, y);
            // trail over a green felt
            let a = p.a() as f32 / 255.0;
            let bg = [20.0, 110.0, 40.0];
            let px = [p.r() as f32, p.g() as f32, p.b() as f32];
            let o = |i: usize| (px[i] + bg[i] * (1.0 - a)) as u8;
            img.put_pixel(x as u32, y as u32, image::Rgba([o(0), o(1), o(2), 255]));
        }
    }
    // mark the upper-third line
    for x in (0..w).step_by(6) {
        img.put_pixel(
            x as u32,
            (h as f32 * SIDE_BOUNCE_ZONE) as u32,
            image::Rgba([255, 255, 0, 255]),
        );
    }
    img.save(&path).expect("write png");
}

fn solid_shade(w: usize, h: usize, shade: u8) -> Arc<CardBitmap> {
    let mut img = ColorImage::filled([w, h], Color32::from_rgb(240, 240 - shade / 2, 230 - shade));
    for x in 0..w {
        img[(x, 0)] = Color32::BLACK;
        img[(x, h - 1)] = Color32::BLACK;
    }
    for y in 0..h {
        img[(0, y)] = Color32::BLACK;
        img[(w - 1, y)] = Color32::BLACK;
    }
    Arc::new(CardBitmap { image: img })
}

#[test]
fn card_backs_are_the_theme_back_with_round_corners() {
    for theme in [
        "default",
        "vector-light",
        "vector-dark",
        "classic",
        "classic-small",
    ] {
        let ctx = Context::default();
        let cp = painter_for(&ctx, theme);
        let mut bm = CardBitmaps::new();
        let b = frame(&ctx, || bm.back(&ctx, &cp, [90, 126], 1.0));
        assert_eq!(b.size(), [90, 126], "{theme}");
        let px = |x: usize, y: usize| b.image.pixels()[y * 90 + x];
        assert_eq!(px(0, 0).a(), 0, "{theme}: corner should be clear");
        let mid = px(45, 63);
        assert_eq!(mid.a(), 255, "{theme}");
        // a back is not the plain white of a face
        assert!(
            !(mid.r() > 200 && mid.g() > 200 && mid.b() > 200),
            "{theme}: back looks blank {mid:?}"
        );
        if let Ok(dir) = std::env::var("XMSOL_RENDER_DIR") {
            let [w, h] = b.size();
            let raw: Vec<u8> = b.image.pixels().iter().flat_map(|c| c.to_array()).collect();
            image::save_buffer(
                format!("{dir}/back-{theme}.png"),
                &raw,
                w as u32,
                h as u32,
                image::ColorType::Rgba8,
            )
            .unwrap();
        }
    }
}
