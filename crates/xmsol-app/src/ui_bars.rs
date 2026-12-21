//! Menu bar, toolbar and status bar.

use egui::{Button, Ui};

use crate::app::XmsolApp;
use crate::commands::Command;
use crate::session::ThemeMode;
use crate::theme::ItemKind;

pub(crate) enum MenuAction {
    Cmd(Command),
    Language(String),
    Theme(String),
    Mode(ThemeMode),
    Item(ItemKind, String),
}

impl XmsolApp {
    pub(crate) fn bars(&mut self, ui: &mut Ui) -> Option<MenuAction> {
        let mut action = None;
        egui::Panel::top("menubar").show(ui, |ui| {
            egui::MenuBar::new().ui(ui, |ui| self.menus(ui, &mut action));
        });
        if self.session.settings.show_toolbar {
            egui::Panel::top("toolbar").show(ui, |ui| self.toolbar(ui, &mut action));
        }
        if self.session.settings.show_statusbar {
            egui::Panel::bottom("statusbar").show(ui, |ui| self.status_bar(ui));
        }
        action
    }

    pub(crate) fn apply_menu_action(&mut self, ctx: &egui::Context, a: MenuAction) {
        match a {
            MenuAction::Cmd(c) => self.run(ctx, c),
            MenuAction::Language(code) => {
                self.tr.set_language(&code);
                self.session.settings.language = code;
            }
            MenuAction::Theme(id) => self.set_theme(ctx, &id),
            MenuAction::Mode(m) => self.set_theme_mode(ctx, m),
            MenuAction::Item(kind, id) => self.set_item(ctx, kind, id),
        }
    }

    fn cmd_item(
        &self,
        ui: &mut Ui,
        cmd: Command,
        text: String,
        enabled: bool,
        out: &mut Option<MenuAction>,
    ) {
        let mut b = Button::new(text);
        if let Some(sc) = self.shortcuts.get(cmd) {
            b = b.shortcut_text(ui.ctx().format_shortcut(&sc));
        }
        if ui.add_enabled(enabled, b).clicked() {
            *out = Some(MenuAction::Cmd(cmd));
            ui.close();
        }
    }

    fn check_item(
        &self,
        ui: &mut Ui,
        cmd: Command,
        text: String,
        checked: bool,
        out: &mut Option<MenuAction>,
    ) {
        let mark = if checked { "\u{2714} " } else { "     " };
        let mut b = Button::new(format!("{mark}{text}"));
        if let Some(sc) = self.shortcuts.get(cmd) {
            b = b.shortcut_text(ui.ctx().format_shortcut(&sc));
        }
        if ui.add(b).clicked() {
            *out = Some(MenuAction::Cmd(cmd));
            ui.close();
        }
    }

    fn items_menu(
        &self,
        ui: &mut Ui,
        title: String,
        kind: ItemKind,
        next: Command,
        prev: Command,
        out: &mut Option<MenuAction>,
    ) {
        ui.menu_button(title, |ui| {
            self.cmd_item(ui, next, self.tr.id(222), true, out);
            self.cmd_item(ui, prev, self.tr.id(223), true, out);
            ui.separator();
            let current = self
                .lib
                .effective_item_id(kind, &self.selection)
                .unwrap_or_default();
            egui::ScrollArea::vertical()
                .max_height(360.0)
                .show(ui, |ui| {
                    for item in self.lib.items(kind) {
                        if ui
                            .selectable_label(item.id == current, &item.label)
                            .clicked()
                        {
                            *out = Some(MenuAction::Item(kind, item.id.clone()));
                            ui.close();
                        }
                    }
                });
        });
    }

    fn menus(&self, ui: &mut Ui, out: &mut Option<MenuAction>) {
        let s = &self.session.settings;
        let has_game = self.session.board.game().is_some();
        let b = &self.session.board;
        let t = |id| self.tr.id(id);
        ui.menu_button(t(400), |ui| {
            self.cmd_item(ui, Command::SelectGame, t(203), true, out);
            self.cmd_item(ui, Command::NewGame, t(202), has_game, out);
            self.cmd_item(ui, Command::NewGameNumber, t(226), has_game, out);
            self.cmd_item(ui, Command::RandomGame, t(227), true, out);
            ui.separator();
            self.cmd_item(ui, Command::ChangePlayer, t(207), true, out);
            self.cmd_item(ui, Command::Statistics, t(228), true, out);
            ui.separator();
            ui.menu_button(t(407), |ui| {
                let cur = self.tr.language().to_owned();
                for l in self.tr.languages() {
                    if ui.selectable_label(l.code == cur, &l.native_name).clicked() {
                        *out = Some(MenuAction::Language(l.code.clone()));
                        ui.close();
                    }
                }
            });
            self.cmd_item(ui, Command::Options, t(206), true, out);
            ui.separator();
            self.cmd_item(ui, Command::Exit, t(201), true, out);
        });
        ui.menu_button(t(401), |ui| {
            self.cmd_item(ui, Command::Undo, t(209), b.can_undo(), out);
            self.cmd_item(ui, Command::Redo, t(210), b.can_redo(), out);
            self.cmd_item(ui, Command::UndoAll, t(211), b.can_undo(), out);
            self.cmd_item(ui, Command::RedoAll, t(212), b.can_redo(), out);
            self.cmd_item(
                ui,
                Command::FastForward,
                t(232),
                has_game && !b.is_finished(),
                out,
            );
        });
        ui.menu_button(t(406), |ui| {
            self.check_item(ui, Command::MirrorLr, t(213), s.mirror_x, out);
            self.check_item(ui, Command::MirrorUd, t(214), s.mirror_y, out);
            ui.separator();
            self.cmd_item(ui, Command::Spread, t(218), true, out);
            self.cmd_item(
                ui,
                Command::Tighten,
                t(219),
                s.spacing.dx > 0 && s.spacing.dy > 0,
                out,
            );
            ui.separator();
            self.check_item(ui, Command::ToggleToolbar, t(221), s.show_toolbar, out);
            self.check_item(ui, Command::ToggleStatusBar, t(231), s.show_statusbar, out);
            self.cmd_item(ui, Command::Refresh, t(220), true, out);
        });
        ui.menu_button(self.tr.s("app-theme", "Theme"), |ui| {
            for th in self.lib.themes().iter().filter(|t| !t.parts_only) {
                if ui
                    .selectable_label(th.id == self.selection.theme, &th.name)
                    .clicked()
                {
                    *out = Some(MenuAction::Theme(th.id.clone()));
                    ui.close();
                }
            }
            ui.separator();
            let mode = self.session.theme_mode();
            for (m, key, default) in [
                (ThemeMode::Theme, "app-mode-theme", "Theme default"),
                (ThemeMode::System, "app-mode-system", "System"),
                (ThemeMode::Light, "app-mode-light", "Light"),
                (ThemeMode::Dark, "app-mode-dark", "Dark"),
            ] {
                if ui
                    .selectable_label(mode == m, self.tr.s(key, default))
                    .clicked()
                {
                    *out = Some(MenuAction::Mode(m));
                    ui.close();
                }
            }
        });
        self.items_menu(
            ui,
            t(402),
            ItemKind::Faces,
            Command::NextFaces,
            Command::PrevFaces,
            out,
        );
        self.items_menu(
            ui,
            t(403),
            ItemKind::Back,
            Command::NextBack,
            Command::PrevBack,
            out,
        );
        self.items_menu(
            ui,
            t(408),
            ItemKind::Cell,
            Command::NextCell,
            Command::PrevCell,
            out,
        );
        self.items_menu(
            ui,
            t(404),
            ItemKind::Background,
            Command::NextBackground,
            Command::PrevBackground,
            out,
        );
        ui.menu_button(t(405), |ui| {
            self.cmd_item(ui, Command::Help, t(215), true, out);
            self.cmd_item(ui, Command::Rules, t(216), has_game, out);
            self.cmd_item(ui, Command::About, t(217), true, out);
        });
    }

    fn command_enabled(&self, cmd: Command) -> bool {
        let b = &self.session.board;
        let has_game = b.game().is_some();
        match cmd {
            Command::NewGame | Command::NewGameNumber | Command::Rules | Command::ReloadGame => {
                has_game
            }
            Command::Undo | Command::UndoAll => b.can_undo(),
            Command::Redo | Command::RedoAll => b.can_redo(),
            Command::FastForward => has_game && !b.is_finished(),
            _ => true,
        }
    }

    fn toolbar(&self, ui: &mut Ui, out: &mut Option<MenuAction>) {
        let items = self.toolbar_items();
        ui.horizontal_wrapped(|ui| {
            for id in &items {
                if id == crate::commands::TOOLBAR_SEPARATOR {
                    ui.separator();
                    continue;
                }
                let Some(cmd) = Command::from_id(id) else {
                    continue;
                };
                let text = cmd.label(&self.tr);
                let r = ui
                    .add_enabled(
                        self.command_enabled(cmd),
                        Button::new(format!("{} {}", cmd.icon(), text)),
                    )
                    .on_hover_text(text);
                if r.clicked() {
                    *out = Some(MenuAction::Cmd(cmd));
                }
            }
        });
    }

    fn status_bar(&self, ui: &mut Ui) {
        let b = &self.session.board;
        let tr = &self.tr;
        ui.horizontal(|ui| {
            if b.game().is_none() {
                return;
            }
            let secs = b.playtime();
            ui.label(format!("{} {}:{:02}", tr.id(680), secs / 60, secs % 60));
            ui.separator();
            ui.label(format!("{}: {}", tr.id(681), b.score()));
            ui.separator();
            if b.done_percent() >= 0 {
                ui.label(format!(
                    "{}:{}  ({}%)",
                    tr.id(682),
                    b.done_cards(),
                    b.done_percent()
                ));
                ui.separator();
            }
            ui.label(format!("{}: {}", tr.id(683), b.moves()));
            ui.separator();
            match self.input.hover_pile {
                Some(i) if i < b.cells().len() => {
                    ui.label(format!("{}: {}", tr.id(685), b.cell(i).len()))
                }
                _ => ui.label(format!("{}:", tr.id(685))),
            };
            ui.separator();
            if b.number() != 0 {
                ui.label(format!("{}: {}", tr.id(684), b.number()));
                ui.separator();
            }
            let player = self
                .session
                .profile
                .path()
                .and_then(|p| p.file_stem())
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default();
            ui.label(player);
        });
    }
}
