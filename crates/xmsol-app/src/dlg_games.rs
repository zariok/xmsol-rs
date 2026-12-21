//! The game list (select game) and the statistics window.

use egui::{Context, Key, Modifiers, RichText, Ui, Window};
use xmsol_store::BestScore;

use crate::app::XmsolApp;
use crate::dialogs::{centered, format_date, rules_text};

/// One row of the game list: the rules' facts plus the player's statistics.
pub struct GameRow {
    pub name: String,
    pub lower: String,
    pub cards: i64,
    pub played: i64,
    pub won: i64,
    pub lost: i64,
    pub percent: i64,
    pub score: i64,
    pub time: i64,
    pub moves: i64,
    pub score_won: i64,
    pub time_won: i64,
    pub moves_won: i64,
    pub last_played: i64,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Col {
    Name,
    Played,
    Won,
    Lost,
    Percent,
    Score,
    Time,
    Moves,
    ScoreWon,
    TimeWon,
    MovesWon,
    Last,
    Cards,
}

impl Col {
    pub const ALL: [Col; 13] = [
        Col::Name,
        Col::Played,
        Col::Won,
        Col::Lost,
        Col::Percent,
        Col::Score,
        Col::Time,
        Col::Moves,
        Col::ScoreWon,
        Col::TimeWon,
        Col::MovesWon,
        Col::Last,
        Col::Cards,
    ];

    /// The legacy caption id (`650 + column of the original list`) and English default.
    fn caption(self) -> (u32, &'static str) {
        match self {
            Col::Name => (650, "Game name"),
            Col::Played => (651, "Played"),
            Col::Won => (652, "Won"),
            Col::Percent => (653, "Percent"),
            Col::Score => (654, "Score"),
            Col::Time => (655, "Time"),
            Col::Moves => (656, "Moves"),
            Col::Cards => (657, "Cards"),
            Col::Last => (663, "Last play"),
            Col::ScoreWon => (664, "Score won"),
            Col::TimeWon => (665, "Time won"),
            Col::MovesWon => (666, "Moves won"),
            Col::Lost => (667, "Lost"),
        }
    }

    /// Statistics columns are blank for a game never played (as in the original).
    fn needs_play(self) -> bool {
        !matches!(self, Col::Name | Col::Cards)
    }

    fn value(self, r: &GameRow) -> i64 {
        match self {
            Col::Name => 0,
            Col::Played => r.played,
            Col::Won => r.won,
            Col::Lost => r.lost,
            Col::Percent => r.percent,
            Col::Score => r.score,
            Col::Time => r.time,
            Col::Moves => r.moves,
            Col::ScoreWon => r.score_won,
            Col::TimeWon => r.time_won,
            Col::MovesWon => r.moves_won,
            Col::Last => r.last_played,
            Col::Cards => r.cards,
        }
    }

    fn text(self, r: &GameRow) -> String {
        if self.needs_play() && r.played == 0 {
            return String::new();
        }
        match self {
            Col::Name => r.name.clone(),
            Col::Percent => format!("{}%", r.percent),
            Col::ScoreWon | Col::TimeWon | Col::MovesWon if r.won == 0 => String::new(),
            Col::Time | Col::TimeWon => mmss(self.value(r)),
            Col::Last => format_date(r.last_played),
            _ => self.value(r).to_string(),
        }
    }
}

fn mmss(secs: i64) -> String {
    format!("{}:{:02}", secs / 60, secs % 60)
}

pub struct SelectState {
    pub rows: Vec<GameRow>,
    pub filter: String,
    pub selected: Option<String>,
    pub focus: bool,
    pub sort: Col,
    pub descending: bool,
    pub scroll_to_selected: bool,
    pub hscroll: f32,
    /// `(game, language)` the cached preview belongs to.
    preview_key: Option<(String, String)>,
    rules: String,
    best: Vec<BestScore>,
}

impl SelectState {
    fn visible(&self) -> Vec<usize> {
        let f = self.filter.trim().to_lowercase();
        let mut v: Vec<usize> = (0..self.rows.len())
            .filter(|&i| f.is_empty() || self.rows[i].lower.contains(&f))
            .collect();
        let (col, desc) = (self.sort, self.descending);
        v.sort_by(|&a, &b| {
            let (ra, rb) = (&self.rows[a], &self.rows[b]);
            let o = if col == Col::Name {
                ra.lower.cmp(&rb.lower)
            } else {
                col.value(ra).cmp(&col.value(rb))
            };
            let o = if desc { o.reverse() } else { o };
            o.then_with(|| ra.lower.cmp(&rb.lower))
        });
        v
    }
}

impl XmsolApp {
    pub(crate) fn open_select_game(&mut self) {
        let stats = self.session.stats();
        let mut rows: Vec<GameRow> = self
            .session
            .games
            .iter()
            .map(|g| {
                let st = stats
                    .games
                    .iter()
                    .find(|s| s.game == g.name)
                    .cloned()
                    .unwrap_or_default();
                GameRow {
                    lower: g.name.to_lowercase(),
                    name: g.name.clone(),
                    cards: i64::from(g.card_count()),
                    played: st.played,
                    won: st.won,
                    lost: st.lost,
                    percent: st.percent,
                    score: st.score,
                    time: st.time,
                    moves: st.moves,
                    score_won: st.score_won,
                    time_won: st.time_won,
                    moves_won: st.moves_won,
                    last_played: st.last_played,
                }
            })
            .collect();
        rows.sort_by(|a, b| a.lower.cmp(&b.lower));
        let current = self.session.current_name();
        let selected = current
            .filter(|n| rows.iter().any(|r| &r.name == n))
            .or_else(|| rows.first().map(|r| r.name.clone()));
        self.dialogs.select = Some(SelectState {
            rows,
            filter: String::new(),
            selected,
            focus: true,
            sort: Col::Name,
            descending: false,
            scroll_to_selected: true,
            hscroll: 0.0,
            preview_key: None,
            rules: String::new(),
            best: Vec::new(),
        });
    }

    pub(crate) fn dlg_select(&mut self, ctx: &Context) {
        let Some(mut st) = self.dialogs.select.take() else {
            return;
        };
        // keep the preview of the selected game up to date
        let lang = self.tr.language().to_owned();
        if let Some(sel) = st.selected.clone()
            && st.preview_key.as_ref() != Some(&(sel.clone(), lang.clone()))
        {
            st.rules = self
                .session
                .game_named(&sel)
                .map(|d| rules_text(d, &self.tr))
                .unwrap_or_default();
            st.best = self.session.best_scores(&sel);
            st.preview_key = Some((sel, lang));
        }

        let mut open = true;
        let mut cancel = false;
        let mut start: Option<String> = None;
        let tr = &self.tr;
        centered(Window::new(tr.id(12)), ctx)
            .open(&mut open)
            .collapsible(false)
            .default_size([1040.0, 660.0])
            .min_size([480.0, 380.0])
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let edit = ui.add(
                        egui::TextEdit::singleline(&mut st.filter)
                            .hint_text(tr.s("app-search", "Search..."))
                            .desired_width(240.0),
                    );
                    if st.focus {
                        edit.request_focus();
                        st.focus = false;
                    }
                    if edit.changed()
                        && let Some(&first) = st.visible().first()
                        && !st
                            .visible()
                            .iter()
                            .any(|&i| Some(&st.rows[i].name) == st.selected.as_ref())
                    {
                        st.selected = Some(st.rows[first].name.clone());
                        st.scroll_to_selected = true;
                    }
                    let n = st.visible().len();
                    ui.weak(format!("{} / {}", n, st.rows.len()));
                });
                // arrow keys move the selection (also while the search box has the focus)
                let vis = st.visible();
                let pos = vis
                    .iter()
                    .position(|&i| Some(&st.rows[i].name) == st.selected.as_ref());
                let mut step = 0i32;
                ctx.input_mut(|i| {
                    if i.consume_key(Modifiers::NONE, Key::ArrowDown) {
                        step = 1;
                    }
                    if i.consume_key(Modifiers::NONE, Key::ArrowUp) {
                        step = -1;
                    }
                    if i.consume_key(Modifiers::NONE, Key::PageDown) {
                        step = 10;
                    }
                    if i.consume_key(Modifiers::NONE, Key::PageUp) {
                        step = -10;
                    }
                });
                if step != 0 && !vis.is_empty() {
                    let p = pos.map_or(0, |p| {
                        (p as i32 + step).clamp(0, vis.len() as i32 - 1) as usize
                    });
                    st.selected = Some(st.rows[vis[p]].name.clone());
                    st.scroll_to_selected = true;
                }
                if ctx.input(|i| i.key_pressed(Key::Enter))
                    && let Some(s) = &st.selected
                {
                    start = Some(s.clone());
                }

                let panel_h = (ui.available_height() * 0.34).clamp(150.0, 260.0);
                egui::Panel::bottom("select-bottom")
                    .resizable(true)
                    .default_size(panel_h)
                    .show(ui, |ui| {
                        bottom_area(ui, &mut st, tr, &mut start, &mut cancel);
                    });
                egui::CentralPanel::default().show(ui, |ui| {
                    game_table(ui, &mut st, tr, &mut start);
                });
            });
        if let Some(name) = start {
            self.input.drag = None;
            self.game_op(|s| {
                s.start_game(&name, None);
            });
        } else if open && !cancel {
            self.dialogs.select = Some(st);
        }
    }

    pub(crate) fn dlg_stats(&mut self, ctx: &Context) {
        if !self.dialogs.stats {
            return;
        }
        let stats = self.session.stats();
        let player = self
            .session
            .profile
            .path()
            .and_then(|p| p.file_stem())
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        let (streak, longest) = xmsol_store::streaks(&self.session.profile.log);
        let mut open = true;
        let tr = &self.tr;
        centered(
            Window::new(tr.id(228).replace('&', "").trim_end_matches('.')),
            ctx,
        )
        .open(&mut open)
        .default_size([620.0, 480.0])
        .min_size([360.0, 260.0])
        .show(ctx, |ui| {
            let t = &stats.totals;
            if !player.is_empty() {
                ui.heading(&player);
            }
            if t.played == 0 {
                ui.label(tr.s("app-no-games", "No games played yet."));
                return;
            }
            egui::Grid::new("stats-totals")
                .num_columns(2)
                .spacing([24.0, 3.0])
                .show(ui, |ui| {
                    let rows = [
                        (960, "Games played", t.played.to_string()),
                        (961, "Games won", t.won.to_string()),
                        (962, "Games lost", t.lost().to_string()),
                        (
                            963,
                            "Winning percentage",
                            format!("{:.2}%", t.win_percent()),
                        ),
                        (964, "Total time in hours", t.hours().to_string()),
                        (965, "Time per game", mmss(t.time_per_game())),
                        (966, "Total moves", t.moves.to_string()),
                        (967, "Moves per game", t.moves_per_game().to_string()),
                    ];
                    for (id, default, v) in rows {
                        ui.label(tr.id_or(id, default));
                        ui.label(RichText::new(v).strong());
                        ui.end_row();
                    }
                    for (key, default, v) in [
                        ("app-streak-now", "Current winning streak", streak),
                        ("app-streak-best", "Longest winning streak", longest),
                    ] {
                        ui.label(tr.s(key, default));
                        ui.label(RichText::new(v.to_string()).strong());
                        ui.end_row();
                    }
                });
            ui.separator();
            let played: Vec<_> = stats.games.iter().filter(|g| g.played > 0).collect();
            egui::ScrollArea::both()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    egui::Grid::new("stats-games")
                        .striped(true)
                        .spacing([14.0, 3.0])
                        .show(ui, |ui| {
                            for c in [
                                Col::Name,
                                Col::Played,
                                Col::Won,
                                Col::Lost,
                                Col::Percent,
                                Col::Score,
                                Col::Time,
                                Col::Moves,
                                Col::Last,
                            ] {
                                let (id, d) = c.caption();
                                ui.strong(tr.id_or(id, d));
                            }
                            ui.end_row();
                            for g in played {
                                ui.label(&g.game);
                                ui.label(g.played.to_string());
                                ui.label(g.won.to_string());
                                ui.label(g.lost.to_string());
                                ui.label(format!("{}%", g.percent));
                                ui.label(g.score.to_string());
                                ui.label(mmss(g.time));
                                ui.label(g.moves.to_string());
                                ui.label(format_date(g.last_played));
                                ui.end_row();
                            }
                        });
                });
        });
        self.dialogs.stats = open;
    }
}

const ROW_H: f32 = 22.0;

fn col_width(c: Col) -> f32 {
    match c {
        Col::Name => 170.0,
        Col::Played | Col::Cards => 62.0,
        Col::Won | Col::Lost | Col::Percent => 54.0,
        Col::Score | Col::Time | Col::Moves => 62.0,
        Col::ScoreWon | Col::MovesWon => 78.0,
        Col::TimeWon => 72.0,
        Col::Last => 134.0,
    }
}

/// The sortable table (header outside the vertical scroll); a click selects, a double click
/// starts the game.
fn game_table(
    ui: &mut Ui,
    st: &mut SelectState,
    tr: &crate::strings::Tr,
    start: &mut Option<String>,
) {
    let vis = st.visible();
    let total_w: f32 = Col::ALL.iter().map(|c| col_width(*c)).sum();
    let mut clicked_header = None;
    let hscroll = st.hscroll;
    egui::ScrollArea::horizontal()
        .id_salt("games-head")
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
        .horizontal_scroll_offset(hscroll)
        .show(ui, |ui| {
            let (rect, _) =
                ui.allocate_exact_size(egui::vec2(total_w, ROW_H), egui::Sense::hover());
            let mut x = rect.min.x;
            for c in Col::ALL {
                let w = col_width(c);
                let cell =
                    egui::Rect::from_min_size(egui::pos2(x, rect.min.y), egui::vec2(w, ROW_H));
                let resp = ui.interact(
                    cell,
                    ui.make_persistent_id(("games-head", c as u8)),
                    egui::Sense::click(),
                );
                let (id, d) = c.caption();
                let mut t = tr.id_or(id, d);
                if c == st.sort {
                    t.push_str(if st.descending {
                        " \u{25BC}"
                    } else {
                        " \u{25B2}"
                    });
                }
                let color = if resp.hovered() {
                    ui.visuals().strong_text_color()
                } else {
                    ui.visuals().text_color()
                };
                ui.painter().text(
                    cell.left_center() + egui::vec2(6.0, 0.0),
                    egui::Align2::LEFT_CENTER,
                    t,
                    egui::FontId::proportional(13.5),
                    color,
                );
                if resp.clicked() {
                    clicked_header = Some(c);
                }
                x += w;
            }
            ui.painter().hline(
                rect.x_range(),
                rect.max.y,
                ui.visuals().widgets.noninteractive.bg_stroke,
            );
        });
    let out = egui::ScrollArea::both()
        .id_salt("games-body")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for &i in &vis {
                let r = &st.rows[i];
                let selected = st.selected.as_deref() == Some(r.name.as_str());
                let (rect, resp) =
                    ui.allocate_exact_size(egui::vec2(total_w, ROW_H), egui::Sense::click());
                if !ui.is_rect_visible(rect) {
                    if selected && st.scroll_to_selected {
                        resp.scroll_to_me(None);
                    }
                    if resp.clicked() {
                        st.selected = Some(r.name.clone());
                    }
                    continue;
                }
                if selected {
                    ui.painter()
                        .rect_filled(rect, 2.0, ui.visuals().selection.bg_fill);
                    if st.scroll_to_selected {
                        resp.scroll_to_me(None);
                    }
                } else if resp.hovered() {
                    ui.painter()
                        .rect_filled(rect, 2.0, ui.visuals().widgets.hovered.weak_bg_fill);
                }
                let color = if selected {
                    ui.visuals().selection.stroke.color
                } else {
                    ui.visuals().text_color()
                };
                let mut x = rect.min.x;
                for c in Col::ALL {
                    let w = col_width(c);
                    ui.painter().text(
                        egui::pos2(x + 6.0, rect.center().y),
                        egui::Align2::LEFT_CENTER,
                        c.text(r),
                        egui::FontId::proportional(13.5),
                        color,
                    );
                    x += w;
                }
                if resp.clicked() {
                    st.selected = Some(r.name.clone());
                }
                if resp.double_clicked() {
                    *start = Some(r.name.clone());
                }
            }
        });
    st.hscroll = out.state.clamped_offset().x;
    st.scroll_to_selected = false;
    if let Some(c) = clicked_header {
        if c == st.sort {
            st.descending = !st.descending;
        } else {
            st.sort = c;
            st.descending = c != Col::Name;
        }
        st.scroll_to_selected = true;
    }
}

/// Rules text, best scores and the buttons.
fn bottom_area(
    ui: &mut Ui,
    st: &mut SelectState,
    tr: &crate::strings::Tr,
    start: &mut Option<String>,
    cancel: &mut bool,
) {
    ui.horizontal(|ui| {
        if ui
            .add_enabled(st.selected.is_some(), egui::Button::new(tr.id(1)))
            .clicked()
        {
            *start = st.selected.clone();
        }
        if ui.button(tr.id(2)).clicked() {
            *cancel = true;
        }
        if let Some(s) = &st.selected {
            ui.separator();
            ui.strong(s);
        }
    });
    ui.separator();
    ui.columns(2, |cols| {
        cols[0].label(RichText::new(tr.id(21)).strong());
        egui::ScrollArea::vertical()
            .id_salt("sel-rules")
            .auto_shrink([false, false])
            .show(&mut cols[0], |ui| {
                ui.add(egui::Label::new(RichText::new(&st.rules).monospace()).wrap());
            });
        let ui = &mut cols[1];
        ui.label(RichText::new(tr.id_or(537, "Best scores").replace('&', "")).strong());
        if st.best.is_empty() {
            ui.weak(tr.s("app-no-scores", "Not played yet."));
        } else {
            egui::ScrollArea::vertical()
                .id_salt("sel-best")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    egui::Grid::new("best-grid")
                        .striped(true)
                        .spacing([14.0, 2.0])
                        .show(ui, |ui| {
                            for h in [681, 680] {
                                ui.strong(tr.id(h).trim_end_matches(':'));
                            }
                            ui.strong(tr.s("app-date", "Date"));
                            ui.strong(tr.s("app-result", "Result"));
                            ui.end_row();
                            for b in &st.best {
                                ui.label(b.score.to_string());
                                ui.label(mmss(i64::from(b.record.time)));
                                ui.label(format_date(b.record.date.unix_timestamp()));
                                ui.label(if b.record.won {
                                    tr.id_or(541, "win")
                                } else {
                                    tr.id_or(542, "loss")
                                });
                                ui.end_row();
                            }
                        });
                });
        }
    });
}
