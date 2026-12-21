//! In-app help guide: Markdown pages listed by an `index.toml` per language.

use std::path::Path;

use serde::Deserialize;

use crate::FALLBACK_LOCALE;

/// One entry of `index.toml`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct PageInfo {
    /// Stable page id (`mods-rules`).
    pub id: String,
    /// Markdown file name next to `index.toml`.
    pub file: String,
    /// Title in the language of the guide.
    pub title: String,
    /// Optional table-of-contents heading the page is nested under.
    #[serde(default)]
    pub group: Option<String>,
}

/// Parsed `index.toml`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct HelpIndex {
    /// Language code of the guide.
    pub language: String,
    /// Pages in table-of-contents order.
    #[serde(rename = "page")]
    pub pages: Vec<PageInfo>,
}

/// A page with its Markdown text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HelpPage {
    /// Index entry.
    pub info: PageInfo,
    /// Markdown source.
    pub markdown: String,
}

/// Errors loading the guide.
#[derive(Debug, thiserror::Error)]
pub enum HelpError {
    /// I/O failure.
    #[error("{path}: {source}")]
    Io {
        /// Path involved.
        path: String,
        /// Underlying error.
        source: std::io::Error,
    },
    /// Invalid `index.toml`.
    #[error("invalid help index: {0}")]
    Index(#[from] toml::de::Error),
}

macro_rules! bundled_help {
    ($loc:literal: $($page:literal),*) => {
        (
            $loc,
            include_str!(concat!("../../../assets/help/", $loc, "/index.toml")),
            &[$((concat!($page, ".md"), include_str!(concat!("../../../assets/help/", $loc, "/", $page, ".md")))),*] as &[(&str, &str)],
        )
    };
}

type BundledGuide = (
    &'static str,
    &'static str,
    &'static [(&'static str, &'static str)],
);

/// Guides compiled into the binary: `(locale, index.toml, [(file, markdown)])`.
pub const BUNDLED: &[BundledGuide] = &[
    bundled_help!("en": "how-to-play", "menus", "options", "whats-new", "mods-graphics", "mods-language", "mods-rules"),
    bundled_help!("cs": "how-to-play", "menus", "options", "whats-new", "mods-graphics", "mods-language", "mods-rules"),
];

/// Locales for which a guide exists.
pub fn available_languages() -> Vec<&'static str> {
    BUNDLED.iter().map(|g| g.0).collect()
}

/// Bundled guide for `language` (primary subtag is enough: `cs-CZ` finds
/// `cs`), falling back to English.
pub fn bundled(language: &str) -> Vec<HelpPage> {
    let primary = language
        .split(['-', '_'])
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    let guide = BUNDLED
        .iter()
        .find(|g| g.0 == primary)
        .or_else(|| BUNDLED.iter().find(|g| g.0 == FALLBACK_LOCALE))
        .expect("English guide is bundled");
    let index: HelpIndex =
        toml::from_str(guide.1).expect("bundled index is valid (checked by tests)");
    index
        .pages
        .into_iter()
        .map(|info| {
            let markdown = guide
                .2
                .iter()
                .find(|(f, _)| *f == info.file)
                .map(|(_, m)| (*m).to_string())
                .unwrap_or_default();
            HelpPage { info, markdown }
        })
        .collect()
}

/// Load a guide from `<dir>/<language>/index.toml`.
pub fn from_dir(dir: &Path, language: &str) -> Result<Vec<HelpPage>, HelpError> {
    let base = dir.join(language);
    let read = |p: &Path| {
        std::fs::read_to_string(p).map_err(|source| HelpError::Io {
            path: p.display().to_string(),
            source,
        })
    };
    let index: HelpIndex = toml::from_str(&read(&base.join("index.toml"))?)?;
    index
        .pages
        .into_iter()
        .map(|info| {
            let markdown = read(&base.join(&info.file))?;
            Ok(HelpPage { info, markdown })
        })
        .collect()
}
