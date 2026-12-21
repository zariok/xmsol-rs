//! Development aid, no window: render the real app headlessly (egui_kittest + wgpu) while the
//! window is resized, to see how the board and the win animation follow the size.
//! `XMSOL_RENDER_DIR=dir cargo test -p xmsol-app --test resize_render -- --ignored --nocapture`

use egui::vec2;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;
use xmsol_app::app::XmsolApp;
use xmsol_app::cli::Cli;
use xmsol_app::session::{Paths, Session, load_games};
use xmsol_store::{Profile, Settings};

fn make_app(ctx: &egui::Context, cli: Cli) -> XmsolApp {
    let (games, _) = load_games(None);
    let session = Session::new(
        Paths::in_dir(std::path::Path::new("unused")),
        Settings::default(),
        Profile::in_memory(),
        games,
        vec![],
        false,
    );
    let mut app = XmsolApp::with_context(ctx, session, cli);
    app.play_game("Klondike", Some(7));
    app
}

fn save(h: &mut Harness<'_, Option<XmsolApp>>, dir: &str, name: &str) {
    let img = h.render().expect("render");
    let path = format!("{dir}/{name}.png");
    img.save(&path).expect("save");
    println!("wrote {path} ({}x{})", img.width(), img.height());
}

#[test]
#[ignore = "development aid: writes PNGs"]
fn render_resize_sequence() {
    let dir = std::env::var("XMSOL_RENDER_DIR").expect("set XMSOL_RENDER_DIR");
    let cli = Cli {
        win_demo: Some("cascade".into()),
        ..Cli::default()
    };
    let mut h = Harness::builder()
        .with_size(vec2(1280.0, 800.0))
        .with_step_dt(1.0 / 30.0)
        .allow_missing_glyphs()
        .build_ui_state(
            move |ui, app: &mut Option<XmsolApp>| {
                // the app installs its fonts when created: draw from the next frame on
                match app {
                    None => *app = Some(make_app(ui.ctx(), cli.clone())),
                    Some(app) => app.update(ui),
                }
            },
            None,
        );
    h.run_steps(90); // 3 s of cascade
    save(&mut h, &dir, "a-1280x800-cascade-3s");
    // drag the bottom-right corner in and out, as a user would
    let sizes = [
        (1100.0, 700.0),
        (900.0, 560.0),
        (1300.0, 850.0),
        (800.0, 500.0),
        (1400.0, 900.0),
        (1000.0, 620.0),
        (1280.0, 800.0),
    ];
    for (i, (w, hgt)) in sizes.iter().enumerate() {
        // several intermediate frames per drag, like real resize events
        for k in 1..=4 {
            let t = k as f32 / 4.0;
            let cur = h.ctx.content_rect().size();
            h.set_size(cur + (vec2(*w, *hgt) - cur) * t);
            h.step();
        }
        h.run_steps(5);
        save(&mut h, &dir, &format!("b{i}-{}x{}", *w as i32, *hgt as i32));
    }
}

#[test]
#[ignore = "development aid: writes PNGs"]
fn render_shapes_normal_game() {
    let dir = std::env::var("XMSOL_RENDER_DIR").expect("set XMSOL_RENDER_DIR");
    let mut h = Harness::builder()
        .with_size(vec2(1280.0, 800.0))
        .with_step_dt(1.0 / 30.0)
        .allow_missing_glyphs()
        .build_ui_state(
            |ui, app: &mut Option<XmsolApp>| match app {
                None => *app = Some(make_app(ui.ctx(), Cli::default())),
                Some(app) => app.update(ui),
            },
            None,
        );
    h.run_steps(30);
    for (w, hgt) in [
        (600.0, 900.0),
        (1600.0, 500.0),
        (700.0, 450.0),
        (1280.0, 800.0),
    ] {
        for k in 1..=6 {
            let cur = h.ctx.content_rect().size();
            h.set_size(cur + (vec2(w, hgt) - cur) * (k as f32 / 6.0));
            h.step();
        }
        h.run_steps(5);
        save(&mut h, &dir, &format!("c-{}x{}", w as i32, hgt as i32));
    }
}

#[test]
#[ignore = "development aid: writes PNGs"]
fn render_autoplay_pulse() {
    let dir = std::env::var("XMSOL_RENDER_DIR").expect("set XMSOL_RENDER_DIR");
    let xml = r#"<xmsol><game name="Aces" rank="a"><foundation repeat="4"/><tableau repeat="4" count="1"/></game></xmsol>"#;
    let games = xmsol_rules::parse_str(xml, "test.xml").unwrap();
    let mut h = Harness::builder()
        .with_size(vec2(900.0, 600.0))
        .with_step_dt(1.0 / 100.0)
        .allow_missing_glyphs()
        .build_ui_state(
            move |ui, app: &mut Option<XmsolApp>| match app {
                None => {
                    let session = Session::new(
                        Paths::in_dir(std::path::Path::new("unused")),
                        Settings::default(),
                        Profile::in_memory(),
                        games.clone(),
                        vec![],
                        false,
                    );
                    let mut a = XmsolApp::with_context(ui.ctx(), session, Cli::default());
                    a.play_game("Aces", Some(3));
                    *app = Some(a);
                }
                Some(app) => app.update(ui),
            },
            None,
        );
    h.run_steps(3);
    let ctx = h.ctx.clone();
    h.state_mut()
        .as_mut()
        .unwrap()
        .command(&ctx, xmsol_app::commands::Command::FastForward);
    // 10 ms a step: pulse 0..25, move 25..75
    let mut at = 0;
    for (name, step) in [
        ("pulse-08", 8),
        ("pulse-14", 14),
        ("pulse-20", 20),
        ("move-50", 50),
    ] {
        h.run_steps(step - at);
        at = step;
        save(&mut h, &dir, &format!("autoplay-{name}"));
    }
}

#[test]
#[ignore = "development aid: writes PNGs"]
fn render_empty_stock() {
    use xmsol_core::rules::legacy::c::CELL_STOCK;
    let dir = std::env::var("XMSOL_RENDER_DIR").expect("set XMSOL_RENDER_DIR");
    let mut h = Harness::builder()
        .with_size(vec2(1000.0, 650.0))
        .with_step_dt(1.0 / 30.0)
        .allow_missing_glyphs()
        .build_ui_state(
            move |ui, app: &mut Option<XmsolApp>| match app {
                None => {
                    let (games, _) = load_games(None);
                    let session = Session::new(
                        Paths::in_dir(std::path::Path::new("unused")),
                        Settings {
                            autoplay: false,
                            theme: std::env::var("XMSOL_THEME").unwrap_or("classic".into()),
                            cell: std::env::var("XMSOL_CELL").ok(),
                            ..Settings::default()
                        },
                        Profile::in_memory(),
                        games,
                        vec![],
                        false,
                    );
                    let mut a = XmsolApp::with_context(ui.ctx(), session, Cli::default());
                    a.play_game("Klondike", Some(7));
                    *app = Some(a);
                }
                Some(app) => app.update(ui),
            },
            None,
        );
    h.run_steps(3);
    for _ in 0..40 {
        let app = h.state().as_ref().unwrap();
        let b = &app.session().board;
        let stock = b
            .cells()
            .iter()
            .position(|c| c.kind() == CELL_STOCK)
            .unwrap();
        if b.cell(stock).is_empty() {
            break;
        }
        let g = app.board_geometry(app.last_board_rect(), 1.0);
        let c = b.cell(stock);
        let p = g.pos((g.params.scale_x(c.def.x), g.params.scale_y(c.def.y))) + vec2(20.0, 20.0);
        for pressed in [true, false] {
            h.input_mut().events.push(egui::Event::PointerButton {
                pos: p,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            });
            h.step();
        }
        h.run_steps(15);
    }
    h.run_steps(10);
    save(&mut h, &dir, "empty-stock");
}

/// Development aid: a fresh Klondike deal in the theme named by `XMSOL_THEME`, then the same
/// board in a smaller window (cards redrawn at the new size).
/// `XMSOL_RENDER_DIR=dir XMSOL_THEME=aguilar-color cargo test -p xmsol-app --test resize_render render_theme_board -- --ignored`
#[test]
#[ignore = "development aid: writes PNGs"]
fn render_theme_board() {
    let dir = std::env::var("XMSOL_RENDER_DIR").expect("set XMSOL_RENDER_DIR");
    let theme = std::env::var("XMSOL_THEME").unwrap_or("classic".into());
    let t = theme.clone();
    let mut h = Harness::builder()
        .with_size(vec2(1000.0, 650.0))
        .with_step_dt(1.0 / 30.0)
        .with_render_cursor(false)
        .allow_missing_glyphs()
        .build_ui_state(
            move |ui, app: &mut Option<XmsolApp>| match app {
                None => {
                    let (games, _) = load_games(None);
                    let session = Session::new(
                        Paths::in_dir(std::path::Path::new("unused")),
                        Settings {
                            autoplay: false,
                            theme: t.clone(),
                            ..Settings::default()
                        },
                        Profile::in_memory(),
                        games,
                        vec![],
                        false,
                    );
                    let mut a = XmsolApp::with_context(ui.ctx(), session, Cli::default());
                    a.play_game("Klondike", Some(7));
                    *app = Some(a);
                }
                Some(app) => app.update(ui),
            },
            None,
        );
    h.run_steps(40);
    save(&mut h, &dir, &format!("board-{theme}"));
    h.set_size(vec2(640.0, 430.0));
    h.run_steps(40);
    save(&mut h, &dir, &format!("board-{theme}-small"));
}

/// Development aid: the Rules window of `XMSOL_GAME` (default Klondike), first as opened, then
/// with the mouse on the section named by `XMSOL_SECTION` (default "Foundations (4)").
/// `XMSOL_RENDER_DIR=dir cargo test -p xmsol-app --test resize_render render_rules_window -- --ignored`
#[test]
#[ignore = "development aid: writes PNGs"]
fn render_rules_window() {
    use xmsol_app::commands::Command;
    let dir = std::env::var("XMSOL_RENDER_DIR").expect("set XMSOL_RENDER_DIR");
    let game = std::env::var("XMSOL_GAME").unwrap_or("Klondike".into());
    let section = std::env::var("XMSOL_SECTION").unwrap_or("Foundations (4)".into());
    let g = game.clone();
    let mut h = Harness::builder()
        .with_size(vec2(1100.0, 720.0))
        .with_step_dt(1.0 / 30.0)
        .with_render_cursor(false)
        .allow_missing_glyphs()
        .build_ui_state(
            move |ui, app: &mut Option<XmsolApp>| match app {
                None => {
                    let mut a = make_app(ui.ctx(), Cli::default());
                    a.play_game(&g, Some(7));
                    a.command(ui.ctx(), Command::Rules);
                    *app = Some(a);
                }
                Some(app) => app.update(ui),
            },
            None,
        );
    h.run_steps(30);
    let slug = game.to_lowercase().replace(' ', "-");
    save(&mut h, &dir, &format!("rules-{slug}"));
    h.get_by_label(&section).hover();
    h.run_steps(10);
    save(&mut h, &dir, &format!("rules-{slug}-hover"));
}

/// Dev aid: the About box. `XMSOL_RENDER_DIR=... cargo test -p xmsol-app --test resize_render
/// render_about_window -- --ignored`
#[test]
#[ignore]
fn render_about_window() {
    use xmsol_app::commands::Command;
    let dir = std::env::var("XMSOL_RENDER_DIR").expect("set XMSOL_RENDER_DIR");
    let mut h = Harness::builder()
        .with_size(vec2(800.0, 600.0))
        .with_step_dt(1.0 / 30.0)
        .with_render_cursor(false)
        .allow_missing_glyphs()
        .build_ui_state(
            move |ui, app: &mut Option<XmsolApp>| match app {
                None => {
                    let mut a = make_app(ui.ctx(), Cli::default());
                    a.play_game("Klondike", Some(7));
                    a.command(ui.ctx(), Command::About);
                    *app = Some(a);
                }
                Some(app) => app.update(ui),
            },
            None,
        );
    h.run_steps(30);
    save(&mut h, &dir, "about");
}
