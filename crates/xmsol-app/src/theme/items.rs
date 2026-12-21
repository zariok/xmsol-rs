//! Resolved, validated theme parts ("items") and theme loading from a manifest.

use std::sync::Arc;

use egui::Color32;

use super::color::HexColor;
use super::error::ThemeError;
use super::manifest::{
    AnimSection, BackSection, BaseMode, CardsSection, CellSection, Kind, Manifest, TableMode,
    TableSection, UiSection,
};
use super::slicing::{CellStrip, SheetLayout};
use super::source::{ImageSource, ThemeRoot};

/// Where an item comes from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Origin {
    /// Defined by the theme with this id.
    Theme(String),
    /// A plain image dropped into a user folder (`faces/`, `backs/`, `cells/`, `backgrounds/`).
    UserFile,
}

#[derive(Clone, Debug)]
pub struct Item<S> {
    /// Stable id used in [`super::ThemeSelection`]. Theme items: `theme` or `theme/name`;
    /// user files: `@faces/stem`, `@backs/stem`, `@cells/stem`, `@backgrounds/stem`.
    pub id: String,
    pub label: String,
    pub origin: Origin,
    pub spec: S,
}

pub type FacesItem = Item<FacesSpec>;
pub type BackItem = Item<BackSpec>;
pub type CellItem = Item<CellSpec>;
pub type BackgroundItem = Item<BackgroundSpec>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outline {
    None,
    /// Sample the top-centre pixel of the sheet (the C++ pen colour).
    Auto,
    Color(Color32),
}

/// Colours of code-drawn cards.
#[derive(Clone, Debug, PartialEq)]
pub struct VectorStyle {
    pub four_color: bool,
    pub face: Color32,
    pub border: Color32,
    pub red: Color32,
    pub black: Color32,
    pub blue: Color32,
    pub green: Color32,
    pub court: Color32,
    pub aspect: f32,
}

impl VectorStyle {
    pub fn defaults(dark: bool) -> VectorStyle {
        if dark {
            VectorStyle {
                four_color: false,
                face: Color32::from_rgb(0x23, 0x27, 0x30),
                border: Color32::from_rgb(0x6b, 0x72, 0x80),
                red: Color32::from_rgb(0xff, 0x6b, 0x6b),
                black: Color32::from_rgb(0xe6, 0xe8, 0xec),
                blue: Color32::from_rgb(0x6c, 0xb4, 0xff),
                green: Color32::from_rgb(0x5f, 0xd1, 0x7f),
                court: Color32::from_rgb(0x2f, 0x35, 0x42),
                aspect: 71.0 / 96.0,
            }
        } else {
            VectorStyle {
                four_color: false,
                face: Color32::from_rgb(0xfb, 0xfb, 0xf8),
                border: Color32::from_rgb(0x4a, 0x4f, 0x58),
                red: Color32::from_rgb(0xc6, 0x28, 0x28),
                black: Color32::from_rgb(0x1c, 0x1f, 0x26),
                blue: Color32::from_rgb(0x1e, 0x5f, 0xc2),
                green: Color32::from_rgb(0x1b, 0x7a, 0x3a),
                court: Color32::from_rgb(0xee, 0xe9, 0xd8),
                aspect: 71.0 / 96.0,
            }
        }
    }

    /// Ink colour for a suit.
    pub fn suit_color(&self, suit: super::card::Suit) -> Color32 {
        use super::card::Suit::*;
        match (self.four_color, suit) {
            (false, Heart | Diamond) | (true, Heart) => self.red,
            (false, Club | Spade) | (true, Spade) => self.black,
            (true, Diamond) => self.blue,
            (true, Club) => self.green,
        }
    }
}

#[derive(Clone, Debug)]
pub enum FacesKind {
    Image {
        src: ImageSource,
        layout: SheetLayout,
        outline: Outline,
    },
    Vector(VectorStyle),
    /// One SVG file per card, drawn at the size shown.
    Svg(Arc<super::svg::SvgDeck>),
}

#[derive(Clone, Debug)]
pub struct FacesSpec {
    pub kind: FacesKind,
    /// C++ "corners" percentage (radius = (w+h)*percent/400).
    pub corner_percent: f32,
}

impl FacesSpec {
    pub fn aspect(&self) -> f32 {
        match &self.kind {
            FacesKind::Image { layout, .. } => layout.aspect(),
            FacesKind::Vector(v) => v.aspect,
            FacesKind::Svg(d) => d.aspect,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BackPattern {
    Lattice,
    Stripes,
    Solid,
}

#[derive(Clone, Debug, PartialEq)]
pub struct VectorBack {
    pub color: Color32,
    pub pattern_color: Color32,
    pub pattern: BackPattern,
}

impl VectorBack {
    pub fn defaults(dark: bool) -> VectorBack {
        if dark {
            VectorBack {
                color: Color32::from_rgb(0x2b, 0x3a, 0x67),
                pattern_color: Color32::from_rgb(0x6f, 0x86, 0xc9),
                pattern: BackPattern::Lattice,
            }
        } else {
            VectorBack {
                color: Color32::from_rgb(0x1f, 0x4e, 0x9c),
                pattern_color: Color32::from_rgb(0xdb, 0xe6, 0xf7),
                pattern: BackPattern::Lattice,
            }
        }
    }
}

#[derive(Clone, Debug)]
pub enum BackSpec {
    Image(ImageSource),
    Vector(VectorBack),
}

#[derive(Clone, Debug)]
pub enum CellSpec {
    Image { src: ImageSource, strip: CellStrip },
    Vector { color: Color32 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImageMode {
    Tile,
    Stretch,
    Cover,
}

#[derive(Clone, Debug)]
pub enum BackgroundSpec {
    Image {
        src: ImageSource,
        mode: ImageMode,
        scale: f32,
    },
    Solid(Color32),
    /// Vertical gradient.
    Gradient {
        top: Color32,
        bottom: Color32,
    },
}

/// A loaded, validated theme.
#[derive(Clone, Debug)]
pub struct Theme {
    pub id: String,
    pub name: String,
    pub author: String,
    pub license: String,
    pub description: String,
    pub bundled: bool,
    /// Only its parts are offered (see `Manifest::parts_only`).
    pub parts_only: bool,
    pub root: Arc<ThemeRoot>,
    pub faces: Option<FacesItem>,
    pub backs: Vec<BackItem>,
    pub cell: Option<CellItem>,
    pub background: Option<BackgroundItem>,
    pub ui: UiSection,
    pub anim: AnimSection,
}

impl Theme {
    /// Is this theme's UI dark (`Some(true)`), light (`Some(false)`) or OS-driven (`None`)?
    pub fn dark_hint(&self) -> Option<bool> {
        match self.ui.base {
            BaseMode::Dark => Some(true),
            BaseMode::Light => Some(false),
            BaseMode::System => None,
        }
    }

    /// Load `theme.toml` from `root` and validate everything it references.
    pub fn load(id: &str, root: Arc<ThemeRoot>, bundled: bool) -> Result<Theme, ThemeError> {
        let bytes = root.read("theme.toml").map_err(|source| ThemeError::Io {
            theme: id.to_owned(),
            file: "theme.toml".to_owned(),
            source,
        })?;
        let text = std::str::from_utf8(&bytes).map_err(|e| ThemeError::Parse {
            theme: id.to_owned(),
            message: e.to_string(),
        })?;
        let manifest = Manifest::parse(text.trim_start_matches('\u{feff}')).map_err(|message| {
            ThemeError::Parse {
                theme: id.to_owned(),
                message,
            }
        })?;
        Theme::from_manifest(id, manifest, root, bundled)
    }

    pub fn from_manifest(
        id: &str,
        m: Manifest,
        root: Arc<ThemeRoot>,
        bundled: bool,
    ) -> Result<Theme, ThemeError> {
        let mut problems: Vec<String> = Vec::new();
        let name = if m.name.trim().is_empty() {
            id.to_owned()
        } else {
            m.name.trim().to_owned()
        };
        let dark = m.ui.base == BaseMode::Dark;
        let origin = Origin::Theme(id.to_owned());

        if !(0.5..=3.0).contains(&m.ui.font_scale) {
            problems.push(format!(
                "[ui] font_scale {} is outside 0.5..3",
                m.ui.font_scale
            ));
        }

        let faces = m
            .cards
            .as_ref()
            .and_then(|c| build_faces(id, &root, c, dark, &mut problems))
            .map(|spec| Item {
                id: id.to_owned(),
                label: name.clone(),
                origin: origin.clone(),
                spec,
            });

        let backs = m
            .back
            .as_ref()
            .map(|b| build_backs(id, &name, &root, b, dark, &mut problems))
            .unwrap_or_default();

        let cell = m
            .cell
            .as_ref()
            .and_then(|c| build_cell(id, &root, c, dark, &mut problems))
            .map(|spec| Item {
                id: id.to_owned(),
                label: name.clone(),
                origin: origin.clone(),
                spec,
            });

        let background = m
            .table
            .as_ref()
            .and_then(|t| build_table(id, &root, t, &mut problems))
            .map(|spec| Item {
                id: id.to_owned(),
                label: name.clone(),
                origin: origin.clone(),
                spec,
            });

        if !problems.is_empty() {
            return Err(ThemeError::invalid(id, problems.join("; ")));
        }
        Ok(Theme {
            id: id.to_owned(),
            name,
            author: m.author,
            license: m.license,
            description: m.description,
            bundled,
            parts_only: m.parts_only,
            root,
            faces,
            backs,
            cell,
            background,
            ui: m.ui,
            anim: m.anim,
        })
    }
}

fn color(c: Option<HexColor>, default: Color32) -> Color32 {
    c.map_or(default, |c| c.0)
}

fn probe(
    id: &str,
    root: &Arc<ThemeRoot>,
    path: &str,
    problems: &mut Vec<String>,
) -> Option<ImageSource> {
    match ImageSource::probe(root, id, path) {
        Ok(s) => Some(s),
        Err(e) => {
            problems.push(e.to_string());
            None
        }
    }
}

fn parse_outline(s: &str, problems: &mut Vec<String>) -> Outline {
    match s.trim().to_ascii_lowercase().as_str() {
        "auto" => Outline::Auto,
        "none" => Outline::None,
        other => match HexColor::parse(other) {
            Ok(c) => Outline::Color(c),
            Err(e) => {
                problems.push(format!("[cards] outline: {e}"));
                Outline::None
            }
        },
    }
}

fn build_faces(
    id: &str,
    root: &Arc<ThemeRoot>,
    c: &CardsSection,
    dark: bool,
    problems: &mut Vec<String>,
) -> Option<FacesSpec> {
    if !(0.0..=50.0).contains(&c.corner_radius) {
        problems.push(format!(
            "[cards] corner_radius {} is outside 0..50",
            c.corner_radius
        ));
    }
    if c.kind == Kind::Svg {
        let folder = c.folder.as_deref().unwrap_or("cards");
        return match super::svg::SvgDeck::open(root.clone(), folder, id) {
            Ok(deck) => Some(FacesSpec {
                kind: FacesKind::Svg(Arc::new(deck)),
                corner_percent: c.corner_radius,
            }),
            Err(e) => {
                problems.push(e);
                None
            }
        };
    }
    let image = match (c.kind, &c.image) {
        (Kind::Vector, _) | (Kind::Auto, None) => false,
        (Kind::Image, None) => {
            problems.push("[cards] kind = \"image\" needs `image`".into());
            return None;
        }
        _ => true,
    };
    if !image {
        let mut v = VectorStyle::defaults(dark);
        let o = &c.vector;
        v.four_color = o.four_color;
        v.face = color(o.face_color, v.face);
        v.border = color(o.border_color, v.border);
        v.red = color(o.red, v.red);
        v.black = color(o.black, v.black);
        v.blue = color(o.blue, v.blue);
        v.green = color(o.green, v.green);
        v.court = color(o.court_color, v.court);
        if let Some(a) = o.aspect {
            if a > 0.2 && a < 3.0 {
                v.aspect = a;
            } else {
                problems.push(format!("[cards.vector] aspect {a} is not sensible"));
            }
        }
        return Some(FacesSpec {
            kind: FacesKind::Vector(v),
            corner_percent: c.corner_radius,
        });
    }
    let path = c.image.as_deref()?;
    let src = probe(id, root, path, problems)?;
    if c.columns == 0 || c.rows == 0 {
        problems.push("[cards] columns and rows must be at least 1".into());
        return None;
    }
    let cw = c.card_width.unwrap_or(src.size[0] / c.columns);
    let ch = c.card_height.unwrap_or(src.size[1] / c.rows);
    if cw == 0 || ch == 0 {
        problems.push(format!(
            "[cards] sheet {}x{} is too small for {}x{} cards",
            src.size[0], src.size[1], c.columns, c.rows
        ));
        return None;
    }
    if u64::from(cw) * u64::from(c.columns) > u64::from(src.size[0])
        || u64::from(ch) * u64::from(c.rows) > u64::from(src.size[1])
    {
        problems.push(format!(
            "[cards] {}x{} cards of {cw}x{ch} do not fit in the {}x{} sheet",
            c.columns, c.rows, src.size[0], src.size[1]
        ));
        return None;
    }
    if c.columns < 13 || c.rows < 4 {
        problems.push("[cards] a sheet needs at least 13 columns and 4 rows".into());
        return None;
    }
    let mut suits = c.suit_order;
    suits.sort();
    if suits != super::card::Suit::ALL {
        problems.push("[cards] suit_order must list each suit exactly once".into());
    }
    let outline = parse_outline(&c.outline, problems);
    let layout = SheetLayout {
        sheet: src.size,
        columns: c.columns,
        rows: c.rows,
        card: [cw, ch],
        rank_order: c.rank_order,
        suit_order: c.suit_order,
    };
    Some(FacesSpec {
        kind: FacesKind::Image {
            src,
            layout,
            outline,
        },
        corner_percent: c.corner_radius,
    })
}

fn stem(path: &str) -> &str {
    let name = path.rsplit(['/', '\\']).next().unwrap_or(path);
    name.rsplit_once('.').map_or(name, |(s, _)| s)
}

fn build_backs(
    id: &str,
    name: &str,
    root: &Arc<ThemeRoot>,
    b: &BackSection,
    dark: bool,
    problems: &mut Vec<String>,
) -> Vec<BackItem> {
    let origin = Origin::Theme(id.to_owned());
    let use_image = match b.kind {
        Kind::Vector => false,
        Kind::Image => {
            if b.images.is_empty() {
                problems.push("[back] kind = \"image\" needs `images`".into());
            }
            true
        }
        Kind::Auto => !b.images.is_empty(),
        Kind::Svg => {
            problems.push(
                "[back] kind = \"svg\" is only for [cards]; list .svg files in `images`".into(),
            );
            !b.images.is_empty()
        }
    };
    if !use_image {
        let mut v = VectorBack::defaults(dark);
        v.color = color(b.color, v.color);
        v.pattern_color = color(b.pattern_color, v.pattern_color);
        match b.pattern.as_deref() {
            None | Some("lattice") => {}
            Some("stripes") => v.pattern = BackPattern::Stripes,
            Some("solid") => v.pattern = BackPattern::Solid,
            Some(o) => problems.push(format!(
                "[back] pattern `{o}` is unknown (lattice, stripes, solid)"
            )),
        }
        return vec![Item {
            id: id.to_owned(),
            label: name.to_owned(),
            origin,
            spec: BackSpec::Vector(v),
        }];
    }
    let mut out = Vec::new();
    for (i, path) in b.images.iter().enumerate() {
        let Some(src) = probe(id, root, path, problems) else {
            continue;
        };
        let (item_id, label) = if i == 0 {
            (id.to_owned(), name.to_owned())
        } else {
            (
                format!("{id}/{}", stem(path)),
                format!("{name} ({})", stem(path)),
            )
        };
        out.push(Item {
            id: item_id,
            label,
            origin: origin.clone(),
            spec: BackSpec::Image(src),
        });
    }
    out
}

fn build_cell(
    id: &str,
    root: &Arc<ThemeRoot>,
    c: &CellSection,
    dark: bool,
    problems: &mut Vec<String>,
) -> Option<CellSpec> {
    let image = match (c.kind, &c.image) {
        (Kind::Vector, _) | (Kind::Auto, None) => false,
        (Kind::Image, None) => {
            problems.push("[cell] kind = \"image\" needs `image`".into());
            return None;
        }
        (Kind::Svg, _) => {
            problems.push(
                "[cell] kind = \"svg\" is only for [cards]; give an .svg file as `image`".into(),
            );
            return None;
        }
        _ => true,
    };
    if !image {
        let default = if dark {
            Color32::from_rgba_unmultiplied(255, 255, 255, 70)
        } else {
            Color32::from_rgba_unmultiplied(0, 0, 0, 80)
        };
        return Some(CellSpec::Vector {
            color: color(c.color, default),
        });
    }
    let src = probe(id, root, c.image.as_deref()?, problems)?;
    if c.slots < 16 {
        problems.push("[cell] slots must be at least 16 (13 ranks, free, blocked, redeal)".into());
        return None;
    }
    for (n, s) in [
        ("free_slot", c.free_slot),
        ("blocked_slot", c.blocked_slot),
        ("redeal_slot", c.redeal_slot),
    ] {
        if s >= c.slots {
            problems.push(format!("[cell] {n} {s} is not below slots {}", c.slots));
            return None;
        }
    }
    if src.size[0] < c.slots {
        problems.push(format!("[cell] strip is narrower than {} slots", c.slots));
        return None;
    }
    Some(CellSpec::Image {
        strip: CellStrip {
            strip: src.size,
            slots: c.slots,
            free: c.free_slot,
            blocked: c.blocked_slot,
            redeal: c.redeal_slot,
        },
        src,
    })
}

fn build_table(
    id: &str,
    root: &Arc<ThemeRoot>,
    t: &TableSection,
    problems: &mut Vec<String>,
) -> Option<BackgroundSpec> {
    if t.tile_scale <= 0.0 || t.tile_scale > 16.0 {
        problems.push(format!(
            "[table] tile_scale {} is outside 0..16",
            t.tile_scale
        ));
    }
    let mode = match t.mode {
        TableMode::Auto => {
            if t.image.is_some() {
                TableMode::Tile
            } else if t.gradient.is_some() {
                TableMode::Gradient
            } else {
                TableMode::Solid
            }
        }
        m => m,
    };
    match mode {
        TableMode::Solid | TableMode::Auto => Some(BackgroundSpec::Solid(color(
            t.color,
            Color32::from_rgb(0x1b, 0x6b, 0x3a),
        ))),
        TableMode::Gradient => {
            let Some(g) = t.gradient else {
                problems
                    .push("[table] mode = \"gradient\" needs `gradient = [top, bottom]`".into());
                return None;
            };
            Some(BackgroundSpec::Gradient {
                top: g[0].0,
                bottom: g[1].0,
            })
        }
        TableMode::Tile | TableMode::Stretch | TableMode::Cover => {
            let Some(path) = t.image.as_deref() else {
                problems.push("[table] image modes need `image`".into());
                return None;
            };
            let src = probe(id, root, path, problems)?;
            Some(BackgroundSpec::Image {
                src,
                mode: match mode {
                    TableMode::Tile => ImageMode::Tile,
                    TableMode::Stretch => ImageMode::Stretch,
                    _ => ImageMode::Cover,
                },
                scale: t.tile_scale,
            })
        }
    }
}

// ---- plain image files from user folders ----------------------------------------------

/// Faces from a plain image: the C++ slicing (13x4, integer division), corners 15, auto outline.
pub fn faces_from_file(src: ImageSource, id: String, label: String) -> Result<FacesItem, String> {
    if src.size[0] < 13 || src.size[1] < 4 {
        return Err(format!(
            "{}x{} is too small for a 13x4 card sheet",
            src.size[0], src.size[1]
        ));
    }
    let layout = SheetLayout::classic(src.size);
    Ok(Item {
        id,
        label,
        origin: Origin::UserFile,
        spec: FacesSpec {
            kind: FacesKind::Image {
                src,
                layout,
                outline: Outline::Auto,
            },
            corner_percent: 15.0,
        },
    })
}

pub fn back_from_file(src: ImageSource, id: String, label: String) -> BackItem {
    Item {
        id,
        label,
        origin: Origin::UserFile,
        spec: BackSpec::Image(src),
    }
}

pub fn cell_from_file(src: ImageSource, id: String, label: String) -> Result<CellItem, String> {
    if src.size[0] < 16 {
        return Err("a cell strip must be at least 16 pixels wide".into());
    }
    Ok(Item {
        id,
        label,
        origin: Origin::UserFile,
        spec: CellSpec::Image {
            strip: CellStrip::classic(src.size),
            src,
        },
    })
}

pub fn background_from_file(src: ImageSource, id: String, label: String) -> BackgroundItem {
    Item {
        id,
        label,
        origin: Origin::UserFile,
        spec: BackgroundSpec::Image {
            src,
            mode: ImageMode::Tile,
            scale: 1.0,
        },
    }
}
