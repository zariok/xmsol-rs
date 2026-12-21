//! Themes embedded in the executable: every folder of `assets/themes` with a `theme.toml`,
//! listed by `build.rs`. SVG files are embedded gzip-compressed (resvg reads that as is).

use super::source::ThemeRoot;

type Files = &'static [(&'static str, &'static [u8])];

static THEMES: &[(&str, Files)] = include!(concat!(env!("OUT_DIR"), "/bundled_themes.rs"));

/// `(theme id, embedded files)`. The first entry is the default theme.
pub fn bundled_themes() -> Vec<(&'static str, ThemeRoot)> {
    THEMES
        .iter()
        .map(|(id, files)| (*id, ThemeRoot::Bundled(files)))
        .collect()
}

pub const DEFAULT_THEME: &str = "classic";
