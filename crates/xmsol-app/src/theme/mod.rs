//! Theme system: card art (images or code-drawn), backs, empty cells, table backgrounds and
//! egui visuals. Everything here is independent of the game engine.
//!
#![allow(dead_code, unused_imports)]

pub mod bundled;
pub mod card;
pub mod color;
pub mod error;
pub mod items;
pub mod library;
pub mod manifest;
pub mod painter;
pub mod slicing;
pub mod source;
pub mod svg;
pub mod vector;
pub mod visuals;

pub use card::{CardFace, CellKind, Suit};
pub use egui::ThemePreference;
pub use error::ThemeError;
pub use items::{BackItem, BackgroundItem, CellItem, FacesItem, Item, Origin, Theme, VectorStyle};
pub use library::{
    ItemInfo, ItemKind, LoadIssue, ResolvedTheme, ThemeLibrary, ThemeSelection, default_user_root,
};
pub use painter::{CardPainter, HighlightKind};
pub use slicing::{CellStrip, SheetLayout, corner_radius_for, fit_card_size};
