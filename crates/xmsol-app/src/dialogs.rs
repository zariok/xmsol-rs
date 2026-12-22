//! Dialogs and tool windows: select game, game number, player, rules, help, about, statistics,
//! options, win message. Minimal but complete; a later phase polishes them.

use std::path::PathBuf;

use egui::{Context, Ui, Window};
use xmsol_core::describe;
use xmsol_i18n::help::{self, HelpPage};
use xmsol_store::{STREAK_MIN, WinReport};

use crate::app::XmsolApp;
use crate::strings::Tr;
use crate::win_anim::WIN_ANIMATIONS;

pub struct WinInfo {
    pub score: i32,
    pub time: i32,
    pub moves: i32,
    /// What the win achieved (not for demos).
    pub report: Option<WinReport>,
}

pub struct NumberState {
    pub text: String,
    pub error: bool,
    pub focus: bool,
}

pub struct PlayerState {
    pub path: String,
    pub error: Option<String>,
}

#[derive(Default)]
pub struct HelpState {
    pub pages: Vec<HelpPage>,
    pub language: String,
    pub page: usize,
    pub cache: egui_commonmark::CommonMarkCache,
}

#[derive(Default)]
pub struct Dialogs {
    pub select: Option<crate::dlg_games::SelectState>,
    pub keys: Option<crate::dlg_options::KeysState>,
    pub toolbar: bool,
    pub number: Option<NumberState>,
    pub player: Option<PlayerState>,
    pub about: bool,
    pub rules: bool,
    pub help: bool,
    pub stats: bool,
    pub options: bool,
    pub win: Option<WinInfo>,
    pub help_state: HelpState,
    rules_view: Option<RulesView>,
    rules_md: egui_commonmark::CommonMarkCache,
    /// Piles of the Rules window section under the mouse, outlined on the board.
    pub rules_hover: Vec<usize>,
}

/// What the Rules window shows for one game in one language.
struct RulesView {
    game: String,
    language: String,
    /// Hand-written guide (Markdown), if the game has one.
    guide: Option<&'static str>,
    sections: Vec<crate::rules_guide::GuideSection>,
    /// The original program's compact rule summary.
    details: String,
}

/// A window opening in the middle of the main window.
pub fn centered<'a>(w: Window<'a>, ctx: &Context) -> Window<'a> {
    w.pivot(egui::Align2::CENTER_CENTER)
        .default_pos(ctx.content_rect().center())
}

impl Dialogs {
    /// Modal dialogs pause the game clock.
    pub fn pausing(&self) -> bool {
        self.select.is_some()
            || self.number.is_some()
            || self.player.is_some()
            || self.stats
            || self.options
            || self.keys.is_some()
            || self.toolbar
            || self.about
    }

    /// Dialogs with text input: keyboard shortcuts must not fire while they are open.
    pub fn captures_keys(&self) -> bool {
        self.select.is_some()
            || self.number.is_some()
            || self.player.is_some()
            || self.keys.is_some()
    }
}

/// Rules text for the UI: the engine's text with `\n` line ends and the original's rank-10 glitch
/// (the C++ prints U+3031 for "10") repaired.
pub fn rules_text(def: &xmsol_core::rules::GameDef, tr: &Tr) -> String {
    describe::generate_rules(def, &|id, default| tr.id_or(id, default))
        .replace("\r\n", "\n")
        .replace('\u{3031}', "10")
}

fn clean_label(s: &str) -> String {
    s.replace('&', "").trim_end_matches('.').trim().to_owned()
}

fn strip_dots(s: String) -> String {
    s.trim_end_matches('.').trim_end().to_owned()
}

impl XmsolApp {
    pub(crate) fn open_new_number(&mut self) {
        self.dialogs.number = Some(NumberState {
            text: self.session.board.number().to_string(),
            error: false,
            focus: true,
        });
    }

    pub(crate) fn open_player(&mut self) {
        let path = self
            .session
            .profile
            .path()
            .map(|p| p.display().to_string())
            .unwrap_or_default();
        self.dialogs.player = Some(PlayerState { path, error: None });
    }

    pub(crate) fn show_dialogs(&mut self, ctx: &Context) {
        self.close_on_escape(ctx);
        self.dlg_select(ctx);
        self.dlg_number(ctx);
        self.dlg_player(ctx);
        self.dlg_rules(ctx);
        self.dlg_help(ctx);
        self.dlg_about(ctx);
        self.dlg_stats(ctx);
        self.dlg_options(ctx);
        self.dlg_keys(ctx);
        self.dlg_toolbar(ctx);
        self.dlg_win(ctx);
        self.dlg_notices(ctx);
    }

    fn dlg_number(&mut self, ctx: &Context) {
        let Some(mut st) = self.dialogs.number.take() else {
            return;
        };
        let mut open = true;
        let mut cancel = false;
        let mut start: Option<u32> = None;
        let tr = &self.tr;
        Window::new(tr.id(22))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.label(tr.id(536));
                let edit = ui.text_edit_singleline(&mut st.text);
                if st.focus {
                    edit.request_focus();
                    st.focus = false;
                }
                if st.error {
                    ui.colored_label(ui.visuals().error_fg_color, tr.id(536));
                }
                ui.horizontal(|ui| {
                    let enter = edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    if ui.button(tr.id(1)).clicked() || enter {
                        match st.text.trim().parse::<u32>() {
                            Ok(n) if n != 0 => start = Some(n),
                            _ => st.error = true,
                        }
                    }
                    if ui.button(tr.id(2)).clicked() {
                        cancel = true;
                    }
                });
            });
        if let Some(n) = start {
            self.input.drag = None;
            self.game_op(|s| {
                s.new_game_number(n);
            });
        } else if open && !cancel {
            self.dialogs.number = Some(st);
        }
    }

    fn dlg_player(&mut self, ctx: &Context) {
        let Some(mut st) = self.dialogs.player.take() else {
            return;
        };
        let mut open = true;
        let mut cancel = false;
        let mut switch: Option<PathBuf> = None;
        let mut enter = false;
        let tr = &self.tr;
        let current = self
            .session
            .profile
            .path()
            .map(|p| p.display().to_string())
            .unwrap_or_default();
        centered(Window::new(strip_dots(tr.id(207))), ctx)
            .open(&mut open)
            .collapsible(false)
            .default_width(460.0)
            .show(ctx, |ui| {
                ui.label(format!(
                    "{}: {}",
                    tr.s("app-current-profile", "Current profile"),
                    current
                ));
                ui.add_space(6.0);
                ui.label(tr.s(
                    "app-profile-file",
                    "Profile file (new files are created):",
                ));
                ui.horizontal(|ui| {
                    let edit =
                        ui.add(egui::TextEdit::singleline(&mut st.path).desired_width(300.0));
                    enter = edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    if ui.button(tr.s("app-browse", "Browse...")).clicked()
                        && let Some(p) = rfd::FileDialog::new()
                            .add_filter("Player", &["json", "xol"])
                            .add_filter("All files", &["*"])
                            .pick_file()
                    {
                        st.path = p.display().to_string();
                    }
                });
                ui.weak(tr.s(
                    "app-xol-hint",
                    "A legacy .xol file of the original program is converted to a .json profile next to it.",
                ));
                if let Some(e) = &st.error {
                    ui.colored_label(ui.visuals().error_fg_color, e);
                }
                ui.horizontal(|ui| {
                    if (ui
                        .add_enabled(!st.path.trim().is_empty(), egui::Button::new(tr.id(1)))
                        .clicked()
                        || enter)
                        && !st.path.trim().is_empty()
                    {
                        switch = Some(PathBuf::from(st.path.trim()));
                    }
                    if ui.button(tr.id(2)).clicked() {
                        cancel = true;
                    }
                });
            });
        if let Some(path) = switch {
            match self.session.switch_player(&path) {
                Ok(()) => open = false,
                Err(e) => st.error = Some(e),
            }
        }
        if open && !cancel {
            self.dialogs.player = Some(st);
        }
    }

    fn dlg_rules(&mut self, ctx: &Context) {
        let before = std::mem::take(&mut self.dialogs.rules_hover);
        if !self.dialogs.rules {
            if !before.is_empty() {
                ctx.request_repaint();
            }
            return;
        }
        let mut open = true;
        let Some(def) = self.session.current_def() else {
            self.dialogs.rules = false;
            return;
        };
        let lang = self.tr.language().to_owned();
        let stale = self
            .dialogs
            .rules_view
            .as_ref()
            .is_none_or(|v| v.game != def.name || v.language != lang);
        if stale {
            self.dialogs.rules_view = Some(RulesView {
                game: def.name.clone(),
                guide: xmsol_i18n::games::game_guide(&lang, &def.name),
                sections: crate::rules_guide::guide_sections(def, &self.tr),
                details: rules_text(def, &self.tr),
                language: lang,
            });
        }
        let tr = &self.tr;
        let d = &mut self.dialogs;
        let Some(v) = &d.rules_view else { return };
        let mut hover: Vec<usize> = vec![];
        // at the right, so the piles it points at stay in sight
        let area = ctx.content_rect();
        Window::new(tr.id(21))
            .pivot(egui::Align2::RIGHT_CENTER)
            .default_pos(area.right_center() - egui::vec2(16.0, 0.0))
            .default_height(560.0_f32.min(area.height() - 80.0))
            .default_width(440.0)
            .open(&mut open)
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.heading(&v.game);
                        if let Some(md) = v.guide {
                            egui_commonmark::CommonMarkViewer::new().show(ui, &mut d.rules_md, md);
                            ui.add_space(6.0);
                            ui.separator();
                            ui.label(
                                egui::RichText::new(
                                    tr.guide("guide-heading-rules", &Default::default()),
                                )
                                .strong()
                                .size(17.0),
                            );
                        }
                        ui.label(
                            egui::RichText::new(tr.guide("guide-hover-hint", &Default::default()))
                                .weak()
                                .small(),
                        );
                        for sec in &v.sections {
                            ui.add_space(4.0);
                            let bg = ui.painter().add(egui::Shape::Noop);
                            let r = ui
                                .scope(|ui| {
                                    ui.set_min_width(ui.available_width());
                                    ui.label(egui::RichText::new(&sec.title).strong());
                                    for l in &sec.lines {
                                        ui.horizontal_top(|ui| {
                                            ui.label("•");
                                            ui.add(egui::Label::new(l).wrap());
                                        });
                                    }
                                })
                                .response;
                            if !sec.piles.is_empty() && ui.rect_contains_pointer(r.rect) {
                                hover = sec.piles.clone();
                                let fill = ui.visuals().selection.bg_fill.gamma_multiply(0.35);
                                ui.painter().set(
                                    bg,
                                    egui::Shape::rect_filled(r.rect.expand(3.0), 4.0, fill),
                                );
                            }
                        }
                        ui.add_space(8.0);
                        egui::CollapsingHeader::new(
                            tr.guide("guide-heading-details", &Default::default()),
                        )
                        .default_open(false)
                        .show(ui, |ui| {
                            ui.add(
                                egui::Label::new(egui::RichText::new(&v.details).monospace())
                                    .wrap(),
                            );
                        });
                    });
            });
        if hover != before {
            ctx.request_repaint();
        }
        self.dialogs.rules_hover = hover;
        self.dialogs.rules = open;
    }

    fn dlg_help(&mut self, ctx: &Context) {
        if !self.dialogs.help {
            return;
        }
        let lang = self.tr.language().to_owned();
        let hs = &mut self.dialogs.help_state;
        if hs.pages.is_empty() || hs.language != lang {
            hs.pages = help::bundled(&lang);
            hs.language = lang;
            hs.page = hs.page.min(hs.pages.len().saturating_sub(1));
        }
        let mut open = true;
        let title = strip_dots(self.tr.id(215));
        centered(Window::new(title), ctx)
            .open(&mut open)
            .default_size([760.0, 520.0])
            .show(ctx, |ui| {
                ui.horizontal_top(|ui| {
                    ui.vertical(|ui| {
                        ui.set_width(170.0);
                        let mut group: Option<String> = None;
                        for (i, p) in hs.pages.iter().enumerate() {
                            if p.info.group != group {
                                group = p.info.group.clone();
                                if let Some(g) = &group {
                                    ui.add_space(4.0);
                                    ui.strong(g);
                                }
                            }
                            if ui.selectable_label(hs.page == i, &p.info.title).clicked() {
                                hs.page = i;
                            }
                        }
                    });
                    ui.separator();
                    egui::ScrollArea::vertical()
                        .id_salt("help-page")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            if let Some(p) = hs.pages.get(hs.page) {
                                egui_commonmark::CommonMarkViewer::new().show(
                                    ui,
                                    &mut hs.cache,
                                    &p.markdown,
                                );
                            }
                        });
                });
            });
        self.dialogs.help = open;
    }

    fn dlg_about(&mut self, ctx: &Context) {
        if !self.dialogs.about {
            return;
        }
        let mut open = true;
        let tr = &self.tr;
        Window::new(tr.id(11))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                use crate::about as a;
                ui.vertical_centered(|ui| {
                    ui.heading(a::APP_NAME);
                    ui.label(format!("{} {}", tr.id(511), env!("CARGO_PKG_VERSION")));
                    ui.label(a::COPYRIGHT);
                    ui.add_space(4.0);
                    ui.label(format!("{} {}", tr.id(524), self.session.games.len()));
                    ui.weak(format!(
                        "{} {}",
                        tr.s("app-license", "Licence:"),
                        a::LICENSE
                    ));
                    ui.add_space(8.0);
                    ui.separator();
                    ui.add_space(4.0);
                    ui.label(egui::RichText::new(tr.s("app-based-on", "Based on:")).strong());
                    ui.label(a::BASED_ON_NAME);
                    ui.label(a::BASED_ON_COPYRIGHT);
                    ui.hyperlink(a::BASED_ON_URL);
                    ui.hyperlink(a::BASED_ON_SITE);
                });
            });
        self.dialogs.about = open;
    }

    fn dlg_win(&mut self, ctx: &Context) {
        let Some(w) = &self.dialogs.win else { return };
        let (score, time, moves) = (w.score, w.time, w.moves);
        let lines = w
            .report
            .as_ref()
            .map_or_else(Vec::new, |r| achievements(&self.tr, r));
        let mut play = None;
        let last = self.last_show();
        let can_replay = self.can_replay();
        let mut close = false;
        let mut new_game = false;
        let mut select = false;
        let tr = &self.tr;
        let enter = ctx.input(|i| i.key_pressed(egui::Key::Enter));
        Window::new(tr.s("app-congrats", "Congratulations!"))
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui| {
                ui.vertical_centered(|ui| {
                    ui.heading(tr.s("app-you-won", "You won!"));
                    ui.label(format!("{}: {}", tr.id(681), score));
                    ui.label(format!("{} {}:{:02}", tr.id(680), time / 60, time % 60));
                    ui.label(format!("{}: {}", tr.id(683), moves));
                    if !lines.is_empty() {
                        ui.add_space(6.0);
                        let gold = if ui.visuals().dark_mode {
                            egui::Color32::from_rgb(255, 205, 95)
                        } else {
                            egui::Color32::from_rgb(150, 95, 0)
                        };
                        for l in &lines {
                            ui.label(egui::RichText::new(format!("★ {l}")).color(gold).strong());
                        }
                    }
                    ui.add_space(4.0);
                    ui.label(tr.s("app-deal-again", "Deal again?"));
                });
                ui.add_space(4.0);
                let (deal, other) = (clean_label(&tr.id(202)), clean_label(&tr.id(203)));
                ui.horizontal(|ui| {
                    // the two in the middle of the row
                    let space = ui.spacing();
                    let (pad, gap) = (space.button_padding.x, space.item_spacing.x);
                    let font = egui::TextStyle::Button.resolve(ui.style());
                    let wide = |text: &str| {
                        let color = egui::Color32::WHITE;
                        let text = ui
                            .painter()
                            .layout_no_wrap(text.into(), font.clone(), color);
                        text.size().x + 2.0 * pad
                    };
                    let row = wide(&deal) + gap + wide(&other);
                    ui.add_space(((ui.available_width() - row) / 2.0).max(0.0));
                    let b = ui.button(deal);
                    // Tab may move on to the other buttons
                    if ui.memory(|m| m.focused().is_none()) {
                        b.request_focus();
                    }
                    if b.clicked() || (enter && b.has_focus()) {
                        new_game = true;
                    }
                    if ui.button(other).clicked() {
                        select = true;
                    }
                });
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    if can_replay {
                        if let Some(a) = last
                            && ui.button(tr.s("app-win-again", "Watch again")).clicked()
                        {
                            play = Some(a.id);
                        }
                        ui.menu_button(tr.s("app-win-another", "Play another"), |ui| {
                            for a in WIN_ANIMATIONS {
                                if ui.button(tr.s(a.name_key, a.name)).clicked() {
                                    play = Some(a.id);
                                    ui.close();
                                }
                            }
                        });
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button(tr.s("app-close", "Close")).clicked() {
                            close = true;
                        }
                    });
                });
            });
        if let Some(id) = play {
            self.replay_win(ctx, id);
        } else if new_game {
            self.dialogs.win = None;
            self.run(ctx, crate::commands::Command::NewGame);
        } else if select {
            self.dialogs.win = None;
            self.open_select_game();
        } else if close {
            self.dialogs.win = None;
        }
    }

    /// Problems found while loading files, shown once.
    fn dlg_notices(&mut self, ctx: &Context) {
        if self.session.warnings.is_empty() || self.shot.is_some() {
            return;
        }
        let mut dismiss = false;
        let warnings = self.session.warnings.clone();
        Window::new(self.tr.s("app-notice", "Notice"))
            .collapsible(false)
            .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
            .show(ctx, |ui: &mut Ui| {
                for w in &warnings {
                    ui.label(w);
                }
                if ui.button(self.tr.id(1)).clicked() {
                    dismiss = true;
                }
            });
        if dismiss {
            self.session.warnings.clear();
        }
    }
}

/// The lines of the win prompt that say what the win achieved.
pub fn achievements(tr: &Tr, r: &WinReport) -> Vec<String> {
    let mut out = Vec::new();
    let was = tr.s("app-win-was", "was");
    if r.first {
        out.push(tr.s("app-win-first", "First win of this game"));
    }
    if let Some(t) = r.best_time {
        let s = tr.s("app-win-best-time", "New best time");
        out.push(format!("{s} ({was} {}:{:02})", t / 60, t % 60));
    }
    if let Some(m) = r.best_moves {
        let s = tr.s("app-win-best-moves", "Fewest moves so far");
        out.push(format!("{s} ({was} {m})"));
    }
    if let Some(p) = r.best_score {
        let s = tr.s("app-win-best-score", "New best score");
        out.push(format!("{s} ({was} {p})"));
    }
    if r.streak >= STREAK_MIN {
        let s = tr.s("app-win-streak", "wins in a row");
        let best = if r.best_streak {
            tr.s("app-win-streak-best", ", your longest streak")
        } else {
            String::new()
        };
        out.push(format!("{} {s}{best}", r.streak));
    }
    if r.no_undo {
        out.push(tr.s("app-win-no-undo", "Won without undo"));
    }
    out
}

/// `YYYY-MM-DD HH:MM` (UTC) of a unix time; empty for 0.
pub fn format_date(unix: i64) -> String {
    if unix <= 0 {
        return String::new();
    }
    let days = unix.div_euclid(86_400);
    let secs = unix.rem_euclid(86_400);
    // civil-from-days (Howard Hinnant)
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!(
        "{y:04}-{m:02}-{d:02} {:02}:{:02}",
        secs / 3600,
        secs % 3600 / 60
    )
}

impl XmsolApp {
    /// Open a dialog by name (command line `--dialog`, for screenshots).
    pub(crate) fn open_dialog_named(&mut self, name: &str) {
        match name {
            "select" => self.open_select_game(),
            "number" => self.open_new_number(),
            "player" => self.open_player(),
            "rules" => self.dialogs.rules = true,
            "help" => self.dialogs.help = true,
            "about" => self.dialogs.about = true,
            "stats" => self.dialogs.stats = true,
            "options" => self.dialogs.options = true,
            "keys" => self.open_keys(),
            "toolbar" => self.dialogs.toolbar = true,
            "win" => {
                let b = &self.session.board;
                let info = WinInfo {
                    score: b.score().max(1234),
                    time: 312,
                    moves: 97,
                    report: Some(WinReport {
                        best_time: Some(347),
                        streak: 5,
                        best_streak: true,
                        no_undo: true,
                        total_wins: 5,
                        ..WinReport::default()
                    }),
                };
                self.open_win_prompt(info);
            }
            _ => {}
        }
    }

    /// Esc closes the topmost dialog (one per key press).
    fn close_on_escape(&mut self, ctx: &Context) {
        if self
            .dialogs
            .keys
            .as_ref()
            .is_some_and(|k| k.capturing.is_some())
        {
            return; // Esc cancels the capture instead
        }
        if !ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
            return;
        }
        let d = &mut self.dialogs;
        if d.win.is_some() {
            d.win = None;
        } else if d.select.is_some() {
            d.select = None;
        } else if d.number.is_some() {
            d.number = None;
        } else if d.player.is_some() {
            d.player = None;
        } else if d.keys.is_some() {
            d.keys = None;
        } else if d.toolbar {
            d.toolbar = false;
        } else if d.options {
            d.options = false;
        } else if d.stats {
            d.stats = false;
        } else if d.about {
            d.about = false;
        } else if d.rules {
            d.rules = false;
        } else if d.help {
            d.help = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn achievements_are_listed() {
        let tr = Tr::new("en");
        assert!(achievements(&tr, &WinReport::default()).is_empty());
        let r = WinReport {
            best_time: Some(125),
            streak: 4,
            no_undo: true,
            ..WinReport::default()
        };
        assert_eq!(
            achievements(&tr, &r),
            [
                "New best time (was 2:05)",
                "4 wins in a row",
                "Won without undo"
            ]
        );
    }

    #[test]
    fn dates_are_formatted() {
        assert_eq!(format_date(0), "");
        assert_eq!(format_date(86_400 * 365), "1971-01-01 00:00");
        assert_eq!(format_date(1_700_000_000), "2023-11-14 22:13");
        assert_eq!(
            format_date(951_782_400 + 3600 * 13 + 60 * 5),
            "2000-02-29 13:05"
        );
    }
}
