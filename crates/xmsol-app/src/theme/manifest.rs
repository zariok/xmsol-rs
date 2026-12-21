//! `theme.toml` schema. See `assets/themes/README.md` for the user-facing description.

use serde::Deserialize;

use super::card::Suit;
use super::color::HexColor;

/// Parsed (but not yet validated against the files) theme manifest.
/// Every section is optional; missing sections fall back to built-in vector art.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Manifest {
    pub name: String,
    pub author: String,
    pub license: String,
    pub description: String,
    /// Not a full look: its parts (cards, backs ...) are offered in their own menus, but the
    /// theme itself is left out of the Theme menu.
    pub parts_only: bool,
    pub cards: Option<CardsSection>,
    pub back: Option<BackSection>,
    pub cell: Option<CellSection>,
    pub table: Option<TableSection>,
    pub ui: UiSection,
    pub anim: AnimSection,
}

impl Manifest {
    pub fn parse(text: &str) -> Result<Manifest, String> {
        toml::from_str(text).map_err(|e| e.to_string())
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// Decide from the other keys: `image` present -> image, otherwise vector.
    #[default]
    Auto,
    Image,
    Vector,
    /// One SVG file per card (`[cards]` only).
    Svg,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RankOrder {
    /// Ace, 2 .. King left to right (the C++ order).
    #[default]
    AceLow,
    /// 2 .. King, Ace.
    AceHigh,
}

/// `[cards]`
#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CardsSection {
    pub kind: Kind,
    /// Sheet image path relative to the theme folder.
    pub image: Option<String>,
    /// `kind = "svg"`: folder (relative to the theme) holding `heart-a.svg` .. `spade-k.svg`.
    pub folder: Option<String>,
    /// Cards per row in the sheet (C++: 13).
    pub columns: u32,
    /// Rows in the sheet (C++: 4).
    pub rows: u32,
    /// Card width in sheet pixels. Default: `sheet_width / columns` (integer division, as C++).
    pub card_width: Option<u32>,
    /// Card height in sheet pixels. Default: `sheet_height / rows`.
    pub card_height: Option<u32>,
    pub rank_order: RankOrder,
    /// Which suit each sheet row holds, top to bottom. Default C++ order.
    pub suit_order: [Suit; 4],
    /// Corner rounding as the C++ "corners" option: radius = (w + h) * value / 400.
    pub corner_radius: f32,
    /// `"auto"` (colour of the top-centre pixel of the sheet, as C++), `"none"` or `#rrggbb`.
    pub outline: String,
    pub vector: VectorCards,
}

impl Default for CardsSection {
    fn default() -> Self {
        CardsSection {
            kind: Kind::Auto,
            image: None,
            folder: None,
            columns: 13,
            rows: 4,
            card_width: None,
            card_height: None,
            rank_order: RankOrder::AceLow,
            suit_order: Suit::ALL,
            corner_radius: 15.0,
            outline: "auto".into(),
            vector: VectorCards::default(),
        }
    }
}

/// `[cards.vector]`: style of code-drawn cards.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct VectorCards {
    /// Four-colour deck (spades black, hearts red, diamonds blue, clubs green).
    pub four_color: bool,
    pub face_color: Option<HexColor>,
    pub border_color: Option<HexColor>,
    pub red: Option<HexColor>,
    pub black: Option<HexColor>,
    pub blue: Option<HexColor>,
    pub green: Option<HexColor>,
    /// Tint behind J/Q/K artwork.
    pub court_color: Option<HexColor>,
    /// Width / height of a card. Default 71/96 like the original.
    pub aspect: Option<f32>,
}

/// `[back]`
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct BackSection {
    pub kind: Kind,
    /// One or more images; each becomes a selectable card back.
    pub images: Vec<String>,
    /// Vector back: base colour.
    pub color: Option<HexColor>,
    /// Vector back: pattern colour.
    pub pattern_color: Option<HexColor>,
    /// `lattice` (default), `stripes` or `solid`.
    pub pattern: Option<String>,
}

/// `[cell]`
#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CellSection {
    pub kind: Kind,
    /// Horizontal strip of equally wide placeholders.
    pub image: Option<String>,
    /// Number of slots in the strip (C++: 16).
    pub slots: u32,
    /// Slot index of the free (unrestricted) cell; default 13.
    pub free_slot: u32,
    /// Slot index of the blocked cell; default 14.
    pub blocked_slot: u32,
    /// Slot index of the redeal button; default 15.
    pub redeal_slot: u32,
    /// Vector cell: outline colour.
    pub color: Option<HexColor>,
}

impl Default for CellSection {
    fn default() -> Self {
        CellSection {
            kind: Kind::Auto,
            image: None,
            slots: 16,
            free_slot: 13,
            blocked_slot: 14,
            redeal_slot: 15,
            color: None,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TableMode {
    /// Decide: image given -> tile, gradient given -> gradient, else solid.
    #[default]
    Auto,
    /// Repeat the image at native pixel size (the C++ pattern brush).
    Tile,
    /// Stretch to the window, ignoring aspect.
    Stretch,
    /// Scale to cover the window, preserving aspect, cropping the excess.
    Cover,
    Solid,
    Gradient,
}

/// `[table]`
#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct TableSection {
    pub mode: TableMode,
    pub image: Option<String>,
    pub color: Option<HexColor>,
    /// Two colours: top and bottom.
    pub gradient: Option<[HexColor; 2]>,
    /// Tile scale; 1.0 = one image pixel per screen pixel (as C++).
    pub tile_scale: f32,
}

impl Default for TableSection {
    fn default() -> Self {
        TableSection {
            mode: TableMode::Auto,
            image: None,
            color: None,
            gradient: None,
            tile_scale: 1.0,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BaseMode {
    Dark,
    Light,
    /// Follow the operating system.
    #[default]
    System,
}

/// Colour overrides; used for `[ui]` and the per-mode `[ui.dark]` / `[ui.light]` tables.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct UiColors {
    pub accent: Option<HexColor>,
    pub panel_fill: Option<HexColor>,
    pub window_fill: Option<HexColor>,
    pub text: Option<HexColor>,
    pub selection: Option<HexColor>,
    /// Outline for valid drop targets.
    pub drop_highlight: Option<HexColor>,
}

impl UiColors {
    /// `over` wins where set.
    pub fn merged(&self, over: Option<&UiColors>) -> UiColors {
        let Some(o) = over else {
            return self.clone();
        };
        UiColors {
            accent: o.accent.or(self.accent),
            panel_fill: o.panel_fill.or(self.panel_fill),
            window_fill: o.window_fill.or(self.window_fill),
            text: o.text.or(self.text),
            selection: o.selection.or(self.selection),
            drop_highlight: o.drop_highlight.or(self.drop_highlight),
        }
    }
}

/// `[ui]`
#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct UiSection {
    pub base: BaseMode,
    pub font_scale: f32,
    pub accent: Option<HexColor>,
    pub panel_fill: Option<HexColor>,
    pub window_fill: Option<HexColor>,
    pub text: Option<HexColor>,
    pub selection: Option<HexColor>,
    pub drop_highlight: Option<HexColor>,
    pub dark: Option<UiColors>,
    pub light: Option<UiColors>,
}

impl Default for UiSection {
    fn default() -> Self {
        UiSection {
            base: BaseMode::System,
            font_scale: 1.0,
            accent: None,
            panel_fill: None,
            window_fill: None,
            text: None,
            selection: None,
            drop_highlight: None,
            dark: None,
            light: None,
        }
    }
}

impl UiSection {
    pub fn common(&self) -> UiColors {
        UiColors {
            accent: self.accent,
            panel_fill: self.panel_fill,
            window_fill: self.window_fill,
            text: self.text,
            selection: self.selection,
            drop_highlight: self.drop_highlight,
        }
    }

    /// Colours for dark (`true`) or light mode.
    pub fn colors(&self, dark: bool) -> UiColors {
        self.common().merged(if dark {
            self.dark.as_ref()
        } else {
            self.light.as_ref()
        })
    }
}

/// `[anim]`
#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AnimSection {
    /// Drop shadow under cards.
    pub shadow: bool,
    pub shadow_color: Option<HexColor>,
    /// `[x, y]` in points.
    pub shadow_offset: [i8; 2],
    pub shadow_blur: u8,
    /// Colour of selection / hint highlights.
    pub highlight: Option<HexColor>,
}

impl Default for AnimSection {
    fn default() -> Self {
        AnimSection {
            shadow: true,
            shadow_color: None,
            shadow_offset: [1, 2],
            shadow_blur: 4,
            highlight: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_manifest_is_valid() {
        let m = Manifest::parse("").unwrap();
        assert!(m.cards.is_none());
        assert_eq!(m.ui.base, BaseMode::System);
    }

    #[test]
    fn unknown_keys_are_errors() {
        let e = Manifest::parse("[cards]\nimagee = \"x\"").unwrap_err();
        assert!(e.contains("imagee"), "{e}");
    }

    #[test]
    fn full_section_parses() {
        let m = Manifest::parse(
            r##"
name = "x"
[cards]
image = "a.png"
suit_order = ["spade","club","diamond","heart"]
rank_order = "ace-high"
[table]
gradient = ["#000", "#fff"]
[ui]
base = "dark"
[ui.light]
accent = "#ff0000"
"##,
        )
        .unwrap();
        let c = m.cards.unwrap();
        assert_eq!(c.suit_order[0], Suit::Spade);
        assert_eq!(c.rank_order, RankOrder::AceHigh);
        assert!(m.ui.colors(false).accent.is_some());
        assert!(m.ui.colors(true).accent.is_none());
    }
}
