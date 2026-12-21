//! Shows every theme side by side and lets you mix faces / back / cell / background.
//!
//! `cargo run -p xmsol-app --example theme_preview`
//! Set `XMSOL_PREVIEW_EXIT_MS=2000` to make the window close itself (used for smoke tests).
//! Drop files into `<config dir>/xmsol/{faces,backs,cells,backgrounds}` or theme folders into
//! `<config dir>/xmsol/themes` and press "Rescan".

use std::time::{Duration, Instant};

use eframe::egui::{self, Rect, Sense, Vec2, pos2, vec2};
use xmsol_app::theme::{
    CardFace, CardPainter, CellKind, HighlightKind, ItemKind, Suit, ThemeLibrary, ThemePreference,
    ThemeSelection, default_user_root,
};

struct Preview {
    lib: ThemeLibrary,
    sel: ThemeSelection,
    per_theme: Vec<(String, CardPainter)>,
    main: CardPainter,
    pref: Option<ThemePreference>,
    card_w: f32,
    started: Instant,
    exit_after: Option<Duration>,
    applied: String,
}

fn kind_name(k: ItemKind) -> &'static str {
    match k {
        ItemKind::Faces => "Faces",
        ItemKind::Back => "Back",
        ItemKind::Cell => "Cell",
        ItemKind::Background => "Background",
    }
}

impl Preview {
    fn new(ctx: &egui::Context) -> Preview {
        let lib = ThemeLibrary::new(default_user_root());
        let sel = ThemeSelection::default();
        let main = CardPainter::new(ctx, lib.resolve(&sel));
        let mut p = Preview {
            lib,
            sel,
            per_theme: Vec::new(),
            main,
            pref: None,
            card_w: 71.0,
            started: Instant::now(),
            exit_after: std::env::var("XMSOL_PREVIEW_EXIT_MS")
                .ok()
                .and_then(|v| v.parse().ok())
                .map(Duration::from_millis),
            applied: String::new(),
        };
        p.rebuild(ctx);
        p
    }

    fn rebuild(&mut self, ctx: &egui::Context) {
        self.per_theme = self
            .lib
            .themes()
            .iter()
            .map(|t| {
                let r = self.lib.resolve(&ThemeSelection::with_theme(&t.id));
                (t.id.clone(), CardPainter::new(ctx, r))
            })
            .collect();
        self.main.update(self.lib.resolve(&self.sel));
    }

    fn sample_row(&self, ui: &mut egui::Ui, painter: &CardPainter, w: f32) {
        let size = vec2(w, w / painter.card_aspect());
        let faces = [
            CardFace::new(1, Suit::Spade),
            CardFace::new(10, Suit::Heart),
            CardFace::new(12, Suit::Diamond),
            CardFace::new(13, Suit::Club),
            CardFace::new(7, Suit::Diamond),
        ];
        ui.horizontal(|ui| {
            for f in faces {
                let (resp, p) = ui.allocate_painter(size, Sense::hover());
                painter.paint_shadow(&p, resp.rect);
                painter.paint_face(&p, resp.rect, f);
            }
            let (resp, p) = ui.allocate_painter(size, Sense::hover());
            painter.paint_shadow(&p, resp.rect);
            painter.paint_back(&p, resp.rect);
        });
        ui.horizontal(|ui| {
            let kinds = [
                CellKind::Empty,
                CellKind::Rank(5),
                CellKind::Suit(Suit::Heart),
                CellKind::Blocked,
                CellKind::Redeal,
            ];
            for k in kinds {
                let (resp, p) = ui.allocate_painter(size, Sense::hover());
                painter.paint_background(&p, resp.rect.expand(4.0));
                painter.paint_cell(&p, resp.rect, k);
            }
        });
    }
}

impl eframe::App for Preview {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        if let Some(limit) = self.exit_after
            && self.started.elapsed() > limit
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }

        // Apply UI visuals when the selection changes.
        let key = format!("{:?}/{:?}", self.sel, self.pref);
        if key != self.applied {
            self.applied = key;
            self.main.update(self.lib.resolve(&self.sel));
            self.main
                .resolved()
                .theme
                .apply_visuals_with(&ctx, self.pref);
        }

        let mut changed = false;
        ui.horizontal_wrapped(|ui| {
            egui::ComboBox::from_label("Theme")
                .selected_text(self.sel.theme.clone())
                .show_ui(ui, |ui| {
                    for t in self.lib.themes() {
                        if ui
                            .selectable_value(&mut self.sel.theme, t.id.clone(), &t.name)
                            .clicked()
                        {
                            self.sel.faces = None;
                            self.sel.back = None;
                            self.sel.cell = None;
                            self.sel.background = None;
                        }
                    }
                });
            for kind in ItemKind::ALL {
                let items = self.lib.items(kind);
                let current = self
                    .lib
                    .effective_item_id(kind, &self.sel)
                    .unwrap_or_default();
                let mut choice = current.clone();
                egui::ComboBox::from_label(kind_name(kind))
                    .selected_text(&current)
                    .show_ui(ui, |ui| {
                        for i in &items {
                            ui.selectable_value(&mut choice, i.id.clone(), &i.label);
                        }
                    });
                if choice != current {
                    self.sel.set_item(kind, Some(choice));
                }
                if ui.small_button("<").clicked() {
                    self.sel
                        .set_item(kind, self.lib.step_item(kind, &current, false));
                }
                if ui.small_button(">").clicked() {
                    self.sel
                        .set_item(kind, self.lib.step_item(kind, &current, true));
                }
            }
            ui.separator();
            ui.selectable_value(&mut self.pref, None, "Theme");
            ui.selectable_value(&mut self.pref, Some(ThemePreference::System), "System");
            ui.selectable_value(&mut self.pref, Some(ThemePreference::Light), "Light");
            ui.selectable_value(&mut self.pref, Some(ThemePreference::Dark), "Dark");
            ui.add(egui::Slider::new(&mut self.card_w, 30.0..=140.0).text("card width"));
            if ui.button("Rescan").clicked() {
                self.lib.rescan();
                changed = true;
            }
        });
        if changed {
            self.rebuild(&ctx);
        }
        for issue in self.lib.issues() {
            ui.colored_label(
                ui.visuals().error_fg_color,
                format!("{}: {}", issue.what, issue.message),
            );
        }
        for w in &self.main.resolved().warnings {
            ui.colored_label(ui.visuals().warn_fg_color, w);
        }
        for e in self.main.errors() {
            ui.colored_label(ui.visuals().error_fg_color, e);
        }
        ui.separator();

        egui::ScrollArea::both().show(ui, |ui| {
            // Current selection on a board.
            ui.heading("Current selection");
            let size = self
                .main
                .card_size_for(Vec2::new(self.card_w * 792.0 / 71.0, 300.0));
            let board = ui
                .allocate_exact_size(
                    vec2(size.x * 11.0 + 20.0, size.y * 2.0 + 30.0),
                    Sense::hover(),
                )
                .0;
            let painter = ui.painter_at(board);
            self.main.paint_background(&painter, board);
            let mut x = board.min.x + 10.0;
            let y = board.min.y + 10.0;
            for (i, s) in Suit::ALL.iter().enumerate() {
                let r = Rect::from_min_size(pos2(x, y), size);
                self.main.paint_cell(&painter, r, CellKind::Suit(*s));
                if i == 1 {
                    self.main
                        .paint_highlight(&painter, r, HighlightKind::DropTarget);
                }
                x += size.x + 8.0;
            }
            let mut x = board.min.x + 10.0;
            let y2 = y + size.y + 10.0;
            for rank in [1u8, 2, 3, 11, 12, 13] {
                let r = Rect::from_min_size(pos2(x, y2), size);
                self.main.paint_shadow(&painter, r);
                self.main
                    .paint_face(&painter, r, CardFace::new(rank, Suit::Heart));
                x += size.x * 0.45;
            }
            x += size.x * 0.6;
            let r = Rect::from_min_size(pos2(x, y2), size);
            self.main.paint_shadow(&painter, r);
            self.main.paint_back(&painter, r);
            self.main
                .paint_highlight(&painter, r, HighlightKind::Selected);

            ui.separator();
            ui.heading("All themes");
            ui.horizontal_top(|ui| {
                for (id, painter) in &self.per_theme {
                    ui.vertical(|ui| {
                        ui.set_width(self.card_w * 6.5);
                        ui.strong(id);
                        let name = painter.resolved().theme.name.clone();
                        ui.label(name);
                        self.sample_row(ui, painter, self.card_w);
                    });
                    ui.separator();
                }
            });
        });
        ctx.request_repaint_after(Duration::from_millis(100));
    }
}

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1400.0, 800.0])
            .with_title("xmsol theme preview"),
        ..Default::default()
    };
    eframe::run_native(
        "xmsol theme preview",
        options,
        Box::new(|cc| Ok(Box::new(Preview::new(&cc.egui_ctx)))),
    )
}
