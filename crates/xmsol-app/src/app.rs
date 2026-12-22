//! The eframe application: state, event handling, board interaction.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};
use std::time::Duration;

use egui::{CursorIcon, Frame, PointerButton, Pos2, Sense};
use xmsol_core::Event;
use xmsol_store::Settings;
use xmsol_store::WinGrade;

use crate::action_map::{self, Drag, Press};
use crate::anim::{AnimConfig, Animator};
use crate::board_view::{self, Geometry, Overlay};
use crate::cli::Cli;
use crate::commands::{Command, Shortcuts};
use crate::dialogs::Dialogs;
use crate::session::{Session, ThemeMode};
use crate::strings::Tr;
use crate::theme::bundled::DEFAULT_THEME;
use crate::theme::{CardPainter, ItemKind, ThemeLibrary, ThemePreference, ThemeSelection};
use crate::win_anim::burst::GoldBurst;
use crate::win_anim::card_bitmap::CardBitmaps;
use crate::win_anim::{self, WinRunner};

/// Maximum delay and distance (points) of a double click.
const DOUBLE_CLICK_SECS: f64 = 0.4;
const DOUBLE_CLICK_DIST: f32 = 6.0;

#[derive(Default)]
pub(crate) struct InputState {
    pub drag: Option<Drag>,
    pub reveal: Option<(usize, usize)>,
    pub last_click: Option<(f64, Pos2)>,
    pub hover_pile: Option<usize>,
    /// Board clicks made while an autoplay chain was pulsing, replayed once it ends.
    pub waiting: Vec<Waiting>,
}

/// A board click held back until the autoplay chain finishes.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Waiting {
    /// Primary press: position and time (for double clicks).
    Press(Pos2, f64),
    Release(Pos2),
    Secondary(Pos2),
}

/// At most this many held clicks; more are dropped.
const MAX_WAITING: usize = 16;

pub(crate) struct ScreenshotJob {
    pub path: PathBuf,
    /// 0 = not requested yet, 1 = requested, 2 = written, 3 = failed.
    pub state: Arc<AtomicU8>,
    pub requested_at_frame: u32,
}

pub struct XmsolApp {
    pub(crate) session: Session,
    pub(crate) tr: Tr,
    pub(crate) lib: ThemeLibrary,
    pub(crate) selection: ThemeSelection,
    pub(crate) painter: CardPainter,
    visuals_key: String,
    /// Board layout for the current game, area and look; refitted only when one changes, so
    /// cards keep their size during play.
    fit_cache: std::cell::RefCell<Option<(FitKey, Geometry)>>,
    pub(crate) anim: Animator,
    pub(crate) anim_cfg: AnimConfig,
    pub(crate) shortcuts: Shortcuts,
    pub(crate) input: InputState,
    pub(crate) dialogs: Dialogs,
    pub(crate) now: f64,
    frames: u32,
    /// With `XMSOL_TRACE` set: the last traced window/drawing sizes (see [`trace`]).
    trace_size: Option<String>,
    /// Screen size seen last frame, and until when to keep repainting after it changed.
    resize_settle: (egui::Vec2, f64),
    clock: f64,
    pending_win: bool,
    title: String,
    pub(crate) shot: Option<ScreenshotJob>,
    window: Option<WindowGeo>,
    board_rect: egui::Rect,
    /// The win animation being played over the board.
    win: Option<WinRunner>,
    /// The won table, for playing a show again, and the show played last.
    win_table: Option<(crate::display::Display, Option<&'static str>)>,
    /// The prompt's contents while a show is played again.
    win_held: Option<crate::dialogs::WinInfo>,
    /// The gold burst behind the prompt and when it began.
    gold: Option<(GoldBurst, f64)>,
    win_bitmaps: CardBitmaps,
    win_last_now: f64,
    win_started: f64,
    /// `--win-demo`: animation id and the time to freeze at, until it is set up.
    win_demo: Option<(String, f32)>,
    /// Started with `--win-demo`: the prompt then offers the other animations as well.
    pub(crate) is_win_demo: bool,
    demo_frozen: bool,
    /// A live `--win-demo` (no screenshot): its animation id. Clicks do not end it (Esc does)
    /// and a resize restarts it at the new size.
    demo_live: Option<String>,
}

#[derive(Clone, Copy, Debug)]
struct WindowGeo {
    pos: Option<Pos2>,
    size: egui::Vec2,
    maximized: bool,
}

pub fn selection_from_settings(s: &Settings) -> ThemeSelection {
    let theme = if s.theme.is_empty() || s.theme == "default" {
        DEFAULT_THEME.to_owned()
    } else {
        s.theme.clone()
    };
    ThemeSelection {
        theme,
        faces: s.card_face.clone(),
        back: s.card_back.clone(),
        cell: s.cell.clone(),
        background: s.background.clone(),
    }
}

pub fn preference_for(mode: ThemeMode) -> Option<ThemePreference> {
    match mode {
        ThemeMode::Theme => None,
        ThemeMode::System => Some(ThemePreference::System),
        ThemeMode::Light => Some(ThemePreference::Light),
        ThemeMode::Dark => Some(ThemePreference::Dark),
    }
}

impl XmsolApp {
    pub fn new(cc: &eframe::CreationContext<'_>, session: Session, cli: Cli) -> XmsolApp {
        XmsolApp::with_context(&cc.egui_ctx, session, cli)
    }

    /// The app on an egui context (tests drive it through `Context::run_ui`).
    pub fn with_context(ctx: &egui::Context, mut session: Session, cli: Cli) -> XmsolApp {
        let tr = Tr::new(&session.settings.language);
        let lib = ThemeLibrary::new(session.paths.user_root.clone());
        let mut selection = selection_from_settings(&session.settings);
        match cli.selection(&lib, selection.clone()) {
            Ok(s) => selection = s,
            Err(e) => session.warnings.push(e),
        }
        let selection = lib.settle_parts_only(selection);
        if let Some(m) = cli.mode {
            session.set_theme_mode(m);
        }
        let painter = CardPainter::new(ctx, lib.resolve(&selection));
        let screenshot = cli.screenshot.is_some();
        let cli_dialog = cli.dialog.clone();
        let cli_win_demo = cli.win_demo.clone().map(|d| (d, cli.win_at));
        if let Some(scale) = cli.scale {
            ctx.set_pixels_per_point(scale);
        }
        if cli.demo {
            session.add_demo_records();
        }

        let mut show_list = false;
        // the game: a requested deal, the unfinished game of the last run, or a default one
        if let Some(name) = &cli.game {
            if !session.start_game(name, cli.seed) {
                session.warnings.push(format!("Unknown game {name:?}"));
            }
        } else if screenshot {
            session.start_game("Klondike", cli.seed);
        } else if !session.restore_last() {
            // like the original, nothing to resume: offer the game list (a known last game of
            // the settings is dealt behind it so the table is not empty)
            show_list = true;
            if session.game_named(&session.settings.game).is_some() {
                session.start_default_game();
            }
        }
        session.board.take_events();

        let anim_cfg = if screenshot {
            AnimConfig::disabled()
        } else {
            AnimConfig::from_settings(&session.settings.animations, true)
        };
        let mut app = XmsolApp {
            shortcuts: Shortcuts::new(&session.settings.shortcuts),
            anim: Animator::new(),
            anim_cfg,
            session,
            tr,
            lib,
            selection,
            painter,
            visuals_key: String::new(),
            fit_cache: Default::default(),
            input: InputState::default(),
            dialogs: Dialogs::default(),
            now: 0.0,
            frames: 0,
            trace_size: std::env::var_os("XMSOL_TRACE").map(|_| String::new()),
            resize_settle: (egui::Vec2::ZERO, 0.0),
            clock: 0.0,
            pending_win: false,
            title: String::new(),
            shot: cli.screenshot.map(|path| ScreenshotJob {
                path,
                state: Arc::new(AtomicU8::new(0)),
                requested_at_frame: 0,
            }),
            window: None,
            board_rect: egui::Rect::NOTHING,
            win: None,
            win_table: None,
            win_held: None,
            gold: None,
            win_bitmaps: CardBitmaps::new(),
            win_last_now: 0.0,
            win_started: 0.0,
            is_win_demo: cli_win_demo.is_some(),
            win_demo: cli_win_demo,
            demo_frozen: false,
            demo_live: None,
        };
        app.anim.sync(&app.session.board);
        app.apply_visuals(ctx);
        if show_list {
            app.open_select_game();
        }
        if let Some(d) = cli_dialog {
            app.open_dialog_named(&d);
        }
        app
    }

    // ---- theme -----------------------------------------------------------------------------

    pub(crate) fn apply_visuals(&mut self, ctx: &egui::Context) {
        let resolved = self.lib.resolve(&self.selection);
        let key = format!("{}/{:?}", resolved.theme.id, self.session.theme_mode());
        if key != self.visuals_key {
            self.visuals_key = key;
            for mode in [egui::Theme::Dark, egui::Theme::Light] {
                ctx.style_mut_of(mode, |s| s.text_styles = egui::Style::default().text_styles);
            }
            resolved
                .theme
                .apply_visuals_with(ctx, preference_for(self.session.theme_mode()));
        }
        self.painter.update(resolved);
        let s = &mut self.session.settings;
        s.theme = self.selection.theme.clone();
        s.card_face = self.selection.faces.clone();
        s.card_back = self.selection.back.clone();
        s.cell = self.selection.cell.clone();
        s.background = self.selection.background.clone();
        ctx.request_repaint();
    }

    pub(crate) fn set_theme(&mut self, ctx: &egui::Context, id: &str) {
        self.selection = self.lib.settle_parts_only(ThemeSelection::with_theme(id));
        self.apply_visuals(ctx);
    }

    pub(crate) fn set_item(&mut self, ctx: &egui::Context, kind: ItemKind, id: String) {
        self.selection.set_item(kind, Some(id));
        self.apply_visuals(ctx);
    }

    pub(crate) fn step_item(&mut self, ctx: &egui::Context, kind: ItemKind, forward: bool) {
        let Some(cur) = self.lib.effective_item_id(kind, &self.selection) else {
            return;
        };
        if let Some(next) = self.lib.step_item(kind, &cur, forward) {
            self.set_item(ctx, kind, next);
        }
    }

    pub(crate) fn set_theme_mode(&mut self, ctx: &egui::Context, mode: ThemeMode) {
        self.session.set_theme_mode(mode);
        self.visuals_key.clear();
        self.apply_visuals(ctx);
    }

    // ---- engine access ---------------------------------------------------------------------

    /// Run an engine action and queue the animation of what it did.
    pub(crate) fn engine<R>(&mut self, f: impl FnOnce(&mut xmsol_core::Board) -> R) -> R {
        self.anim.finish(&self.session.board);
        let pre = self.anim.display().clone();
        let r = f(&mut self.session.board);
        self.after_engine(pre);
        r
    }

    fn after_engine(&mut self, pre: crate::display::Display) {
        let events = self.session.board.take_events();
        let won = self.session.handle_events(&events);
        if events.iter().any(|e| matches!(e, Event::NewGame)) {
            self.anim.sync(&self.session.board);
            self.input.waiting.clear();
            self.clock = 0.0;
        } else {
            self.anim
                .start(pre, &events, &self.anim_cfg, &self.session.board, self.now);
        }
        if won {
            self.pending_win = true;
        }
    }

    /// Start or replace the game through the session (which logs an abandoned game).
    pub(crate) fn game_op(&mut self, f: impl FnOnce(&mut Session)) {
        self.engine(|_| ());
        let pre = self.anim.display().clone();
        f(&mut self.session);
        self.after_engine(pre);
        self.dialogs.win = None;
        self.win = None;
        self.pending_win = false;
    }

    fn clear_input(&mut self) {
        self.input.drag = None;
        self.input.reveal = None;
    }

    // ---- commands --------------------------------------------------------------------------

    pub(crate) fn run(&mut self, ctx: &egui::Context, cmd: Command) {
        match cmd {
            Command::SelectGame => self.open_select_game(),
            Command::NewGame => {
                if self.session.current_name().is_some() {
                    self.clear_input();
                    self.game_op(|s| {
                        s.new_game();
                    });
                } else {
                    self.open_select_game();
                }
            }
            Command::NewGameNumber => self.open_new_number(),
            Command::RandomGame => {
                self.clear_input();
                self.game_op(|s| {
                    s.random_game();
                });
            }
            Command::ChangePlayer => self.open_player(),
            Command::Statistics => self.dialogs.stats = true,
            Command::Options => self.dialogs.options = true,
            Command::Exit => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
            Command::Undo => {
                self.engine(|b| b.undo());
            }
            Command::Redo => {
                self.engine(|b| b.redo());
            }
            Command::UndoAll => {
                self.engine(|b| b.undo_all());
            }
            Command::RedoAll => {
                self.engine(|b| b.redo_all());
            }
            Command::FastForward => {
                self.engine(|b| b.fast_forward());
            }
            Command::MirrorLr => self.session.settings.mirror_x ^= true,
            Command::MirrorUd => self.session.settings.mirror_y ^= true,
            Command::Spread => {
                let s = &mut self.session.settings.spacing;
                s.dx += 1;
                s.dy += 1;
                s.hidden_dx += 1;
                s.hidden_dy += 1;
            }
            Command::Tighten => {
                let s = &mut self.session.settings.spacing;
                if s.dx > 0 && s.dy > 0 {
                    s.dx -= 1;
                    s.dy -= 1;
                    s.hidden_dx -= 1;
                    s.hidden_dy -= 1;
                }
            }
            Command::ToggleToolbar => self.session.settings.show_toolbar ^= true,
            Command::ToggleStatusBar => self.session.settings.show_statusbar ^= true,
            Command::Refresh => self.refresh(ctx),
            Command::ReloadGame => {
                self.clear_input();
                self.game_op(|s| {
                    s.reload_rules();
                    s.reload_game();
                });
            }
            Command::LastGame => {
                self.clear_input();
                self.game_op(|s| {
                    s.reload_rules();
                    s.last_game();
                });
            }
            Command::NextFaces => self.step_item(ctx, ItemKind::Faces, true),
            Command::PrevFaces => self.step_item(ctx, ItemKind::Faces, false),
            Command::NextBack => self.step_item(ctx, ItemKind::Back, true),
            Command::PrevBack => self.step_item(ctx, ItemKind::Back, false),
            Command::NextCell => self.step_item(ctx, ItemKind::Cell, true),
            Command::PrevCell => self.step_item(ctx, ItemKind::Cell, false),
            Command::NextBackground => self.step_item(ctx, ItemKind::Background, true),
            Command::PrevBackground => self.step_item(ctx, ItemKind::Background, false),
            Command::Help => self.dialogs.help = true,
            Command::Rules => self.dialogs.rules = true,
            Command::About => self.dialogs.about = true,
        }
    }

    /// `ID_REFRESH`: re-read the themes and the rules files.
    fn refresh(&mut self, ctx: &egui::Context) {
        self.lib.rescan();
        let (games, warnings) =
            crate::session::load_games(self.session.paths.user_rules_dir().as_deref());
        self.session.games = games;
        self.session.warnings.extend(warnings);
        self.visuals_key.clear();
        self.apply_visuals(ctx);
    }

    /// Whether the clock may run: a modal dialog pauses it like the original's `dialogBox`.
    fn clock_running(&self, ctx: &egui::Context) -> bool {
        let (focused, minimized) = ctx.input(|i| {
            let v = i.viewport();
            (v.focused.unwrap_or(true), v.minimized.unwrap_or(false))
        });
        self.session.board.game().is_some()
            && !self.session.board.is_finished()
            && focused
            && !minimized
            && !self.dialogs.pausing()
            && self.dialogs.win.is_none()
    }

    fn update_clock(&mut self, ctx: &egui::Context) {
        if !self.clock_running(ctx) {
            return;
        }
        self.clock += ctx.input(|i| i.stable_dt).min(0.5) as f64;
        while self.clock >= 1.0 {
            self.clock -= 1.0;
            let t = self.session.board.playtime();
            self.session.board.set_playtime(t + 1);
        }
        ctx.request_repaint_after(Duration::from_millis(250));
    }

    fn track_window(&mut self, ctx: &egui::Context) {
        if let Some(last) = &mut self.trace_size {
            // read outside `ctx.input`: both lock the context, and nesting them deadlocks
            let content = ctx.content_rect();
            let line = ctx.input(|i| {
                let v = i.viewport();
                let r = |r: Option<egui::Rect>| {
                    r.map_or("?".to_owned(), |r| {
                        format!(
                            "{:.0}x{:.0}@{:.0},{:.0}",
                            r.width(),
                            r.height(),
                            r.min.x,
                            r.min.y
                        )
                    })
                };
                format!(
                    "content {} | inner {} | outer {} | ppp {:.3} native {:?} | monitor {:?}",
                    r(Some(content)),
                    r(v.inner_rect),
                    r(v.outer_rect),
                    i.pixels_per_point,
                    v.native_pixels_per_point,
                    v.monitor_size,
                )
            });
            if *last != line {
                trace(&format!("frame {} t={:.2}: {line}", self.frames, self.now));
                *last = line;
            }
        }
        // A frame dropped by the GPU during a live resize (see `main::surface_status`) must not
        // leave the window showing an old size: for a second after the size last changed, keep
        // repainting so the final size is always drawn.
        let size = ctx.content_rect().size();
        if size != self.resize_settle.0 {
            self.resize_settle = (size, self.now + 1.0);
        }
        if self.now < self.resize_settle.1 {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
        let geo = ctx.input(|i| {
            let v = i.viewport();
            v.inner_rect.map(|r| WindowGeo {
                pos: v.outer_rect.map(|o| o.min),
                size: r.size(),
                maximized: v.maximized.unwrap_or(false),
            })
        });
        if let Some(g) = geo {
            // keep the last restored (not maximized) size and position
            let prev = self.window;
            self.window = Some(if g.maximized {
                WindowGeo {
                    maximized: true,
                    ..prev.unwrap_or(g)
                }
            } else {
                g
            });
        }
    }

    fn update_title(&mut self, ctx: &egui::Context) {
        let title = match self.session.current_name() {
            Some(n) => format!("{} - {n}", crate::about::APP_NAME),
            None => crate::about::APP_NAME.to_owned(),
        };
        if title != self.title {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.title = title;
        }
    }

    // ---- the board -------------------------------------------------------------------------

    pub(crate) fn geometry(&self, rect: egui::Rect, ppp: f32) -> Geometry {
        let s = &self.session.settings;
        let aspect = self.painter.card_aspect();
        let key = FitKey {
            game: self.session.current_name(),
            seed: self.session.board.seed(),
            size: [
                rect.width().to_bits(),
                rect.height().to_bits(),
                ppp.to_bits(),
            ],
            aspect: aspect.to_bits(),
            mirror: [s.mirror_x, s.mirror_y],
            spacing: s.spacing,
        };
        let mut cache = self.fit_cache.borrow_mut();
        if let Some((k, g)) = cache.as_ref()
            && *k == key
        {
            return Geometry { rect, ..*g };
        }
        let g = Geometry::new(rect, ppp, aspect, s, &self.session.board);
        *cache = Some((key, g));
        g
    }

    fn board_ui(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let rect = ui.available_rect_before_wrap();
        self.board_rect = rect;
        let resp = ui.allocate_rect(rect, Sense::click_and_drag());
        let ppp = ctx.pixels_per_point();
        let geo = self.geometry(rect, ppp);
        if self.win.is_some() {
            self.paint_win(ui, &geo);
            return;
        }
        let hovered = resp.hovered();

        let (pos, p_press, p_release, s_press, m_press, m_down, p_down) = ctx.input(|i| {
            (
                i.pointer.latest_pos(),
                i.pointer.button_pressed(PointerButton::Primary),
                i.pointer.button_released(PointerButton::Primary),
                i.pointer.button_pressed(PointerButton::Secondary),
                i.pointer.button_pressed(PointerButton::Middle),
                i.pointer.button_down(PointerButton::Middle),
                i.pointer.button_down(PointerButton::Primary),
            )
        });

        self.replay_waiting(&geo);
        if let Some(pos) = pos {
            let (mx, my) = geo.px(pos);
            // during a pulsing autoplay chain (or while earlier clicks still wait) clicks queue
            let hold = self.anim.holds_input() || !self.input.waiting.is_empty();
            let mut wait = |w: Waiting| {
                if self.input.waiting.len() < MAX_WAITING {
                    self.input.waiting.push(w);
                }
            };
            let held_press = p_press && hovered && hold;
            if held_press {
                wait(Waiting::Press(pos, self.now));
            }
            if s_press && hovered && hold {
                wait(Waiting::Secondary(pos));
            }
            // the release of a held press waits with it
            let held_release = p_release
                && self.input.drag.is_none()
                && self
                    .input
                    .waiting
                    .iter()
                    .any(|w| matches!(w, Waiting::Press(..)));
            if held_release {
                self.input.waiting.push(Waiting::Release(pos));
            }
            if p_press && hovered && !held_press {
                self.left_press(&geo, pos, mx, my);
            }
            if s_press && hovered && !hold {
                self.engine(|b| action_map::right_click(b, &geo.params, mx, my));
            }
            if m_press && hovered {
                self.anim.finish(&self.session.board);
                self.input.reveal =
                    action_map::middle_press(&self.session.board, &geo.params, mx, my);
            }
            if !m_down {
                self.input.reveal = None;
            }
            if p_release && let Some(d) = self.input.drag.take() {
                self.engine(|b| action_map::left_release(b, &geo.params, &d, mx, my));
            }
            self.input.hover_pile = if hovered && !self.anim.busy() {
                xmsol_core::layout::hit_test(&geo.params, &self.session.board, mx, my, None)
                    .map(|h| h.cell)
            } else {
                None
            };
        } else {
            self.input.hover_pile = None;
            if p_release {
                self.input.drag = None;
            }
        }
        if !p_down && self.input.drag.is_some() && !p_release {
            // the button went up outside the window
            self.input.drag = None;
        }

        // overlay data
        let mut overlay = Overlay::default();
        if let Some(d) = self.input.drag
            && let Some(pos) = pos
        {
            let (mx, my) = geo.px(pos);
            overlay.drag = Some((d, (mx + d.offset.0, my + d.offset.1)));
            let board = &self.session.board;
            overlay.drop_targets = (0..board.cells().len())
                .filter(|&i| action_map::can_drop(board, &d, i))
                .collect();
            overlay.hover_drop = action_map::drop_target(board, &geo.params, &d, mx, my)
                .filter(|&t| action_map::can_drop(board, &d, t));
            ctx.set_cursor_icon(if overlay.hover_drop.is_some() {
                CursorIcon::Grabbing
            } else {
                CursorIcon::NotAllowed
            });
        } else if hovered && self.input.hover_pile.is_some() && !self.anim.busy() {
            ctx.set_cursor_icon(CursorIcon::PointingHand);
        }
        overlay.reveal = self.input.reveal;
        overlay.flight = self.anim.flight(self.now);
        overlay.flip = self.anim.flip(self.now);
        overlay.pulse = self.anim.pulse(self.now);
        overlay.outline = self.dialogs.rules_hover.clone();

        let painter = ui.painter_at(rect);
        board_view::paint_board(
            &painter,
            &self.painter,
            &geo,
            &self.session.board,
            self.anim.display(),
            &overlay,
        );
    }

    /// The board while a win animation plays: no input, cards that have left are gone.
    fn paint_win(&mut self, ui: &mut egui::Ui, geo: &Geometry) {
        let ctx = ui.ctx().clone();
        let painter = ui.painter_at(geo.rect);
        let Some(w) = &mut self.win else { return };
        let disp = w.visible_display();
        board_view::paint_board(
            &painter,
            &self.painter,
            geo,
            &self.session.board,
            &disp,
            &Overlay::default(),
        );
        w.paint(&painter, &ctx, &self.painter);
    }

    /// Run the clicks held during an autoplay chain once it has finished, in order. Stops
    /// again if one of them starts another chain.
    fn replay_waiting(&mut self, geo: &Geometry) {
        while !self.anim.holds_input() && !self.input.waiting.is_empty() {
            let w = self.input.waiting.remove(0);
            match w {
                Waiting::Press(pos, at) => {
                    let (mx, my) = geo.px(pos);
                    // double clicks are judged by when the clicks were made
                    let now = std::mem::replace(&mut self.now, at);
                    self.left_press(geo, pos, mx, my);
                    self.now = now;
                }
                Waiting::Release(pos) => {
                    if let Some(d) = self.input.drag.take() {
                        let (mx, my) = geo.px(pos);
                        self.engine(|b| action_map::left_release(b, &geo.params, &d, mx, my));
                    }
                }
                Waiting::Secondary(pos) => {
                    let (mx, my) = geo.px(pos);
                    self.engine(|b| action_map::right_click(b, &geo.params, mx, my));
                }
            }
        }
    }

    fn left_press(&mut self, geo: &Geometry, pos: Pos2, mx: i32, my: i32) {
        self.anim.finish(&self.session.board);
        let dbl = self.input.last_click.is_some_and(|(t, p)| {
            self.now - t < DOUBLE_CLICK_SECS && p.distance(pos) < DOUBLE_CLICK_DIST
        });
        if dbl {
            self.input.last_click = None;
            self.input.drag = None;
            self.engine(|b| action_map::double_click(b, &geo.params, mx, my));
            return;
        }
        self.input.last_click = Some((self.now, pos));
        let press = self.engine(|b| action_map::left_press(b, &geo.params, mx, my));
        if let Press::Drag(d) = press {
            self.input.drag = Some(d);
        }
    }

    fn after_animation(&mut self, ctx: &egui::Context) {
        if self.pending_win && !self.anim.busy() {
            self.pending_win = false;
            self.begin_win(ctx);
        }
    }

    fn show_win_dialog(&mut self) {
        let b = &self.session.board;
        let info = self.win_held.take().unwrap_or(crate::dialogs::WinInfo {
            score: b.score(),
            time: b.playtime(),
            moves: b.moves(),
            report: None,
        });
        self.open_win_prompt(info);
    }

    /// Show the prompt, with a gold burst behind it for a record or a grand win.
    pub(crate) fn open_win_prompt(&mut self, info: crate::dialogs::WinInfo) {
        let shine = info
            .report
            .as_ref()
            .map(|r| (r.record(), r.grade() == WinGrade::Grand));
        self.gold = match shine {
            Some((record, grand)) if (record || grand) && !self.anims_off() => {
                let big = grand && self.session.settings.win_scale_show;
                let burst = GoldBurst::new(self.session.board.number(), big);
                Some((burst, self.now))
            }
            _ => None,
        };
        self.dialogs.win = Some(info);
    }

    fn anims_off(&self) -> bool {
        let a = &self.session.settings.animations;
        ![a.right_click, a.autoplay, a.undo, a.stock]
            .iter()
            .any(|s| s.enabled)
    }

    fn paint_gold(&mut self, ctx: &egui::Context) {
        if self.dialogs.win.is_none() {
            self.gold = None;
        }
        let Some((burst, began)) = &mut self.gold else {
            return;
        };
        // pictures show it half way
        let age = if self.shot.is_some() {
            0.8
        } else {
            (self.now - *began) as f32
        };
        if age > burst.length() {
            self.gold = None;
            return;
        }
        let ppp = ctx.pixels_per_point();
        let rect = self.board_rect;
        let painter = ctx
            .layer_painter(egui::LayerId::background())
            .with_clip_rect(rect);
        let env = win_anim::PaintEnv {
            ctx,
            cp: &self.painter,
            origin: rect.min,
            ppp,
        };
        burst.paint(
            &painter,
            &env,
            [rect.width() * ppp, rect.height() * ppp],
            age,
        );
        ctx.request_repaint();
    }

    /// Can a show be played from the prompt?
    pub(crate) fn can_replay(&self) -> bool {
        self.win_table.is_some()
    }

    /// The show that was played last.
    pub(crate) fn last_show(&self) -> Option<&'static win_anim::WinAnimInfo> {
        self.win_table
            .as_ref()
            .and_then(|(_, id)| *id)
            .and_then(win_anim::find)
    }

    /// Play a show from the win prompt; the prompt comes back when it is over.
    pub fn replay_win(&mut self, ctx: &egui::Context, id: &str) {
        let (Some(info), Some((table, _))) = (win_anim::find(id), self.win_table.clone()) else {
            return;
        };
        self.win_held = self.dialogs.win.take();
        self.gold = None;
        if self.start_win_runner(ctx, info, table) {
            if self.demo_live.is_some() {
                self.demo_live = Some(id.to_owned());
            }
            ctx.request_repaint();
        } else {
            self.dialogs.win = self.win_held.take();
        }
    }

    /// The game was won and the last move has finished: play the chosen win animation, or go
    /// straight to the prompt.
    fn begin_win(&mut self, ctx: &egui::Context) {
        let b = &self.session.board;
        // held back until the show is over
        self.win_held = Some(crate::dialogs::WinInfo {
            score: b.score(),
            time: b.playtime(),
            moves: b.moves(),
            report: self.session.last_win.clone(),
        });
        self.win_table = Some((self.anim.display().clone(), None));
        let info = if self.anims_off() || self.shot.is_some() {
            None
        } else {
            win_anim::choose(
                &self.session.settings.win_animation,
                self.session.board.number(),
            )
        };
        if let Some(info) = info
            && self.start_win_runner(ctx, info, self.anim.display().clone())
        {
            return;
        }
        self.show_win_dialog();
    }

    fn start_win_runner(
        &mut self,
        ctx: &egui::Context,
        info: &win_anim::WinAnimInfo,
        display: crate::display::Display,
    ) -> bool {
        if self.board_rect.width() < 50.0 || self.board_rect.height() < 50.0 {
            return false;
        }
        let ppp = ctx.pixels_per_point();
        let geo = self.geometry(self.board_rect, ppp);
        let mut options = win_anim::WinOptions::from_settings(&self.session.settings);
        let report = self.win_held.as_ref().and_then(|w| w.report.as_ref());
        if let Some(r) = report
            && self.session.settings.win_scale_show
        {
            options = options.graded(r.grade());
        }
        let runner = WinRunner::new(
            info,
            &display,
            &self.session.board,
            &geo,
            ctx,
            &self.painter,
            &mut self.win_bitmaps,
            self.session.board.number(),
            options,
        );
        self.win_table = Some((display, Some(info.id)));
        self.input.drag = None;
        self.input.reveal = None;
        self.win_started = self.now;
        self.win_last_now = self.now;
        let ok = runner.is_some();
        self.win = runner;
        ok
    }

    /// Advance the win animation; end it on request (any press, Esc), on a resize or when done.
    fn win_step(&mut self, ctx: &egui::Context) {
        if self.win.is_none() {
            self.win_demo_step(ctx);
            return;
        }
        if self.win.as_ref().is_some_and(|w| w.finished()) {
            // the filled screen stays behind the prompt until the prompt is gone
            if self.dialogs.win.is_none() {
                self.win = None;
            }
            return;
        }
        let dt = (self.now - self.win_last_now) as f32;
        self.win_last_now = self.now;
        let demo = self.demo_live.is_some();
        let skip = self.now - self.win_started > 0.25
            && ctx.input(|i| {
                if demo {
                    return i.key_pressed(egui::Key::Escape);
                }
                i.pointer.any_pressed()
                    || i.events.iter().any(|e| {
                        matches!(
                            e,
                            egui::Event::Key {
                                pressed: true,
                                repeat: false,
                                ..
                            }
                        )
                    })
            });
        let Some(w) = &mut self.win else { return };
        let resized = (self.board_rect.size() - w.board_size).abs().max_elem() > 0.5
            && self.board_rect.width() > 1.0;
        if resized
            && !skip
            && let Some(id) = self.demo_live.clone()
            && let Some(info) = win_anim::find(&id)
        {
            // a demo carries on at the new size from the same moment
            let at = w.time();
            let display = win_anim::demo_display(&self.session.board);
            if self.start_win_runner(ctx, info, display)
                && let Some(w) = &mut self.win
            {
                w.advance_to(at);
            }
            ctx.request_repaint();
            return;
        }
        if self.win_demo.is_none() && !self.demo_frozen {
            w.advance(dt);
        }
        if skip {
            // the key that skips the show must not press a button of the prompt as well
            ctx.input_mut(|i| {
                i.events
                    .retain(|e| !matches!(e, egui::Event::Key { pressed: true, .. }));
            });
        }
        if skip || resized {
            self.win = None;
            self.demo_live = None;
            self.show_win_dialog();
        } else if w.finished() {
            self.show_win_dialog();
        } else {
            ctx.request_repaint();
        }
    }

    /// `--win-demo`: a won-looking position (all cards on the foundations), simulated to a time.
    /// With `--screenshot` the animation is frozen there for the picture; without it the
    /// animation then plays live in the window from that time on.
    fn win_demo_step(&mut self, ctx: &egui::Context) {
        let Some((id, at)) = self.win_demo.clone() else {
            return;
        };
        if self.frames < 3 || self.board_rect.width() < 50.0 {
            return;
        }
        self.win_demo = None;
        let Some(info) = win_anim::find(&id) else {
            return;
        };
        let display = win_anim::demo_display(&self.session.board);
        if self.start_win_runner(ctx, info, display) {
            self.demo_frozen = self.shot.is_some();
            if self.shot.is_none() {
                self.demo_live = Some(id.clone());
            }
            if let Some(w) = &mut self.win {
                w.advance_to(at);
                if w.finished() {
                    self.show_win_dialog();
                }
            }
            ctx.request_repaint();
        }
    }

    // ---- screenshots -----------------------------------------------------------------------

    fn screenshot_step(&mut self, ctx: &egui::Context) {
        let Some(job) = &mut self.shot else { return };
        match job.state.load(Ordering::SeqCst) {
            0 if self.frames >= 6 && self.now >= 0.7 => {
                job.state.store(1, Ordering::SeqCst);
                job.requested_at_frame = self.frames;
                let state = job.state.clone();
                let path = job.path.clone();
                ctx.request_screenshot(move |img| {
                    if let Some(dir) = path.parent() {
                        let _ = std::fs::create_dir_all(dir);
                    }
                    let ok = image::save_buffer(
                        &path,
                        img.as_raw(),
                        img.width() as u32,
                        img.height() as u32,
                        image::ColorType::Rgba8,
                    )
                    .is_ok();
                    state.store(if ok { 2 } else { 3 }, Ordering::SeqCst);
                });
            }
            2 | 3 => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
            _ => {}
        }
        // Safety net if the picture never arrives. Time, not frames: without vsync (a sleeping
        // display) hundreds of frames pass before the 0.7 s the picture waits for.
        if self.now > 30.0 {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        ctx.request_repaint();
    }

    /// Exit status for the screenshot mode: false if no picture was written.
    pub fn screenshot_ok(&self) -> bool {
        self.shot
            .as_ref()
            .is_none_or(|j| j.state.load(Ordering::SeqCst) == 2)
    }
}

impl XmsolApp {
    /// One frame: menus, board, dialogs.
    pub fn update(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        self.now = ctx.input(|i| i.time);
        self.frames += 1;
        self.track_window(&ctx);
        self.update_clock(&ctx);
        self.update_title(&ctx);

        if self.anim.busy() {
            if self.anim.tick(self.now, &self.session.board) {
                ctx.request_repaint();
            } else {
                self.after_animation(&ctx);
            }
        } else {
            self.after_animation(&ctx);
        }
        let win_was_active = self.win.is_some();
        self.win_step(&ctx);

        if !self.dialogs.captures_keys()
            && !win_was_active
            && let Some(cmd) = self.shortcuts.poll(&ctx)
        {
            self.run(&ctx, cmd);
        }

        let action = self.bars(ui);
        if let Some(a) = action {
            self.apply_menu_action(&ctx, a);
        }

        egui::CentralPanel::default()
            .frame(Frame::NONE)
            .show(ui, |ui| self.board_ui(ui));

        self.paint_gold(&ctx);
        self.show_dialogs(&ctx);
        self.screenshot_step(&ctx);
    }

    /// Read access to the session (tests).
    pub fn session(&self) -> &Session {
        &self.session
    }

    pub fn session_mut(&mut self) -> &mut Session {
        &mut self.session
    }

    /// The board geometry used for the last frame's rect (tests convert pixels to points).
    pub fn board_geometry(&self, rect: egui::Rect, ppp: f32) -> Geometry {
        self.geometry(rect, ppp)
    }

    /// The rectangle the board occupied in the last frame.
    pub fn last_board_rect(&self) -> egui::Rect {
        self.board_rect
    }

    /// Does the display equal the engine state (no animation pending)?
    pub fn display_in_sync(&self) -> bool {
        self.anim.display().matches(&self.session.board)
    }

    /// Start a game as the menu does (logs an abandoned game, resets the display).
    pub fn play_game(&mut self, name: &str, seed: Option<u32>) {
        self.clear_input();
        self.dialogs.select = None;
        let name = name.to_owned();
        self.game_op(|s| {
            s.start_game(&name, seed);
        });
    }

    /// Run a menu / keyboard command.
    pub fn command(&mut self, ctx: &egui::Context, cmd: Command) {
        self.run(ctx, cmd);
    }

    /// Is the game list open (it is at the first start)?
    pub fn game_list_open(&self) -> bool {
        self.dialogs.select.is_some()
    }

    /// Is a win animation playing (or showing its last picture)?
    pub fn win_animation_active(&self) -> bool {
        self.win.is_some()
    }

    /// The id of the show that is playing.
    pub fn win_show(&self) -> Option<&'static str> {
        self.win.as_ref().map(WinRunner::id)
    }

    pub fn gold_burst_active(&self) -> bool {
        self.gold.is_some()
    }

    pub fn win_prompt_open(&self) -> bool {
        self.dialogs.win.is_some()
    }

    pub fn animating(&self) -> bool {
        self.anim.busy()
    }

    /// Save settings and the unfinished game (called when the window closes).
    pub fn shutdown(&mut self) {
        let s = &mut self.session.settings;
        s.shortcuts.retain(|k, _| Command::from_id(k).is_some());
        s.language = self.tr.language().to_owned();
        if let Some(g) = self.window {
            s.window.width = g.size.x.round().max(300.0) as u32;
            s.window.height = g.size.y.round().max(200.0) as u32;
            s.window.maximized = g.maximized;
            if let Some(p) = g.pos {
                s.window.x = Some(p.x.round() as i32);
                s.window.y = Some(p.y.round() as i32);
            }
        }
        self.session.save_at_exit();
    }
}

impl eframe::App for XmsolApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.update(ui);
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.shutdown();
    }
}

/// What the fitted board layout depends on (see `XmsolApp::geometry`).
#[derive(Clone, Debug, PartialEq)]
struct FitKey {
    game: Option<String>,
    seed: u32,
    size: [u32; 3],
    aspect: u32,
    mirror: [bool; 2],
    spacing: xmsol_store::CardSpacing,
}

/// Diagnostics: with the environment variable `XMSOL_TRACE` set to a file path, appends `line`
/// (timestamped) to that file. Used for window-size and GPU-surface problems.
pub fn trace(line: &str) {
    use std::io::Write;
    let Some(path) = std::env::var_os("XMSOL_TRACE") else {
        return;
    };
    let ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() % 100_000_000);
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
    {
        let _ = writeln!(f, "{ms:>9} {line}");
    }
}
