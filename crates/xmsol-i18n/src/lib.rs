//! Localisation for XM-rs Solitaire, the Rust port of XM Solitaire.
//!
//! * [`Localizer`] loads Fluent (`.ftl`) catalogues, either bundled into the
//!   binary ([`Localizer::bundled`]) or from a directory
//!   ([`Localizer::from_dir`]), and translates keys with English fallback.
//! * [`id_to_key`] maps the numeric ids of the original `.lng` files to keys
//!   (`m-207`), so ported code can keep using the legacy ids.
//! * [`help`] loads the Markdown help guide (`assets/help/<lang>`).
//! * [`convert`] holds the legacy `.lng` -> `.ftl` converter used by the
//!   `lng2ftl` binary.

pub mod convert;
pub mod games;
pub mod help;
mod localizer;

pub use localizer::{Arg, Args, I18nError, Language, Localizer};

/// Locale used when a key is missing in the selected language.
pub const FALLBACK_LOCALE: &str = "en";

/// Fluent key for a legacy numeric message id, e.g. `207` -> `"m-207"`.
pub fn id_to_key(id: u32) -> String {
    format!("m-{id}")
}

/// Inverse of [`id_to_key`].
pub fn key_to_id(key: &str) -> Option<u32> {
    key.strip_prefix("m-")?.parse().ok()
}
