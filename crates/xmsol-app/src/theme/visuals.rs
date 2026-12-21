//! egui visuals from a theme.

use egui::{Color32, Context, Stroke, Theme as EguiTheme, ThemePreference};

use super::items::Theme;
use super::manifest::{BaseMode, UiColors};

impl Theme {
    /// The egui theme preference this theme asks for.
    pub fn preference(&self) -> ThemePreference {
        match self.ui.base {
            BaseMode::Dark => ThemePreference::Dark,
            BaseMode::Light => ThemePreference::Light,
            BaseMode::System => ThemePreference::System,
        }
    }

    /// Apply this theme's UI look to `ctx`: base dark/light (following the OS for `system`),
    /// colour overrides, font scale.
    pub fn apply_visuals(&self, ctx: &Context) {
        self.apply_visuals_with(ctx, None);
    }

    /// Like [`Theme::apply_visuals`] but a user preference (`Some`) beats the theme's own base,
    /// so the app can offer "Follow system / Light / Dark".
    pub fn apply_visuals_with(&self, ctx: &Context, pref: Option<ThemePreference>) {
        ctx.set_theme(pref.unwrap_or_else(|| self.preference()));
        for (mode, dark) in [(EguiTheme::Dark, true), (EguiTheme::Light, false)] {
            let colors = self.ui.colors(dark);
            let scale = self.ui.font_scale;
            ctx.style_mut_of(mode, |style| {
                style.visuals = mode.default_visuals();
                apply_colors(&mut style.visuals, &colors);
                for (ts, font) in &mut style.text_styles {
                    let _ = ts;
                    font.size *= scale;
                }
            });
        }
    }
}

fn apply_colors(v: &mut egui::Visuals, c: &UiColors) {
    if let Some(x) = c.panel_fill {
        v.panel_fill = x.0;
    }
    if let Some(x) = c.window_fill {
        v.window_fill = x.0;
        v.extreme_bg_color = darken(x.0);
    }
    if let Some(x) = c.text {
        v.override_text_color = Some(x.0);
    }
    if let Some(x) = c.selection {
        v.selection.bg_fill = x.0;
    }
    if let Some(x) = c.accent {
        v.hyperlink_color = x.0;
        v.widgets.hovered.bg_stroke = Stroke::new(1.0, x.0);
        v.widgets.active.bg_stroke = Stroke::new(1.0, x.0);
        if c.selection.is_none() {
            v.selection.bg_fill = x.0.gamma_multiply(0.45);
        }
        v.selection.stroke = Stroke::new(1.0, x.0);
    }
}

fn darken(c: Color32) -> Color32 {
    let k = 0.8;
    Color32::from_rgb(
        (c.r() as f32 * k) as u8,
        (c.g() as f32 * k) as u8,
        (c.b() as f32 * k) as u8,
    )
}
