//! Drives the real egui app with synthetic pointer input (no window) and checks that the
//! gestures reach the engine the way `tools/golden-dump/ACTIONS.md` says.

use egui::{Event, Modifiers, PointerButton, Pos2, RawInput, Rect, vec2};
use xmsol_app::anim::{AnimConfig, Animator, chain_speed};
use xmsol_app::app::XmsolApp;
use xmsol_app::cli::Cli;
use xmsol_app::commands::Command;
use xmsol_app::display::Display;
use xmsol_app::session::{Paths, Session, load_games};
use xmsol_core::layout::column_coord;
use xmsol_store::{Profile, Settings};

struct Harness {
    ctx: egui::Context,
    app: XmsolApp,
    time: f64,
}

const SCREEN: Rect = Rect::from_min_max(Pos2::ZERO, Pos2::new(1200.0, 800.0));

impl Harness {
    fn new(game: &str, seed: u32, animations: bool) -> Harness {
        let ctx = egui::Context::default();
        let (games, _) = load_games(None);
        let settings = Settings {
            autoplay: false, // keep the board predictable
            ..Settings::default()
        };
        let session = Session::new(
            Paths::in_dir(std::path::Path::new("unused")),
            settings,
            Profile::in_memory(),
            games,
            vec![],
            false,
        );
        let mut app = XmsolApp::with_context(&ctx, session, Cli::default());
        if !animations {
            app.session_mut().settings.animations.autoplay.enabled = false;
        }
        app.play_game(game, Some(seed));
        let mut h = Harness {
            ctx,
            app,
            time: 1.0,
        };
        h.frame(vec![]);
        h.frame(vec![]);
        h
    }

    fn frame(&mut self, events: Vec<Event>) {
        self.time += 0.016;
        let input = RawInput {
            screen_rect: Some(SCREEN),
            time: Some(self.time),
            events,
            ..Default::default()
        };
        let app = &mut self.app;
        let mut out = self.ctx.run_ui(input, |ui| app.update(ui));
        out.textures_delta.clear();
    }

    /// The texts on the screen and where they are.
    fn texts(&mut self) -> Vec<(String, Rect)> {
        fn collect(s: &egui::Shape, out: &mut Vec<(String, Rect)>) {
            match s {
                egui::Shape::Vec(v) => v.iter().for_each(|s| collect(s, out)),
                egui::Shape::Text(t) => {
                    out.push((t.galley.text().to_owned(), t.visual_bounding_rect()));
                }
                _ => {}
            }
        }
        self.time += 0.016;
        let input = RawInput {
            screen_rect: Some(SCREEN),
            time: Some(self.time),
            ..Default::default()
        };
        let app = &mut self.app;
        let mut found = vec![];
        let mut out = self.ctx.run_ui(input, |ui| app.update(ui));
        out.textures_delta.clear();
        out.shapes
            .iter()
            .for_each(|s| collect(&s.shape, &mut found));
        found
    }

    /// Where a text is; `None` if it is not on the screen.
    fn text(&mut self, text: &str) -> Option<Rect> {
        self.texts().into_iter().find(|t| t.0 == text).map(|t| t.1)
    }

    fn click(&mut self, p: Pos2) {
        self.mv(p);
        self.button(p, PointerButton::Primary, true);
        self.button(p, PointerButton::Primary, false);
        self.frame(vec![]);
    }

    fn settle(&mut self) {
        for _ in 0..100 {
            if !self.app.animating() {
                break;
            }
            self.time += 0.05;
            self.frame(vec![]);
        }
    }

    fn mv(&mut self, p: Pos2) {
        self.frame(vec![Event::PointerMoved(p)]);
    }

    fn button(&mut self, p: Pos2, b: PointerButton, pressed: bool) {
        self.frame(vec![Event::PointerButton {
            pos: p,
            button: b,
            pressed,
            modifiers: Modifiers::NONE,
        }]);
    }

    /// Screen point `(dx, dy)` points inside card `ind` of `cell`.
    fn card_point(&self, cell: usize, ind: usize, d: (f32, f32)) -> Pos2 {
        let g = self.app.board_geometry(self.app.last_board_rect(), 1.0);
        let px = column_coord(&g.params, &self.app.session().board, cell, ind as i32);
        g.pos(px) + vec2(d.0, d.1)
    }

    fn drag(&mut self, from: Pos2, to: Pos2) {
        self.mv(from);
        self.button(from, PointerButton::Primary, true);
        self.mv(from + (to - from) * 0.5);
        self.mv(to);
        self.button(to, PointerButton::Primary, false);
        self.frame(vec![]);
    }
}

#[test]
fn drag_and_drop_moves_cards_like_the_engine() {
    let mut h = Harness::new("Klondike", 12345, false);
    let board = h.app.session().board.clone();
    // pick a legal move of a single top card
    let m = *board
        .legal_moves()
        .iter()
        .find(|m| m.count == 1 && board.cell(m.src as usize).len() - 1 == m.ind)
        .expect("a legal single-card move");
    let src_pt = h.card_point(m.src as usize, m.ind as usize, (6.0, 6.0));
    let dest_ind = (board.cell(m.dest as usize).len() - 1).max(0) as usize;
    let dest_pt = h.card_point(m.dest as usize, dest_ind, (6.0, 6.0));
    h.drag(src_pt, dest_pt);

    let mut expect = board.clone();
    assert!(expect.drag(m.src, m.ind, m.dest) > 0);
    let got = &h.app.session().board;
    assert_eq!(got.cell_strings(), expect.cell_strings());
    assert_eq!(got.moves(), 1);
    h.settle(); // a revealed card flips
    assert!(h.app.display_in_sync());
}

#[test]
fn dropping_on_nothing_or_a_wrong_pile_changes_nothing() {
    let mut h = Harness::new("Freecell", 5, false);
    let before = h.app.session().board.cell_strings();
    let n = h.app.session().board.cells().len();
    // last card of the first tableau column
    let col = (0..n)
        .find(|&i| h.app.session().board.cell(i).len() > 4)
        .unwrap();
    let top = h.app.session().board.cell(col).len() as usize - 1;
    let src = h.card_point(col, top, (6.0, 6.0));
    h.drag(src, Pos2::new(600.0, 700.0)); // empty table
    assert_eq!(h.app.session().board.cell_strings(), before);
    assert_eq!(h.app.session().board.moves(), 0);
}

#[test]
fn clicking_the_stock_deals_and_double_clicking_deals_twice() {
    let mut h = Harness::new("Klondike", 77, false);
    let stock = h
        .app
        .session()
        .board
        .cells()
        .iter()
        .position(|c| c.kind() == xmsol_core::rules::legacy::c::CELL_STOCK)
        .unwrap();
    let mut expect = h.app.session().board.clone();
    expect.click(stock as i32, expect.cell(stock).len() - 1);
    let p = h.card_point(
        stock,
        h.app.session().board.cell(stock).len() as usize - 1,
        (8.0, 8.0),
    );
    h.mv(p);
    h.button(p, PointerButton::Primary, true);
    h.button(p, PointerButton::Primary, false);
    assert_eq!(h.app.session().board.cell_strings(), expect.cell_strings());
    assert!(h.app.session().board.moves() > 0);

    // second click soon after = double click: one more deal (the first click already dealt)
    let mut expect2 = expect.clone();
    expect2.click(stock as i32, expect2.cell(stock).len() - 1);
    h.button(p, PointerButton::Primary, true);
    h.button(p, PointerButton::Primary, false);
    assert_eq!(h.app.session().board.cell_strings(), expect2.cell_strings());
}

#[test]
fn right_click_runs_the_engines_right_click_move() {
    let mut h = Harness::new("Klondike", 12345, false);
    let board = h.app.session().board.clone();
    // a card whose right click does something
    let mut chosen = None;
    for (i, c) in board.cells().iter().enumerate() {
        if c.is_empty() || c.is_hidden(c.len() - 1) {
            continue;
        }
        let mut b = board.clone();
        if b.right_click(i as i32, c.len() - 1) == 1 {
            chosen = Some((i, b));
            break;
        }
    }
    let (i, expect) = chosen.expect("a right-click move");
    let p = h.card_point(i, board.cell(i).len() as usize - 1, (8.0, 8.0));
    h.mv(p);
    h.button(p, PointerButton::Secondary, true);
    h.button(p, PointerButton::Secondary, false);
    assert_eq!(h.app.session().board.cell_strings(), expect.cell_strings());
}

#[test]
fn moves_are_animated_and_the_display_catches_up() {
    let mut h = Harness::new("Klondike", 12345, true);
    h.app.session_mut().settings.animations.right_click.enabled = true;
    let board = h.app.session().board.clone();
    let mut target = None;
    for (i, c) in board.cells().iter().enumerate() {
        if c.is_empty() || c.is_hidden(c.len() - 1) {
            continue;
        }
        let mut b = board.clone();
        if b.right_click(i as i32, c.len() - 1) == 1 {
            target = Some(i);
            break;
        }
    }
    let i = target.unwrap();
    // rebuild the app so the new animation setting is used
    let p = h.card_point(i, board.cell(i).len() as usize - 1, (8.0, 8.0));
    h.mv(p);
    h.button(p, PointerButton::Secondary, true);
    h.button(p, PointerButton::Secondary, false);
    // engine state is final at once; the display may still be catching up
    let final_state = h.app.session().board.cell_strings();
    for _ in 0..200 {
        if !h.app.animating() {
            break;
        }
        h.time += 0.05;
        h.frame(vec![]);
    }
    assert!(!h.app.animating());
    assert!(h.app.display_in_sync());
    assert_eq!(h.app.session().board.cell_strings(), final_state);
}

#[test]
fn undo_redo_commands_work_through_the_app() {
    let mut h = Harness::new("Klondike", 12345, false);
    let board = h.app.session().board.clone();
    let m = board.legal_moves()[0];
    let src_pt = h.card_point(m.src as usize, m.ind as usize, (6.0, 6.0));
    let dest_ind = (board.cell(m.dest as usize).len() - 1).max(0) as usize;
    let dest_pt = h.card_point(m.dest as usize, dest_ind, (6.0, 6.0));
    h.drag(src_pt, dest_pt);
    let moved = h.app.session().board.cell_strings();
    assert_eq!(h.app.session().board.moves(), 1);
    let ctx = h.ctx.clone();
    h.app.command(&ctx, Command::Undo);
    assert_eq!(h.app.session().board.cell_strings(), board.cell_strings());
    h.app.command(&ctx, Command::Redo);
    assert_eq!(h.app.session().board.cell_strings(), moved);
    h.app.command(&ctx, Command::UndoAll);
    assert_eq!(h.app.session().board.moves(), 0);
}

#[test]
fn animator_replays_engine_events_onto_the_display() {
    let (games, _) = load_games(None);
    let def = games.iter().find(|g| g.name == "Klondike").unwrap();
    let mut b = xmsol_core::Board::new();
    b.new_game_with_seed(def, 99);
    b.take_events();
    let mut anim = Animator::new();
    anim.sync(&b);
    let pre = anim.display().clone();
    let stock = b
        .cells()
        .iter()
        .position(|c| c.kind() == xmsol_core::rules::legacy::c::CELL_STOCK)
        .unwrap() as i32;
    b.click(stock, b.cell(stock as usize).len() - 1);
    let events = b.take_events();
    assert!(!events.is_empty());
    let cfg = AnimConfig::from_settings(&Settings::default().animations, true);
    anim.start(pre, &events, &cfg, &b, 0.0);
    assert!(anim.busy());
    assert!(!anim.display().matches(&b));
    let mut t = 0.0;
    while anim.tick(t, &b) {
        t += 0.02;
        assert!(t < 5.0, "animation never ends");
    }
    assert!(anim.display().matches(&b));
    assert_eq!(*anim.display(), Display::from_board(&b));
}

#[test]
fn the_game_list_opens_when_there_is_nothing_to_resume() {
    let ctx = egui::Context::default();
    let (games, _) = load_games(None);
    let session = Session::new(
        Paths::in_dir(std::path::Path::new("unused")),
        Settings::default(),
        Profile::in_memory(),
        games,
        vec![],
        false,
    );
    let app = XmsolApp::with_context(&ctx, session, Cli::default());
    assert!(app.game_list_open());
    assert!(app.session().board.game().is_none());
}

fn aces_app(win_animation: &str) -> Harness {
    aces_app_with(win_animation, "en", Cli::default())
}

fn aces_app_with(win_animation: &str, language: &str, cli: Cli) -> Harness {
    let xml = r#"<xmsol><game name="Aces" rank="a"><foundation repeat="4"/><tableau repeat="4" count="1"/></game></xmsol>"#;
    let games = xmsol_rules::parse_str(xml, "test.xml").unwrap();
    let settings = Settings {
        win_animation: win_animation.into(),
        language: language.into(),
        ..Settings::default()
    };
    let session = Session::new(
        Paths::in_dir(std::path::Path::new("unused")),
        settings,
        Profile::in_memory(),
        games,
        vec![],
        false,
    );
    let ctx = egui::Context::default();
    let mut app = XmsolApp::with_context(&ctx, session, cli);
    app.play_game("Aces", Some(3));
    let mut h = Harness {
        ctx,
        app,
        time: 1.0,
    };
    h.frame(vec![]);
    h.frame(vec![]);
    h
}

#[test]
fn a_win_plays_the_animation_then_asks_and_a_key_skips_it() {
    let mut h = aces_app("random");
    let ctx = h.ctx.clone();
    h.app.command(&ctx, Command::FastForward);
    assert!(h.app.session().board.is_finished());
    for _ in 0..200 {
        h.time += 0.05;
        h.frame(vec![]);
        if h.app.win_animation_active() {
            break;
        }
    }
    assert!(h.app.win_animation_active());
    assert!(!h.app.win_prompt_open());
    // a few frames of the animation
    for _ in 0..20 {
        h.time += 0.05;
        h.frame(vec![]);
    }
    assert!(h.app.win_animation_active() && !h.app.win_prompt_open());
    // any key skips it
    h.frame(vec![Event::Key {
        key: egui::Key::Space,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    }]);
    h.frame(vec![]);
    assert!(h.app.win_prompt_open());
    assert!(!h.app.win_animation_active());
}

#[test]
fn win_animation_none_goes_straight_to_the_prompt() {
    let mut h = aces_app("none");
    let ctx = h.ctx.clone();
    h.app.command(&ctx, Command::FastForward);
    for _ in 0..40 {
        h.time += 0.05;
        h.frame(vec![]);
    }
    assert!(h.app.win_prompt_open());
    assert!(!h.app.win_animation_active());
}

impl Harness {
    fn wait(&mut self, frames: usize) {
        for _ in 0..frames {
            self.time += 0.05;
            self.frame(vec![]);
        }
    }

    /// Press and release a key (egui takes a second press without a release for a repeat).
    fn tap(&mut self, key: egui::Key) {
        self.wait(10);
        for pressed in [true, false] {
            self.frame(vec![Event::Key {
                key,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers: Modifiers::NONE,
            }]);
        }
        self.wait(2);
    }

    fn skip_show(&mut self) {
        self.tap(egui::Key::Space);
    }
}

#[test]
fn a_show_can_be_played_again_from_the_prompt() {
    let mut h = aces_app("cascade");
    let ctx = h.ctx.clone();
    h.app.command(&ctx, Command::FastForward);
    while !h.app.win_animation_active() {
        h.wait(1);
    }
    h.skip_show();
    assert!(h.app.win_prompt_open());
    let wins = h.app.session().profile.log.len();
    for id in ["cascade", "galaxy"] {
        h.app.replay_win(&ctx, id);
        h.wait(5);
        assert!(h.app.win_animation_active() && !h.app.win_prompt_open());
        h.skip_show();
        assert!(h.app.win_prompt_open(), "the prompt comes back after {id}");
    }
    // watching again is not winning again
    assert_eq!(h.app.session().profile.log.len(), wins);
    // a real ending, with the show left to finish
    h.app.replay_win(&ctx, "leaves");
    for _ in 0..2000 {
        h.wait(1);
        if h.app.win_prompt_open() {
            break;
        }
    }
    assert!(h.app.win_prompt_open() && h.app.win_animation_active());
}

#[test]
fn the_key_that_skips_a_show_does_not_deal_a_new_game() {
    for key in [egui::Key::Enter, egui::Key::Space] {
        let mut h = aces_app("cascade");
        let ctx = h.ctx.clone();
        h.app.command(&ctx, Command::FastForward);
        while !h.app.win_animation_active() {
            h.wait(1);
        }
        h.tap(key);
        assert!(h.app.win_prompt_open(), "{key:?}");
        assert!(h.app.session().board.is_finished());
        // also when the prompt had the focus before
        h.app.replay_win(&ctx, "leaves");
        h.tap(key);
        assert!(h.app.win_prompt_open(), "{key:?} after a replay");
        // the next press deals
        h.tap(key);
        assert!(!h.app.win_prompt_open(), "{key:?}");
    }
}

#[test]
fn a_win_is_reported_with_its_records() {
    use xmsol_store::GameRecord;
    let mut h = aces_app("random");
    for _ in 0..4 {
        let r = GameRecord {
            won: true,
            time: 500,
            moves: 500,
            ..GameRecord::new("Aces", 1)
        };
        h.app.session_mut().profile.record_game(r).unwrap();
    }
    let ctx = h.ctx.clone();
    h.app.command(&ctx, Command::FastForward);
    h.wait(60);
    let r = h.app.session().last_win.clone().unwrap();
    assert_eq!((r.total_wins, r.streak, r.best_streak), (5, 5, true));
    assert_eq!((r.best_time, r.best_moves), (Some(500), Some(500)));
    assert!(h.app.win_show().is_some());
    h.skip_show();
    assert!(h.app.win_prompt_open() && h.app.gold_burst_active());
    h.wait(200);
    assert!(!h.app.gold_burst_active(), "it ends by itself");
}

#[test]
fn autoplay_cards_pulse_then_move_one_at_a_time_speeding_up_along_a_chain() {
    use xmsol_core::rules::legacy::c::{CELL_FOUNDATION, CELL_STOCK};
    use xmsol_core::{AnimKind, Event as GameEvent};
    let (games, _) = load_games(None);
    let def = games.iter().find(|g| g.name == "Klondike").unwrap();
    let mut b = xmsol_core::Board::new();
    b.new_game_with_seed(def, 99);
    b.take_events();
    let kind = |k| b.cells().iter().position(|c| c.kind() == k).unwrap();
    let (stock, found) = (kind(CELL_STOCK), kind(CELL_FOUNDATION));
    let n = b.cell(stock).len() as usize;
    // more than the 8 moves after which unset timings are sped up
    let events: Vec<GameEvent> = (0..12)
        .map(|i| GameEvent::CardsMoved {
            src: stock,
            dest: found,
            ind: n - 1 - i,
            dest_ind: i,
            count: 1,
            anim: AnimKind::Autoplay,
            animate: true,
        })
        .collect();
    let mut settings = Settings::default();
    let h = &mut settings.animations.autoplay_highlight;
    assert!(h.enabled && h.pulse_ms == 250 && h.move_ms == 500);
    let cfg = AnimConfig::from_settings(&settings.animations, true);

    let mut anim = Animator::new();
    anim.sync(&b);
    // autoplay only takes face-up cards
    let mut pre = anim.display().clone();
    pre.cells[stock].hidden.fill(false);
    anim.start(pre, &events, &cfg, &b, 0.0);
    // play it at 100 fps, noting each phase: (is pulse, start, card index)
    let mut phases: Vec<(bool, f64, usize)> = Vec::new();
    let mut t = 0.0;
    loop {
        let running = anim.tick(t, &b);
        let now = match (anim.pulse(t), anim.flight(t)) {
            (Some(p), None) => Some((true, p.ind)),
            (None, Some(f)) => Some((false, f.src_ind)),
            (None, None) => None,
            _ => panic!("pulse and move at once"),
        };
        if let Some((pulse, ind)) = now
            && phases.last().is_none_or(|l| (l.0, l.2) != (pulse, ind))
        {
            phases.push((pulse, t, ind));
        }
        if !running {
            break;
        }
        t += 0.01;
        assert!(t < 20.0, "animation never ends");
    }
    assert_eq!(phases.len(), 24, "{phases:?}");
    for (k, w) in phases.chunks(2).enumerate() {
        assert!(w[0].0 && !w[1].0, "card {k}: pulse, then move");
        assert_eq!((w[0].2, w[1].2), (n - 1 - k, n - 1 - k));
    }
    for (i, w) in phases.windows(2).enumerate() {
        // each card faster than the last for the first few, then steady
        let k = chain_speed(i / 2) as f64;
        let want = if w[0].0 { 0.25 } else { 0.5 } / k;
        let got = w[1].1 - w[0].1;
        assert!(
            (got - want).abs() < 0.025,
            "phase {i} lasted {got}s, want {want}"
        );
    }
    // 0.75 s, 0.5 s, 0.33 s, then 0.22 s a card
    let whole: f64 = (0..12).map(|k| 0.75 / chain_speed(k) as f64).sum();
    assert!(
        (whole..whole + 0.35).contains(&t),
        "whole chain took {t}s, want {whole}"
    );
    assert!(whole < 4.0);

    // switched off: no pulse, and the chain is sped up as before
    settings.animations.autoplay_highlight.enabled = false;
    let cfg = AnimConfig::from_settings(&settings.animations, true);
    let mut anim = Animator::new();
    anim.sync(&b);
    // autoplay only takes face-up cards
    let mut pre = anim.display().clone();
    pre.cells[stock].hidden.fill(false);
    anim.start(pre, &events, &cfg, &b, 0.0);
    anim.tick(0.01, &b);
    assert!(anim.pulse(0.01).is_none());
    assert!(anim.flight(0.01).is_some());
    let mut t = 0.0;
    while anim.tick(t, &b) {
        t += 0.02;
    }
    assert!(t < 2.0, "plain autoplay chain took {t}s");
}

#[test]
fn a_card_dealt_from_the_stock_is_face_up_before_autoplay_pulses_it() {
    use xmsol_core::rules::legacy::c::CELL_STOCK;
    use xmsol_core::{AnimKind, Event as GameEvent};
    let (games, _) = load_games(None);
    let def = games.iter().find(|g| g.name == "Klondike").unwrap();
    // find a deal where turning a stock card makes autoplay take it
    let found = (1..200).find_map(|seed| {
        let mut b = xmsol_core::Board::new();
        b.options.global_autoplay = true;
        b.new_game_with_seed(def, seed);
        b.take_events();
        let stock = b.cells().iter().position(|c| c.kind() == CELL_STOCK)?;
        for _ in 0..30 {
            let pre = Display::from_board(&b);
            let n = b.cell(stock).len();
            if n == 0 {
                break;
            }
            b.click(stock as i32, n - 1);
            let ev = b.take_events();
            let auto = ev.iter().any(|e| {
                matches!(e, GameEvent::CardsMoved { src, anim: AnimKind::Autoplay, .. } if *src != stock)
            });
            if matches!(ev.first(), Some(GameEvent::CardsMoved { src, .. }) if *src == stock) && auto {
                return Some((b, pre, ev));
            }
        }
        None
    });
    let (b, pre, events) = found.expect("a stock deal that autoplays");
    let cfg = AnimConfig::from_settings(&Settings::default().animations, true);
    let mut anim = Animator::new();
    anim.start(pre, &events, &cfg, &b, 0.0);
    let (mut t, mut pulses) = (0.0, 0);
    while anim.tick(t, &b) {
        if let Some(p) = anim.pulse(t) {
            pulses += 1;
            let d = &anim.display().cells[p.cell];
            assert!(!d.hidden[p.ind], "pulsing a face-down card at {t}s");
        }
        if let Some(f) = anim.flight(t)
            && f.src
                != b.cells()
                    .iter()
                    .position(|c| c.kind() == CELL_STOCK)
                    .unwrap()
        {
            assert!(f.cards.iter().all(|&(_, h)| !h), "flying face down at {t}s");
        }
        t += 0.01;
        assert!(t < 20.0, "animation never ends");
    }
    assert!(pulses > 0);
    assert_eq!(*anim.display(), Display::from_board(&b));
}

#[test]
fn a_click_during_a_pulsing_autoplay_chain_waits_for_it() {
    use xmsol_core::rules::legacy::c::CELL_STOCK;
    use xmsol_core::{AnimKind, Event as GameEvent};
    let (games, _) = load_games(None);
    let def = games.iter().find(|g| g.name == "Klondike").unwrap();
    // a deal and a number of stock clicks after which the next click autoplays 2+ cards
    let (seed, clicks) = (1..400)
        .find_map(|seed| {
            let mut b = xmsol_core::Board::new();
            b.options.global_autoplay = true;
            b.new_game_with_seed(def, seed);
            let stock = b.cells().iter().position(|c| c.kind() == CELL_STOCK)?;
            for k in 0..20 {
                let n = b.cell(stock).len();
                if n < 2 {
                    break;
                }
                b.take_events();
                b.click(stock as i32, n - 1);
                let autos = b
                    .take_events()
                    .iter()
                    .filter(|e| {
                        matches!(
                            e,
                            GameEvent::CardsMoved {
                                anim: AnimKind::Autoplay,
                                ..
                            }
                        )
                    })
                    .count();
                if autos >= 2 {
                    return Some((seed, k));
                }
            }
            None
        })
        .expect("a stock deal that autoplays a chain");

    let mut h = Harness::new("Klondike", seed, true);
    h.app.session_mut().board.options.global_autoplay = true;
    let stock = h
        .app
        .session()
        .board
        .cells()
        .iter()
        .position(|c| c.kind() == CELL_STOCK)
        .unwrap();
    let click_stock = |h: &mut Harness| {
        let n = h.app.session().board.cell(stock).len() as usize;
        let p = h.card_point(stock, n - 1, (10.0, 10.0));
        h.mv(p);
        h.button(p, PointerButton::Primary, true);
        h.button(p, PointerButton::Primary, false);
    };
    for _ in 0..clicks {
        click_stock(&mut h);
        h.settle();
    }
    // this deal sets off the chain
    click_stock(&mut h);
    let left = h.app.session().board.cell(stock).len();
    assert!(h.app.animating());
    // clicked again straight away: held, the chain keeps playing
    click_stock(&mut h);
    assert_eq!(
        h.app.session().board.cell(stock).len(),
        left,
        "click not held"
    );
    assert!(h.app.animating());
    h.time += 0.5;
    h.frame(vec![]);
    assert_eq!(h.app.session().board.cell(stock).len(), left);
    // once the chain has played the click runs
    h.settle();
    h.frame(vec![]);
    h.settle();
    assert_eq!(h.app.session().board.cell(stock).len(), left - 1);
}

/// A won game with its show skipped: the congratulations are on the screen.
fn congratulated(language: &str) -> Harness {
    let mut h = aces_app_with("cascade", language, Cli::default());
    let ctx = h.ctx.clone();
    h.app.command(&ctx, Command::FastForward);
    while !h.app.win_animation_active() {
        h.wait(1);
    }
    h.skip_show();
    h.wait(5);
    assert!(h.app.win_prompt_open());
    h
}

#[test]
fn the_congratulations_have_two_wide_buttons_and_a_close_box() {
    let mut h = congratulated("en");
    let title = h.text("Congratulations!").expect("title");
    let new = h.text("Start a new game").expect("new game");
    let again = h.text("Watch celebration again").expect("watch again");
    let mid = SCREEN.center().x;
    for r in [new, again] {
        assert!((r.center().x - mid).abs() < 2.0, "{r:?} is not centred");
    }
    h.wait(60);
    assert_eq!(h.text("Start a new game"), Some(new), "it keeps its size");
    assert!(title.bottom() < new.top() && new.bottom() < again.top());
    // only a demo offers the other animations
    for gone in ["Play another", "Select game", "Close"] {
        assert!(h.text(gone).is_none(), "{gone}");
    }
    // the buttons are wide: far left of the text is still on them
    h.click(again.center() - vec2(120.0, 0.0));
    assert!(h.app.win_animation_active() && !h.app.win_prompt_open());
    h.wait(30);
    h.skip_show();
    h.wait(5);
    assert!(h.app.win_prompt_open());
    // the box at the upper right closes it and leaves the game as it is
    h.click(Pos2::new(mid + 152.0, title.center().y));
    assert!(!h.app.win_prompt_open());
    assert!(h.app.session().board.is_finished());

    let mut h = congratulated("en");
    h.click(new.center() + vec2(120.0, 0.0));
    assert!(!h.app.win_prompt_open());
    assert!(!h.app.session().board.is_finished());
}

#[test]
fn a_demo_offers_the_other_animations() {
    let cli = Cli {
        win_demo: Some("cascade".into()),
        ..Cli::default()
    };
    let mut h = aces_app_with("random", "en", cli);
    for _ in 0..100 {
        h.wait(1);
        if h.app.win_animation_active() {
            break;
        }
    }
    // also after another round
    for _ in 0..2 {
        h.wait(30);
        h.tap(egui::Key::Escape);
        h.wait(5);
        assert!(h.app.win_prompt_open());
        assert!(h.text("Play another").is_some());
        let ctx = h.ctx.clone();
        h.app.replay_win(&ctx, "leaves");
    }
}

#[test]
fn the_congratulations_fit_in_every_language() {
    for (code, new, again) in [
        (
            "be",
            "Пачаць новую гульню",
            "Паглядзець святкаванне яшчэ раз",
        ),
        (
            "ca",
            "Comença una partida nova",
            "Torna a veure la celebració",
        ),
        ("cs", "Začít novou hru", "Přehrát oslavu znovu"),
        ("de", "Neues Spiel starten", "Feier noch einmal ansehen"),
        (
            "es",
            "Empezar una partida nueva",
            "Ver la celebración otra vez",
        ),
        (
            "fr",
            "Commencer une nouvelle partie",
            "Revoir la célébration",
        ),
        ("it", "Inizia una nuova partita", "Rivedi la celebrazione"),
        (
            "pl",
            "Rozpocznij nową grę",
            "Obejrzyj świętowanie jeszcze raz",
        ),
        ("ru", "Начать новую игру", "Посмотреть праздник ещё раз"),
        ("sr-Latn", "Započni novu igru", "Pogledaj proslavu ponovo"),
        ("sv", "Starta ett nytt spel", "Titta på firandet igen"),
    ] {
        let mut h = congratulated(code);
        for text in [new, again] {
            let r = h.text(text).unwrap_or_else(|| panic!("{code}: no {text}"));
            assert!(
                r.width() < 240.0 && r.height() < 24.0,
                "{code}: {text}: {r:?}"
            );
        }
        assert!(h.text("Congratulations!").is_none(), "{code}");
    }
}

/// Every text the port added is in the catalogues, where it is translated.
#[test]
fn every_added_text_is_in_the_catalogues() {
    fn sources(dir: &std::path::Path, out: &mut String) {
        for e in std::fs::read_dir(dir).unwrap() {
            let p = e.unwrap().path();
            if p.is_dir() {
                sources(&p, out);
            } else {
                *out += &std::fs::read_to_string(p).unwrap_or_default();
            }
        }
    }
    let mut src = String::new();
    sources(
        &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
        &mut src,
    );
    let en = include_str!("../../../assets/i18n/en/app.ftl");
    let mut count = 0;
    for part in src.split("\"app-").skip(1) {
        let key = format!("app-{}", part.split('"').next().unwrap());
        if key.contains(|c: char| !(c.is_ascii_alphanumeric() || c == '-')) {
            continue;
        }
        count += 1;
        assert!(
            en.lines().any(|l| l.starts_with(&format!("{key} = "))),
            "{key} is missing in app.ftl"
        );
    }
    assert!(count >= 79, "{count}");
}
