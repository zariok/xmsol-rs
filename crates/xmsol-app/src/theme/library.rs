//! Theme discovery (bundled + user folders), item listing and selection resolution.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use egui::Color32;
use serde::{Deserialize, Serialize};

use super::bundled::{DEFAULT_THEME, bundled_themes};
use super::error::ThemeError;
use super::items::{
    BackItem, BackPattern, BackSpec, BackgroundItem, BackgroundSpec, CellItem, CellSpec, FacesItem,
    FacesKind, FacesSpec, Item, Origin, Theme, VectorBack, VectorStyle, back_from_file,
    background_from_file, cell_from_file, faces_from_file,
};
use super::source::{ImageSource, ThemeRoot, is_image_file};

/// Which part of a theme an item replaces.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ItemKind {
    Faces,
    Back,
    Cell,
    Background,
}

impl ItemKind {
    pub const ALL: [ItemKind; 4] = [
        ItemKind::Faces,
        ItemKind::Back,
        ItemKind::Cell,
        ItemKind::Background,
    ];

    /// Name of the user folder holding plain image files of this kind.
    pub fn folder(self) -> &'static str {
        match self {
            ItemKind::Faces => "faces",
            ItemKind::Back => "backs",
            ItemKind::Cell => "cells",
            ItemKind::Background => "backgrounds",
        }
    }
}

/// What the player chose. `theme` supplies everything not overridden; the other fields are
/// item ids (see [`ThemeLibrary::items`]) that replace one part, like the original's
/// separate Next/Previous menus. `None` = use the theme's own.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ThemeSelection {
    pub theme: String,
    pub faces: Option<String>,
    pub back: Option<String>,
    pub cell: Option<String>,
    pub background: Option<String>,
}

impl Default for ThemeSelection {
    fn default() -> Self {
        ThemeSelection {
            theme: DEFAULT_THEME.to_owned(),
            faces: None,
            back: None,
            cell: None,
            background: None,
        }
    }
}

impl ThemeSelection {
    pub fn item(&self, kind: ItemKind) -> Option<&str> {
        match kind {
            ItemKind::Faces => self.faces.as_deref(),
            ItemKind::Back => self.back.as_deref(),
            ItemKind::Cell => self.cell.as_deref(),
            ItemKind::Background => self.background.as_deref(),
        }
    }

    pub fn set_item(&mut self, kind: ItemKind, id: Option<String>) {
        match kind {
            ItemKind::Faces => self.faces = id,
            ItemKind::Back => self.back = id,
            ItemKind::Cell => self.cell = id,
            ItemKind::Background => self.background = id,
        }
    }

    /// Choose a whole theme and drop all overrides.
    pub fn with_theme(theme: &str) -> Self {
        ThemeSelection {
            theme: theme.to_owned(),
            ..Default::default()
        }
    }
}

/// A selectable entry for menus.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ItemInfo {
    pub id: String,
    pub label: String,
    pub origin: Origin,
}

/// A theme or file that was skipped, with a readable reason.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LoadIssue {
    pub what: String,
    pub message: String,
}

/// The effective look: a theme plus the chosen item for each part.
#[derive(Clone, Debug)]
pub struct ResolvedTheme {
    /// Theme providing UI visuals and animation settings.
    pub theme: Arc<Theme>,
    pub faces: Arc<FacesItem>,
    pub back: Arc<BackItem>,
    pub cell: Arc<CellItem>,
    pub background: Arc<BackgroundItem>,
    /// Things that could not be honoured (unknown ids, ...), already fallen back.
    pub warnings: Vec<String>,
}

#[derive(Debug)]
pub struct ThemeLibrary {
    user_root: Option<PathBuf>,
    themes: Vec<Arc<Theme>>,
    user_items: UserItems,
    issues: Vec<LoadIssue>,
}

#[derive(Debug, Default)]
struct UserItems {
    faces: Vec<FacesItem>,
    backs: Vec<BackItem>,
    cells: Vec<CellItem>,
    backgrounds: Vec<BackgroundItem>,
}

/// `<config dir>/xmsol` - holds `themes/`, `faces/`, `backs/`, `cells/`, `backgrounds/`.
pub fn default_user_root() -> Option<PathBuf> {
    dirs::config_dir().map(|d| d.join("xmsol"))
}

impl ThemeLibrary {
    /// Bundled themes plus everything found under `user_root`.
    pub fn new(user_root: Option<PathBuf>) -> ThemeLibrary {
        let mut lib = ThemeLibrary {
            user_root,
            themes: Vec::new(),
            user_items: UserItems::default(),
            issues: Vec::new(),
        };
        lib.rescan();
        lib
    }

    pub fn bundled_only() -> ThemeLibrary {
        ThemeLibrary::new(None)
    }

    pub fn user_root(&self) -> Option<&Path> {
        self.user_root.as_deref()
    }

    /// Re-read bundled data and the user folders.
    pub fn rescan(&mut self) {
        self.themes.clear();
        self.user_items = UserItems::default();
        self.issues.clear();

        for (id, root) in bundled_themes() {
            match Theme::load(id, Arc::new(root), true) {
                Ok(t) => self.themes.push(Arc::new(t)),
                // A broken bundled theme is a build bug; report it rather than crash.
                Err(e) => self.issues.push(LoadIssue {
                    what: format!("bundled theme {id}"),
                    message: e.to_string(),
                }),
            }
        }
        if let Some(root) = self.user_root.clone() {
            self.scan_user_themes(&root.join("themes"));
            for kind in ItemKind::ALL {
                self.scan_user_files(kind, &root.join(kind.folder()));
            }
        }
    }

    fn scan_user_themes(&mut self, dir: &Path) {
        let Some(entries) = read_sorted_dir(dir, &mut self.issues) else {
            return;
        };
        for p in entries {
            if !p.is_dir() || !p.join("theme.toml").is_file() {
                continue;
            }
            let dirname = p.file_name().and_then(|n| n.to_str()).unwrap_or("theme");
            let mut id = dirname.to_owned();
            if self.themes.iter().any(|t| t.id == id) {
                id = format!("{dirname}@user");
            }
            match Theme::load(&id, Arc::new(ThemeRoot::Dir(p.clone())), false) {
                Ok(t) => self.themes.push(Arc::new(t)),
                Err(e) => self.issues.push(LoadIssue {
                    what: p.display().to_string(),
                    message: e.to_string(),
                }),
            }
        }
    }

    fn scan_user_files(&mut self, kind: ItemKind, dir: &Path) {
        let Some(mut files) = read_sorted_dir(dir, &mut self.issues) else {
            return;
        };
        files.retain(|p| p.is_file() && is_image_file(p));
        // The original sorts by file name with a plain string compare.
        files.sort_by_cached_key(|a| stem_of(a));
        let root = Arc::new(ThemeRoot::Dir(dir.to_path_buf()));
        for p in files {
            let Some(file) = p.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            let stem = stem_of(&p);
            let id = format!("@{}/{stem}", kind.folder());
            let src = match ImageSource::probe(&root, &id, file) {
                Ok(s) => s,
                Err(e) => {
                    self.issues.push(LoadIssue {
                        what: p.display().to_string(),
                        message: e.to_string(),
                    });
                    continue;
                }
            };
            let label = stem.clone();
            let items = &mut self.user_items;
            let res: Result<(), String> = match kind {
                ItemKind::Faces => faces_from_file(src, id, label).map(|i| items.faces.push(i)),
                ItemKind::Back => {
                    items.backs.push(back_from_file(src, id, label));
                    Ok(())
                }
                ItemKind::Cell => cell_from_file(src, id, label).map(|i| items.cells.push(i)),
                ItemKind::Background => {
                    items.backgrounds.push(background_from_file(src, id, label));
                    Ok(())
                }
            };
            if let Err(message) = res {
                self.issues.push(LoadIssue {
                    what: p.display().to_string(),
                    message,
                });
            }
        }
    }

    /// A selection whose theme is parts-only becomes the default theme with that theme's
    /// cards and first back (unless the selection already picks its own).
    pub fn settle_parts_only(&self, sel: ThemeSelection) -> ThemeSelection {
        let Some(t) = self.theme(&sel.theme).filter(|t| t.parts_only) else {
            return sel;
        };
        ThemeSelection {
            theme: super::bundled::DEFAULT_THEME.to_owned(),
            faces: sel.faces.or_else(|| t.faces.as_ref().map(|f| f.id.clone())),
            back: sel.back.or_else(|| t.backs.first().map(|b| b.id.clone())),
            ..sel
        }
    }

    pub fn themes(&self) -> &[Arc<Theme>] {
        &self.themes
    }

    pub fn theme(&self, id: &str) -> Option<&Arc<Theme>> {
        self.themes.iter().find(|t| t.id == id)
    }

    /// Themes or files that failed validation, with reasons.
    pub fn issues(&self) -> &[LoadIssue] {
        &self.issues
    }

    /// All selectable items of a kind: theme-provided ones first (library order), then plain
    /// image files sorted by name.
    pub fn items(&self, kind: ItemKind) -> Vec<ItemInfo> {
        fn info<S>(i: &Item<S>) -> ItemInfo {
            ItemInfo {
                id: i.id.clone(),
                label: i.label.clone(),
                origin: i.origin.clone(),
            }
        }
        let mut out = Vec::new();
        for t in &self.themes {
            match kind {
                ItemKind::Faces => out.extend(t.faces.iter().map(info)),
                ItemKind::Back => out.extend(t.backs.iter().map(info)),
                ItemKind::Cell => out.extend(t.cell.iter().map(info)),
                ItemKind::Background => out.extend(t.background.iter().map(info)),
            }
        }
        match kind {
            ItemKind::Faces => out.extend(self.user_items.faces.iter().map(info)),
            ItemKind::Back => out.extend(self.user_items.backs.iter().map(info)),
            ItemKind::Cell => out.extend(self.user_items.cells.iter().map(info)),
            ItemKind::Background => out.extend(self.user_items.backgrounds.iter().map(info)),
        }
        out
    }

    /// The id after (`forward`) or before `current` in [`Self::items`], wrapping around:
    /// the original's Next / Previous menu commands. An unknown `current` starts at the ends.
    pub fn step_item(&self, kind: ItemKind, current: &str, forward: bool) -> Option<String> {
        let items = self.items(kind);
        if items.is_empty() {
            return None;
        }
        let n = items.len();
        let pos = items.iter().position(|i| i.id == current);
        let next = match (pos, forward) {
            (Some(p), true) => (p + 1) % n,
            (Some(p), false) => (p + n - 1) % n,
            (None, true) => 0,
            (None, false) => n - 1,
        };
        Some(items[next].id.clone())
    }

    /// The id that is effectively used for `kind` under `sel` (override or the theme's own).
    pub fn effective_item_id(&self, kind: ItemKind, sel: &ThemeSelection) -> Option<String> {
        let r = self.resolve(sel);
        Some(
            match kind {
                ItemKind::Faces => &r.faces.id,
                ItemKind::Back => &r.back.id,
                ItemKind::Cell => &r.cell.id,
                ItemKind::Background => &r.background.id,
            }
            .clone(),
        )
    }

    fn find_faces(&self, id: &str) -> Option<&FacesItem> {
        self.themes
            .iter()
            .filter_map(|t| t.faces.as_ref())
            .chain(&self.user_items.faces)
            .find(|i| i.id == id)
    }
    fn find_back(&self, id: &str) -> Option<&BackItem> {
        self.themes
            .iter()
            .flat_map(|t| t.backs.iter())
            .chain(&self.user_items.backs)
            .find(|i| i.id == id)
    }
    fn find_cell(&self, id: &str) -> Option<&CellItem> {
        self.themes
            .iter()
            .filter_map(|t| t.cell.as_ref())
            .chain(&self.user_items.cells)
            .find(|i| i.id == id)
    }
    fn find_background(&self, id: &str) -> Option<&BackgroundItem> {
        self.themes
            .iter()
            .filter_map(|t| t.background.as_ref())
            .chain(&self.user_items.backgrounds)
            .find(|i| i.id == id)
    }

    /// Resolve a selection. Never fails: unknown themes/items fall back (with a warning) to the
    /// theme's own part, then to built-in vector art.
    pub fn resolve(&self, sel: &ThemeSelection) -> ResolvedTheme {
        let mut warnings = Vec::new();
        let theme = match self.theme(&sel.theme) {
            Some(t) => t.clone(),
            None => {
                warnings.push(ThemeError::UnknownTheme(sel.theme.clone()).to_string());
                self.theme(DEFAULT_THEME)
                    .or_else(|| self.themes.first())
                    .cloned()
                    .unwrap_or_else(|| Arc::new(builtin_theme()))
            }
        };
        let dark = theme.dark_hint().unwrap_or(false);

        macro_rules! pick {
            ($kind:expr, $sel:expr, $find:ident, $own:expr, $fallback:expr) => {{
                let over = match $sel {
                    Some(id) => {
                        let f = self.$find(id).cloned();
                        if f.is_none() {
                            warnings.push(format!("unknown {} `{id}`", $kind.folder()));
                        }
                        f
                    }
                    None => None,
                };
                Arc::new(over.or($own).unwrap_or_else(|| $fallback))
            }};
        }

        let faces = pick!(
            ItemKind::Faces,
            sel.faces.as_deref(),
            find_faces,
            theme.faces.clone(),
            builtin_faces(dark)
        );
        let back = pick!(
            ItemKind::Back,
            sel.back.as_deref(),
            find_back,
            theme.backs.first().cloned(),
            builtin_back(dark)
        );
        let cell = pick!(
            ItemKind::Cell,
            sel.cell.as_deref(),
            find_cell,
            theme.cell.clone(),
            builtin_cell(dark)
        );
        let background = pick!(
            ItemKind::Background,
            sel.background.as_deref(),
            find_background,
            theme.background.clone(),
            builtin_background()
        );
        ResolvedTheme {
            theme,
            faces,
            back,
            cell,
            background,
            warnings,
        }
    }
}

fn stem_of(p: &Path) -> String {
    p.file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or_default()
        .to_owned()
}

fn read_sorted_dir(dir: &Path, issues: &mut Vec<LoadIssue>) -> Option<Vec<PathBuf>> {
    match std::fs::read_dir(dir) {
        Ok(rd) => {
            let mut v: Vec<PathBuf> = rd.filter_map(|e| e.ok().map(|e| e.path())).collect();
            v.sort();
            Some(v)
        }
        // A missing folder is normal (nothing dropped in yet).
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(source) => {
            issues.push(LoadIssue {
                what: dir.display().to_string(),
                message: ThemeError::Scan {
                    path: dir.to_path_buf(),
                    source,
                }
                .to_string(),
            });
            None
        }
    }
}

// ---- built-in fallbacks ------------------------------------------------------------------

fn builtin<S>(id: &str, spec: S) -> Item<S> {
    Item {
        id: id.to_owned(),
        label: "Built-in".to_owned(),
        origin: Origin::Theme("builtin".to_owned()),
        spec,
    }
}

pub(crate) fn builtin_faces(dark: bool) -> FacesItem {
    builtin(
        "@builtin",
        FacesSpec {
            kind: FacesKind::Vector(VectorStyle::defaults(dark)),
            corner_percent: 12.0,
        },
    )
}

pub(crate) fn builtin_back(dark: bool) -> BackItem {
    let mut v = VectorBack::defaults(dark);
    v.pattern = BackPattern::Lattice;
    builtin("@builtin", BackSpec::Vector(v))
}

pub(crate) fn builtin_cell(dark: bool) -> CellItem {
    let color = if dark {
        Color32::from_rgba_unmultiplied(255, 255, 255, 70)
    } else {
        Color32::from_rgba_unmultiplied(0, 0, 0, 80)
    };
    builtin("@builtin", CellSpec::Vector { color })
}

pub(crate) fn builtin_background() -> BackgroundItem {
    builtin(
        "@builtin",
        BackgroundSpec::Solid(Color32::from_rgb(0x1b, 0x6b, 0x3a)),
    )
}

fn builtin_theme() -> Theme {
    Theme {
        id: "@builtin".into(),
        name: "Built-in".into(),
        author: String::new(),
        license: String::new(),
        description: String::new(),
        bundled: true,
        parts_only: false,
        root: Arc::new(ThemeRoot::Bundled(&[])),
        faces: None,
        backs: Vec::new(),
        cell: None,
        background: None,
        ui: Default::default(),
        anim: Default::default(),
    }
}
