//! XM-rs Solitaire desktop application (egui/eframe), based on XM Solitaire by Petr Lastovicka.
pub mod action_map;
/// Product name, copyright and the attribution of the original program.
pub mod about {
    /// Shown in window titles, the About box and packages.
    pub const APP_NAME: &str = "XM-rs Solitaire";
    pub const COPYRIGHT: &str = "© 2026 John Draughn";
    pub const LICENSE: &str = "GPL-3.0-or-later";
    /// The program this one is based on.
    pub const BASED_ON_NAME: &str = "XM Solitaire";
    pub const BASED_ON_COPYRIGHT: &str = "© 2005-2024 Petr Laštovička";
    pub const BASED_ON_URL: &str = "https://github.com/plastovicka/xmsol";
    pub const BASED_ON_SITE: &str = "https://plastovicka.github.io";
}
pub mod anim;
pub mod app;
pub mod board_view;
pub mod cli;
pub mod commands;
pub mod dialogs;
pub mod display;
pub mod dlg_games;
pub mod dlg_options;
pub mod rules_guide;
pub mod session;
pub mod strings;
pub mod theme;
mod ui_bars;
pub mod win_anim;
