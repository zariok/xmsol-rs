//! Options, keyboard shortcut editor and toolbar customisation.

use egui::{Context, Event, Key, KeyboardShortcut, RichText, Window};
use xmsol_store::{Animations, CardSpacing, ScoreWeights};

use crate::app::XmsolApp;
use crate::commands::{
    Command, DEFAULT_TOOLBAR, Shortcuts, TOOLBAR_SEPARATOR, format_shortcut, parse_shortcut,
};
use crate::dialogs::centered;
use crate::session::ThemeMode;
use crate::win_anim;

/// State of the shortcut editor.
#[derive(Default)]
pub struct KeysState {
    /// The command whose new key is being captured.
    pub capturing: Option<Command>,
    /// A captured key that another command uses: (command, shortcut text, current owner).
    pub conflict: Option<(Command, String, Command)>,
}

fn clean(s: String) -> String {
    s.replace('&', "").trim_end_matches('.').trim().to_owned()
}

impl XmsolApp {
    pub(crate) fn open_keys(&mut self) {
        self.dialogs.keys = Some(KeysState::default());
    }

    // ---- options ---------------------------------------------------------------------------

    pub(crate) fn dlg_options(&mut self, ctx: &Context) {
        if !self.dialogs.options {
            return;
        }
        let mut open = true;
        let mut mode = None;
        let mut language = None;
        let mut keys = false;
        let mut toolbar = false;
        let tr = &self.tr;
        let current_mode = self.session.theme_mode();
        let current_lang = tr.language().to_owned();
        let langs = tr.languages();
        let unlocks = self.session.unlocks();
        let s = &mut self.session.settings;
        let mut changed = false;
        centered(Window::new(clean(tr.id(20))), ctx)
            .open(&mut open)
            .default_size([460.0, 680.0])
            .min_size([360.0, 300.0])
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.heading(tr.s("app-opt-general", "General"));
                        changed |= ui.checkbox(&mut s.autoplay, tr.id(514)).changed();
                        ui.horizontal(|ui| {
                            ui.label(clean(tr.id(407)));
                            egui::ComboBox::from_id_salt("opt-lang")
                                .selected_text(
                                    langs
                                        .iter()
                                        .find(|l| l.code == current_lang)
                                        .map_or(current_lang.clone(), |l| l.native_name.clone()),
                                )
                                .show_ui(ui, |ui| {
                                    for l in &langs {
                                        if ui
                                            .selectable_label(
                                                l.code == current_lang,
                                                &l.native_name,
                                            )
                                            .clicked()
                                        {
                                            language = Some(l.code.clone());
                                        }
                                    }
                                });
                        });
                        ui.horizontal(|ui| {
                            if ui.button(format!("{}...", tr.id(19))).clicked() {
                                keys = true;
                            }
                            if ui
                                .button(tr.s("app-customize-toolbar", "Customize toolbar..."))
                                .clicked()
                            {
                                toolbar = true;
                            }
                        });

                        ui.separator();
                        ui.heading(tr.id(15));
                        ui.horizontal(|ui| {
                            ui.label(tr.s("app-opt-colors", "Colors:"));
                            for (m, key, default) in [
                                (ThemeMode::Theme, "app-mode-theme", "Theme default"),
                                (ThemeMode::System, "app-mode-system", "System"),
                                (ThemeMode::Light, "app-mode-light", "Light"),
                                (ThemeMode::Dark, "app-mode-dark", "Dark"),
                            ] {
                                if ui.radio(current_mode == m, tr.s(key, default)).clicked() {
                                    mode = Some(m);
                                }
                            }
                        });
                        ui.checkbox(&mut s.show_toolbar, clean(tr.id(221)));
                        ui.checkbox(&mut s.show_statusbar, clean(tr.id(231)));
                        ui.horizontal(|ui| {
                            ui.checkbox(&mut s.mirror_x, clean(tr.id(213)));
                            ui.checkbox(&mut s.mirror_y, clean(tr.id(214)));
                        });
                        ui.add_space(4.0);
                        ui.label(tr.id(519));
                        let sp = &mut s.spacing;
                        egui::Grid::new("opt-spacing").show(ui, |ui| {
                            ui.label("");
                            ui.label(tr.id(522));
                            ui.label(tr.id(523));
                            ui.end_row();
                            ui.label(tr.id(521));
                            ui.add(egui::DragValue::new(&mut sp.dx).range(0..=100));
                            ui.add(egui::DragValue::new(&mut sp.hidden_dx).range(0..=100));
                            ui.end_row();
                            ui.label(tr.id(520));
                            ui.add(egui::DragValue::new(&mut sp.dy).range(0..=100));
                            ui.add(egui::DragValue::new(&mut sp.hidden_dy).range(0..=100));
                            ui.end_row();
                        });
                        if ui.button(tr.s("app-reset", "Reset")).clicked() {
                            *sp = CardSpacing::default();
                        }

                        ui.separator();
                        ui.heading(tr.id(14));
                        let a = &mut s.animations;
                        for (id, set) in [
                            (530, &mut a.autoplay),
                            (531, &mut a.undo),
                            (532, &mut a.right_click),
                            (533, &mut a.stock),
                        ] {
                            ui.horizontal(|ui| {
                                ui.checkbox(&mut set.enabled, tr.id(id));
                                ui.add_enabled(
                                    set.enabled,
                                    egui::Slider::new(&mut set.speed, 10..=1000).suffix(" ms"),
                                );
                            });
                        }
                        let h = &mut a.autoplay_highlight;
                        ui.checkbox(
                            &mut h.enabled,
                            tr.s("app-autoplay-highlight", "Pulse auto-played cards"),
                        );
                        ui.add_enabled_ui(h.enabled, |ui| {
                            egui::Grid::new("opt-autoplay-highlight").show(ui, |ui| {
                                ui.label(tr.s("app-autoplay-pulse", "Pulse"));
                                ui.add(egui::Slider::new(&mut h.pulse_ms, 0..=1000).suffix(" ms"));
                                ui.end_row();
                                ui.label(tr.s("app-autoplay-move", "Move"));
                                ui.add(egui::Slider::new(&mut h.move_ms, 50..=2000).suffix(" ms"));
                                ui.end_row();
                            });
                        });
                        if ui.button(tr.s("app-reset", "Reset")).clicked() {
                            *a = Animations::default();
                        }
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            ui.label(tr.s("app-win-animation", "Win animation:"));
                            let cur = s.win_animation.clone();
                            let name_of = |id: &str| match id {
                                "random" => tr.s("app-win-random", "Random"),
                                "none" => tr.s("app-win-none", "None"),
                                _ => win_anim::find(id)
                                    .map_or(id.to_owned(), |a| tr.s(a.name_key, a.name)),
                            };
                            egui::ComboBox::from_id_salt("opt-win-anim")
                                .selected_text(name_of(&cur))
                                .show_ui(ui, |ui| {
                                    let ids = ["random", "none"]
                                        .into_iter()
                                        .chain(win_anim::WIN_ANIMATIONS.iter().map(|a| a.id));
                                    for id in ids {
                                        let locked =
                                            win_anim::find(id).filter(|a| !unlocks.open(a));
                                        let label = match locked {
                                            Some(a) => format!(
                                                "{} ({} {})",
                                                name_of(id),
                                                tr.s(
                                                    "app-win-opens-at",
                                                    "opens at this many wins:"
                                                ),
                                                a.wins
                                            ),
                                            None => name_of(id),
                                        };
                                        ui.add_enabled_ui(locked.is_none(), |ui| {
                                            if ui.selectable_label(cur == id, label).clicked() {
                                                s.win_animation = id.to_owned();
                                            }
                                        });
                                    }
                                });
                        });
                        let about = match s.win_animation.as_str() {
                            "random" => Some(tr.s(
                                "app-win-random-desc",
                                "plays one of the win animations, chosen at random for each win",
                            )),
                            id => win_anim::find(id)
                                .map(|info| tr.s(info.description_key, info.description)),
                        };
                        if let Some(text) = about {
                            ui.add(egui::Label::new(RichText::new(text).weak()).wrap());
                        }
                        if let Some(a) = unlocks.next() {
                            let text = format!(
                                "{} {} ({} / {})",
                                tr.s("app-win-next", "Next to open:"),
                                tr.s(a.name_key, a.name),
                                unlocks.wins,
                                a.wins
                            );
                            ui.label(RichText::new(text).weak());
                        }
                        ui.checkbox(
                            &mut s.win_unlock_all,
                            tr.s("app-win-unlock-all", "Open all win animations now"),
                        );
                        ui.checkbox(
                            &mut s.win_scale_show,
                            tr.s("app-win-scale", "Longer shows for special wins"),
                        );
                        if matches!(
                            s.win_animation.as_str(),
                            "butterflies" | "cranes" | "planes" | "random"
                        ) {
                            ui.horizontal(|ui| {
                                ui.label(tr.s("app-win-flight-time", "Flight time:"));
                                ui.add(
                                    egui::Slider::new(
                                        &mut s.win_flight_seconds,
                                        xmsol_store::WIN_FLIGHT_SECONDS_RANGE,
                                    )
                                    .suffix(" s"),
                                );
                            });
                        }

                        ui.separator();
                        ui.heading(tr.id(16));
                        let w = &mut s.scoring;
                        egui::Grid::new("opt-score").show(ui, |ui| {
                            for (id, v) in [
                                (528, &mut w.foundation),
                                (529, &mut w.unhide),
                                (539, &mut w.bonus),
                                (525, &mut w.undo),
                                (526, &mut w.wrong_move),
                                (527, &mut w.redeal),
                                (535, &mut w.time),
                            ] {
                                ui.label(tr.id(id));
                                changed |= ui.add(egui::DragValue::new(v)).changed();
                                ui.end_row();
                            }
                        });
                        if ui.button(tr.s("app-reset", "Reset")).clicked() {
                            *w = ScoreWeights::default();
                            changed = true;
                        }
                    });
            });
        self.dialogs.options = open;
        self.anim_cfg = if self.shot.is_some() {
            crate::anim::AnimConfig::disabled()
        } else {
            crate::anim::AnimConfig::from_settings(&self.session.settings.animations, true)
        };
        if changed {
            self.session.apply_options();
        }
        if let Some(m) = mode {
            self.set_theme_mode(ctx, m);
        }
        if let Some(l) = language {
            self.tr.set_language(&l);
            self.session.settings.language = l;
        }
        if keys {
            self.open_keys();
        }
        if toolbar {
            self.dialogs.toolbar = true;
        }
    }

    // ---- keyboard shortcuts ----------------------------------------------------------------

    fn shortcut_text(&self, c: Command) -> Option<String> {
        self.shortcuts.get(c).map(|sc| format_shortcut(&sc))
    }

    /// Store `text` as the shortcut of `c` (an override only if it differs from the default).
    fn set_shortcut(&mut self, c: Command, text: Option<&str>) {
        let map = &mut self.session.settings.shortcuts;
        match text {
            Some(t) if Some(t) == c.default_shortcut() => {
                map.remove(c.id());
            }
            Some(t) => {
                map.insert(c.id().to_owned(), t.to_owned());
            }
            None if c.default_shortcut().is_none() => {
                map.remove(c.id());
            }
            None => {
                map.insert(c.id().to_owned(), "none".to_owned());
            }
        }
        self.shortcuts = Shortcuts::new(&self.session.settings.shortcuts);
    }

    /// The key combination pressed now, if any (modifier-only presses are ignored).
    fn captured_key(ctx: &Context) -> Option<KeyboardShortcut> {
        ctx.input(|i| {
            i.events.iter().find_map(|e| match e {
                Event::Key {
                    key,
                    pressed: true,
                    modifiers,
                    repeat: false,
                    ..
                } if *key != Key::Escape => Some(KeyboardShortcut::new(*modifiers, *key)),
                _ => None,
            })
        })
    }

    pub(crate) fn dlg_keys(&mut self, ctx: &Context) {
        let Some(mut st) = self.dialogs.keys.take() else {
            return;
        };
        // capture
        if let Some(c) = st.capturing {
            if ctx.input(|i| i.key_pressed(Key::Escape)) {
                st.capturing = None;
            } else if let Some(sc) = Self::captured_key(ctx) {
                let text = format_shortcut(&sc);
                let owner = Command::ALL
                    .into_iter()
                    .find(|o| *o != c && self.shortcut_text(*o).as_deref() == Some(text.as_str()));
                match owner {
                    Some(o) => st.conflict = Some((c, text, o)),
                    None => self.set_shortcut(c, Some(&text)),
                }
                st.capturing = None;
            }
        }

        let mut open = true;
        let mut reset_all = false;
        let mut assign: Option<(Command, Option<String>)> = None;
        let mut resolve: Option<bool> = None;
        let tr = &self.tr;
        centered(Window::new(clean(tr.id(19))), ctx)
            .open(&mut open)
            .default_size([480.0, 560.0])
            .min_size([380.0, 280.0])
            .show(ctx, |ui| {
                if let Some((c, text, o)) = &st.conflict {
                    ui.horizontal_wrapped(|ui| {
                        ui.colored_label(
                            ui.visuals().warn_fg_color,
                            format!(
                                "{} {} {}: {}",
                                text,
                                tr.s("app-key-used", "is already used by"),
                                o.label(tr),
                                c.label(tr)
                            ),
                        );
                        if ui.button(tr.s("app-reassign", "Reassign")).clicked() {
                            resolve = Some(true);
                        }
                        if ui.button(tr.id(2)).clicked() {
                            resolve = Some(false);
                        }
                    });
                    ui.separator();
                }
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .max_height((ui.available_height() - 34.0).max(80.0))
                    .show(ui, |ui| {
                        egui::Grid::new("keys-grid")
                            .striped(true)
                            .num_columns(4)
                            .spacing([12.0, 4.0])
                            .show(ui, |ui| {
                                ui.strong(clean(tr.id(512)));
                                ui.strong(clean(tr.id(513)));
                                ui.end_row();
                                for c in Command::ALL {
                                    ui.label(c.label(tr));
                                    let capturing = st.capturing == Some(c);
                                    let text = if capturing {
                                        tr.s("app-press-key", "Press a key...")
                                    } else {
                                        self.shortcuts
                                            .get(c)
                                            .map(|sc| format_shortcut(&sc))
                                            .unwrap_or_else(|| tr.s("app-none", "(none)"))
                                    };
                                    if ui
                                        .selectable_label(capturing, RichText::new(text).monospace())
                                        .on_hover_text(tr.s(
                                            "app-key-click",
                                            "Click, then press the new key combination (Esc cancels)",
                                        ))
                                        .clicked()
                                    {
                                        st.capturing = Some(c);
                                        st.conflict = None;
                                    }
                                    if ui
                                        .small_button(tr.s("app-clear", "Clear"))
                                        .clicked()
                                    {
                                        assign = Some((c, None));
                                    }
                                    if ui
                                        .small_button(tr.s("app-default", "Default"))
                                        .clicked()
                                    {
                                        assign =
                                            Some((c, c.default_shortcut().map(str::to_owned)));
                                    }
                                    ui.end_row();
                                }
                            });
                    });
                ui.separator();
                if ui
                    .button(tr.s("app-reset-keys", "Reset all to defaults"))
                    .clicked()
                {
                    reset_all = true;
                }
            });
        if let Some(replace) = resolve
            && let Some((c, text, o)) = st.conflict.take()
            && replace
        {
            self.set_shortcut(o, None);
            self.set_shortcut(c, Some(&text));
        }
        if let Some((c, text)) = assign {
            // a default key already taken by another command is a conflict as well
            match text {
                Some(t) => {
                    let owner = Command::ALL
                        .into_iter()
                        .find(|o| *o != c && self.shortcut_text(*o).as_deref() == Some(t.as_str()));
                    match owner {
                        Some(o) => st.conflict = Some((c, t, o)),
                        None => self.set_shortcut(c, Some(&t)),
                    }
                }
                None => self.set_shortcut(c, None),
            }
        }
        if reset_all {
            self.session.settings.shortcuts.clear();
            self.shortcuts = Shortcuts::new(&self.session.settings.shortcuts);
            st.conflict = None;
        }
        if open {
            self.dialogs.keys = Some(st);
        }
    }

    // ---- toolbar ---------------------------------------------------------------------------

    /// The toolbar's items: command ids and `|` separators.
    pub fn toolbar_items(&self) -> Vec<String> {
        self.session
            .settings
            .toolbar
            .clone()
            .unwrap_or_else(|| DEFAULT_TOOLBAR.iter().map(|s| s.to_string()).collect())
    }

    fn set_toolbar(&mut self, items: Vec<String>) {
        let default: Vec<String> = DEFAULT_TOOLBAR.iter().map(|s| s.to_string()).collect();
        self.session.settings.toolbar = if items == default { None } else { Some(items) };
    }

    pub(crate) fn dlg_toolbar(&mut self, ctx: &Context) {
        if !self.dialogs.toolbar {
            return;
        }
        let mut items = self.toolbar_items();
        let before = items.clone();
        let mut open = true;
        let mut reset = false;
        let tr = &self.tr;
        let label = |id: &str| -> String {
            if id == TOOLBAR_SEPARATOR {
                format!("--- {} ---", tr.s("app-separator", "separator"))
            } else {
                Command::from_id(id)
                    .map_or(id.to_owned(), |c| format!("{}  {}", c.icon(), c.label(tr)))
            }
        };
        centered(
            Window::new(tr.s("app-customize-toolbar", "Customize toolbar")),
            ctx,
        )
        .open(&mut open)
        .default_size([560.0, 420.0])
        .min_size([420.0, 260.0])
        .show(ctx, |ui| {
            ui.columns(2, |cols| {
                // the buttons of the toolbar, in order
                let ui = &mut cols[0];
                ui.strong(tr.s("app-toolbar-buttons", "Toolbar buttons"));
                let mut action: Option<(usize, i32)> = None;
                egui::ScrollArea::vertical()
                    .id_salt("tb-current")
                    .max_height(340.0)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        for (i, id) in items.iter().enumerate() {
                            ui.horizontal(|ui| {
                                if ui.small_button("\u{25B2}").clicked() {
                                    action = Some((i, -1));
                                }
                                if ui.small_button("\u{25BC}").clicked() {
                                    action = Some((i, 1));
                                }
                                if ui.small_button("\u{2716}").clicked() {
                                    action = Some((i, 0));
                                }
                                ui.label(label(id));
                            });
                        }
                    });
                match action {
                    Some((i, 0)) => {
                        items.remove(i);
                    }
                    Some((i, d)) => {
                        let j = i as i32 + d;
                        if (0..items.len() as i32).contains(&j) {
                            items.swap(i, j as usize);
                        }
                    }
                    None => {}
                }

                // buttons that can be added
                let ui = &mut cols[1];
                ui.strong(tr.s("app-toolbar-available", "Available"));
                egui::ScrollArea::vertical()
                    .id_salt("tb-available")
                    .max_height(340.0)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        if ui
                            .button(format!("\u{2795} {}", label(TOOLBAR_SEPARATOR)))
                            .clicked()
                        {
                            items.push(TOOLBAR_SEPARATOR.to_owned());
                        }
                        for c in Command::ALL {
                            if items.iter().any(|i| i == c.id()) {
                                continue;
                            }
                            if ui.button(format!("\u{2795} {}", label(c.id()))).clicked() {
                                items.push(c.id().to_owned());
                            }
                        }
                    });
            });
            ui.separator();
            if ui.button(tr.s("app-reset", "Reset")).clicked() {
                reset = true;
            }
        });
        if reset {
            self.session.settings.toolbar = None;
        } else if items != before {
            self.set_toolbar(items);
        }
        self.dialogs.toolbar = open;
    }
}

/// Is `text` something [`parse_shortcut`] accepts? (used by tests and the settings loader)
pub fn valid_shortcut(text: &str) -> bool {
    parse_shortcut(text).is_some()
}
