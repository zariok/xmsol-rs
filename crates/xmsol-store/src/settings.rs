//! Application settings (TOML in the OS config directory).
//!
//! Forward compatible: unknown keys are ignored and missing keys take their
//! default, so old and new builds can share a file. Writes are atomic.

use crate::atomic::write_atomic;
use crate::error::{Result, StoreError};
use crate::stats::ScoreWeights;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Default of [`Settings::win_flight_seconds`].
pub const WIN_FLIGHT_SECONDS_DEFAULT: u32 = 12;
/// Allowed range of [`Settings::win_flight_seconds`].
pub const WIN_FLIGHT_SECONDS_RANGE: std::ops::RangeInclusive<u32> = 3..=60;

/// Main window geometry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct WindowSettings {
    /// Left edge (`None` = let the OS place it).
    pub x: Option<i32>,
    /// Top edge.
    pub y: Option<i32>,
    /// Width in logical pixels.
    pub width: u32,
    /// Height in logical pixels.
    pub height: u32,
    /// Start maximised (the original defaulted to maximised).
    pub maximized: bool,
}

impl Default for WindowSettings {
    fn default() -> Self {
        WindowSettings {
            x: None,
            y: None,
            width: 800,
            height: 570,
            maximized: true,
        }
    }
}

/// Distances between overlapping cards in a column (`dx/dy/hdx/hdy`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct CardSpacing {
    /// Horizontal step of face-up cards (default 18).
    pub dx: i32,
    /// Vertical step of face-up cards (default 20).
    pub dy: i32,
    /// Horizontal step of face-down cards (default 6).
    pub hidden_dx: i32,
    /// Vertical step of face-down cards (default 7).
    pub hidden_dy: i32,
}

impl Default for CardSpacing {
    fn default() -> Self {
        CardSpacing {
            dx: 18,
            dy: 20,
            hidden_dx: 6,
            hidden_dy: 7,
        }
    }
}

/// One animation kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AnimSetting {
    /// Whether the animation plays.
    pub enabled: bool,
    /// Speed (original units, higher is faster).
    pub speed: i32,
}

impl AnimSetting {
    const fn new(enabled: bool, speed: i32) -> Self {
        AnimSetting { enabled, speed }
    }
}

impl Default for AnimSetting {
    fn default() -> Self {
        AnimSetting::new(true, 100)
    }
}

/// Animation settings per kind (defaults from `animation[]` in xmsol.cpp).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Animations {
    /// Right-click auto move (default speed 100).
    pub right_click: AnimSetting,
    /// Autoplay to foundations (200).
    pub autoplay: AnimSetting,
    /// Undo/redo (150).
    pub undo: AnimSetting,
    /// Stock deal (50).
    pub stock: AnimSetting,
    /// Pulse and sparkles on each auto-played card before it moves.
    pub autoplay_highlight: AutoplayHighlight,
}

/// Highlight shown on a card before autoplay moves it (not in the original).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AutoplayHighlight {
    /// Whether the pulse plays; off keeps the original autoplay animation.
    pub enabled: bool,
    /// Length of the pulse, in milliseconds.
    pub pulse_ms: i32,
    /// Time the card then takes to reach its pile, in milliseconds.
    pub move_ms: i32,
}

impl Default for AutoplayHighlight {
    fn default() -> Self {
        AutoplayHighlight {
            enabled: true,
            pulse_ms: 250,
            move_ms: 500,
        }
    }
}

impl Default for Animations {
    fn default() -> Self {
        Animations {
            right_click: AnimSetting::new(true, 100),
            autoplay: AnimSetting::new(true, 200),
            undo: AnimSetting::new(true, 150),
            stock: AnimSetting::new(true, 50),
            autoplay_highlight: AutoplayHighlight::default(),
        }
    }
}

/// Reference to the unfinished game to resume at startup (`gameNum`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LastGame {
    /// Game name.
    pub game: String,
    /// Deal number.
    pub seed: u32,
}

/// All persisted user settings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Current game (rules) name.
    pub game: String,
    /// Path to the player profile file.
    pub player: Option<PathBuf>,
    /// UI language code/name (empty = system default).
    pub language: String,
    /// Selected UI/table theme id.
    pub theme: String,
    /// Card face set; `None` follows the theme.
    pub card_face: Option<String>,
    /// Card back set; `None` follows the theme.
    pub card_back: Option<String>,
    /// Empty-cell (placeholder) set; `None` follows the theme.
    pub cell: Option<String>,
    /// Table background set; `None` follows the theme.
    pub background: Option<String>,
    /// Window geometry.
    pub window: WindowSettings,
    /// Show the toolbar.
    pub show_toolbar: bool,
    /// Show the status bar.
    pub show_statusbar: bool,
    /// Mirror the layout left-right (`flipx`).
    pub mirror_x: bool,
    /// Mirror the layout top-bottom (`flipy`).
    pub mirror_y: bool,
    /// Card overlap distances.
    pub spacing: CardSpacing,
    /// Animations.
    pub animations: Animations,
    /// Automatically play obvious moves (`globalAutoplay`).
    pub autoplay: bool,
    /// Score weights.
    pub scoring: ScoreWeights,
    /// Keyboard shortcuts: action id -> accelerator text (e.g. `"Ctrl+Z"`).
    /// Only overrides; actions not present use the app defaults.
    pub shortcuts: BTreeMap<String, String>,
    /// Light/dark preference on top of the theme: `theme` (what the theme asks for), `system`,
    /// `light` or `dark`.
    pub theme_mode: String,
    /// Toolbar buttons (command ids, `|` = separator); `None` = the app's default set.
    pub toolbar: Option<Vec<String>>,
    /// Animation played when a game is won: `random`, `none` or an animation id.
    pub win_animation: String,
    /// How long the butterflies, cranes and planes fly around before flying off, in seconds
    /// ([`WIN_FLIGHT_SECONDS_RANGE`]).
    pub win_flight_seconds: u32,
    /// Special wins (records, no undo, hard games) get a longer show.
    pub win_scale_show: bool,
    /// Offer every win animation at once instead of opening them with the number of wins.
    pub win_unlock_all: bool,
    /// Unfinished game to resume at startup, if any.
    pub last_game: Option<LastGame>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            game: String::new(),
            player: None,
            language: String::new(),
            theme: "default".to_string(),
            card_face: None,
            card_back: None,
            cell: None,
            background: None,
            window: WindowSettings::default(),
            show_toolbar: true,
            show_statusbar: true,
            mirror_x: false,
            mirror_y: false,
            spacing: CardSpacing::default(),
            animations: Animations::default(),
            autoplay: true,
            scoring: ScoreWeights::default(),
            shortcuts: BTreeMap::new(),
            theme_mode: "theme".to_string(),
            toolbar: None,
            win_animation: "random".to_string(),
            win_flight_seconds: WIN_FLIGHT_SECONDS_DEFAULT,
            win_scale_show: true,
            win_unlock_all: false,
            last_game: None,
        }
    }
}

impl Settings {
    /// `<config dir>/settings.toml` (e.g. `%APPDATA%\xmsol\config` on Windows).
    pub fn default_path() -> Result<PathBuf> {
        let dirs = directories::ProjectDirs::from("org", "xmsol", "xmsol")
            .ok_or(StoreError::NoConfigDir)?;
        Ok(dirs.config_dir().join("settings.toml"))
    }

    /// Parse TOML text.
    pub fn from_toml(text: &str) -> Result<Self> {
        Ok(toml::from_str(text)?)
    }

    /// Serialise to TOML text.
    pub fn to_toml(&self) -> Result<String> {
        Ok(toml::to_string_pretty(self)?)
    }

    /// Load from `path`; a missing file yields defaults, a malformed one is
    /// an error (the caller may then show a message and use defaults).
    pub fn load_from(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref();
        match std::fs::read_to_string(path) {
            Ok(t) => Self::from_toml(&t),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Settings::default()),
            Err(e) => Err(StoreError::io(path, e)),
        }
    }

    /// Atomically save to `path`.
    pub fn save_to(&self, path: impl AsRef<Path>) -> Result<()> {
        write_atomic(path.as_ref(), self.to_toml()?.as_bytes())
    }

    /// Load from the default OS location.
    pub fn load() -> Result<Self> {
        Self::load_from(Self::default_path()?)
    }

    /// Save to the default OS location.
    pub fn save(&self) -> Result<()> {
        self.save_to(Self::default_path()?)
    }
}

// ---- legacy INI import ---------------------------------------------------

/// C `atoi`-style lenient integer parse.
fn atoi(s: &str) -> i32 {
    let s = s.trim_start();
    let (neg, rest) = match s.as_bytes().first() {
        Some(b'-') => (true, &s[1..]),
        Some(b'+') => (false, &s[1..]),
        _ => (false, s),
    };
    let mut v: i64 = 0;
    for c in rest.bytes().take_while(u8::is_ascii_digit) {
        v = (v * 10 + (c - b'0') as i64).min(i32::MAX as i64);
    }
    (if neg { -v } else { v }) as i32
}

fn file_name_of(s: &str) -> Option<String> {
    let s = s.trim();
    if s.is_empty() {
        return None;
    }
    // Windows paths may be written on any platform.
    Some(s.rsplit(['\\', '/']).next().unwrap_or(s).to_string())
}

/// Parse the text of a legacy `xmsol.ini` (`[xmsol]` section written by
/// `writeini`). Unknown keys and the binary blobs (`keys`, `toolbar`,
/// `colWidth`, `colOrder`) are ignored; unspecified fields keep defaults.
///
/// Mapping: `top/left/width/height/maximized` -> `window`; `dx,dy,hdx,hdy` ->
/// `spacing`; `flipx/flipy` -> `mirror_*`; `toolbarOn/statusOn`;
/// `autoplay`; `score*` -> `scoring`; `anim*/speed*` -> `animations`;
/// `language`; `game`; `gameNum` (non-zero) + `game` -> `last_game`;
/// `player` -> `player`; `cards/back/bkgnd/cell` -> `card_face/card_back/
/// background/cell` (bare legacy file names such as `cards.png`, for the app
/// to map onto its own sets).
pub fn parse_legacy_ini(text: &str) -> Settings {
    let mut s = Settings::default();
    let mut in_section = false;
    let mut game_num = 0;
    for line in text.lines() {
        let line = line.trim_end_matches('\r').trim();
        if line.starts_with('[') {
            in_section = line.eq_ignore_ascii_case("[xmsol]");
            continue;
        }
        if !in_section || line.starts_with(';') {
            continue;
        }
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        let (k, v) = (k.trim(), v.trim());
        let n = atoi(v);
        match k {
            "top" => s.window.y = Some(n),
            "left" => s.window.x = Some(n),
            "width" => s.window.width = n.max(1) as u32,
            "height" => s.window.height = n.max(1) as u32,
            "maximized" => s.window.maximized = n != 0,
            "dx" => s.spacing.dx = n,
            "dy" => s.spacing.dy = n,
            "hdx" => s.spacing.hidden_dx = n,
            "hdy" => s.spacing.hidden_dy = n,
            "flipx" => s.mirror_x = n != 0,
            "flipy" => s.mirror_y = n != 0,
            "toolbarOn" => s.show_toolbar = n != 0,
            "statusOn" => s.show_statusbar = n != 0,
            "autoplay" => s.autoplay = n != 0,
            "scoreUndo" => s.scoring.undo = n,
            "scoreWrong" => s.scoring.wrong_move = n,
            "scoreRedeal" => s.scoring.redeal = n,
            "scoreUnhide" => s.scoring.unhide = n,
            "scoreDone" => s.scoring.foundation = n,
            "scoreTime" => s.scoring.time = n,
            "scoreBonus" => s.scoring.bonus = n,
            "animAuto" => s.animations.autoplay.enabled = n != 0,
            "speedAuto" => s.animations.autoplay.speed = n,
            "animUndo" => s.animations.undo.enabled = n != 0,
            "speedUndo" => s.animations.undo.speed = n,
            "animRclick" => s.animations.right_click.enabled = n != 0,
            "speedRclick" => s.animations.right_click.speed = n,
            "animStock" => s.animations.stock.enabled = n != 0,
            "speedStock" => s.animations.stock.speed = n,
            "gameNum" => game_num = n,
            "language" => s.language = v.to_string(),
            "game" => s.game = v.to_string(),
            "player" if !v.is_empty() => s.player = Some(PathBuf::from(v)),
            "cards" => s.card_face = file_name_of(v),
            "back" => s.card_back = file_name_of(v),
            "bkgnd" => s.background = file_name_of(v),
            "cell" => s.cell = file_name_of(v),
            _ => {}
        }
    }
    if game_num != 0 && !s.game.is_empty() {
        s.last_game = Some(LastGame {
            game: s.game.clone(),
            seed: game_num as u32,
        });
    }
    s
}

/// Read a legacy `xmsol.ini` file. (Settings stored in the Windows registry
/// are not imported.)
pub fn import_legacy_ini(path: impl AsRef<Path>) -> Result<Settings> {
    let path = path.as_ref();
    let bytes = std::fs::read(path).map_err(|e| StoreError::io(path, e))?;
    Ok(parse_legacy_ini(&String::from_utf8_lossy(&bytes)))
}

#[cfg(test)]
#[allow(clippy::field_reassign_with_default)]
mod tests {
    use super::*;

    #[test]
    fn win_flight_seconds_defaults_and_round_trips() {
        // settings saved before the option existed
        let old = Settings::from_toml("win_animation = \"butterflies\"\n").unwrap();
        assert_eq!(old.win_flight_seconds, WIN_FLIGHT_SECONDS_DEFAULT);
        assert!(WIN_FLIGHT_SECONDS_RANGE.contains(&WIN_FLIGHT_SECONDS_DEFAULT));
        let s = Settings {
            win_flight_seconds: 30,
            ..Settings::default()
        };
        let back = Settings::from_toml(&s.to_toml().unwrap()).unwrap();
        assert_eq!(back.win_flight_seconds, 30);
    }

    #[test]
    fn default_roundtrip() {
        let s = Settings::default();
        let t = s.to_toml().unwrap();
        assert_eq!(Settings::from_toml(&t).unwrap(), s);
    }

    #[test]
    fn full_roundtrip() {
        let mut s = Settings::default();
        s.game = "Klondike".into();
        s.player = Some(PathBuf::from("/x/me.json"));
        s.card_face = Some("classic".into());
        s.window = WindowSettings {
            x: Some(-5),
            y: Some(7),
            width: 1000,
            height: 700,
            maximized: false,
        };
        s.mirror_x = true;
        s.shortcuts.insert("undo".into(), "Ctrl+Z".into());
        s.last_game = Some(LastGame {
            game: "Spider".into(),
            seed: 42,
        });
        s.animations.stock.enabled = false;
        let back = Settings::from_toml(&s.to_toml().unwrap()).unwrap();
        assert_eq!(back, s);
    }

    #[test]
    fn unknown_ignored_missing_defaulted() {
        let s =
            Settings::from_toml("future_key = 1\ntheme = \"dark\"\n[window]\nwidth = 5\nnew = 2\n")
                .unwrap();
        assert_eq!(s.theme, "dark");
        assert_eq!(s.window.width, 5);
        assert_eq!(s.window.height, 570);
        assert!(s.show_toolbar);
    }

    #[test]
    fn malformed_is_error() {
        assert!(Settings::from_toml("theme = [").is_err());
        assert!(Settings::from_toml("theme = 3").is_err());
    }

    #[test]
    fn file_load_save_atomic() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("cfg/settings.toml");
        assert_eq!(Settings::load_from(&p).unwrap(), Settings::default());
        let mut s = Settings::default();
        s.theme = "x".into();
        s.save_to(&p).unwrap();
        s.theme = "y".into();
        s.save_to(&p).unwrap();
        assert_eq!(Settings::load_from(&p).unwrap().theme, "y");
        assert_eq!(std::fs::read_dir(p.parent().unwrap()).unwrap().count(), 1);
        std::fs::write(&p, "garbage = = =").unwrap();
        assert!(Settings::load_from(&p).is_err());
    }

    #[test]
    fn default_path_is_toml() {
        if let Ok(p) = Settings::default_path() {
            assert_eq!(p.file_name().unwrap(), "settings.toml");
        }
    }

    #[test]
    fn legacy_ini_import() {
        let ini = "[xmsol]\r\ntop=10\r\nleft=-20\r\nwidth=900\r\nheight=600\r\nmaximized=0\r\n\
dx=11\r\ndy=12\r\nhdx=3\r\nhdy=4\r\nflipx=1\r\nflipy=0\r\ntoolbarOn=0\r\nstatusOn=1\r\n\
autoplay=0\r\nscoreUndo=7\r\nscoreWrong=8\r\nscoreRedeal=9\r\nscoreUnhide=10\r\nscoreDone=11\r\n\
scoreTime=12\r\nscoreBonus=13\r\nanimAuto=0\r\nspeedAuto=201\r\nanimUndo=1\r\nspeedUndo=151\r\n\
animRclick=1\r\nspeedRclick=101\r\nanimStock=0\r\nspeedStock=51\r\ngameNum=777\r\nunknown=5\r\n\
language=Czech\r\ngame=Klondike\r\ncards=C:\\games\\cards.png\r\nback=back.png\r\nbkgnd=\r\n\
cell=cell.png\r\nplayer=C:\\p\\Default.xol\r\nkeys=0102ABCD\r\n[other]\r\ndx=99\r\n";
        let s = parse_legacy_ini(ini);
        assert_eq!(
            s.window,
            WindowSettings {
                x: Some(-20),
                y: Some(10),
                width: 900,
                height: 600,
                maximized: false
            }
        );
        assert_eq!(
            s.spacing,
            CardSpacing {
                dx: 11,
                dy: 12,
                hidden_dx: 3,
                hidden_dy: 4
            }
        );
        assert!(s.mirror_x && !s.mirror_y && !s.show_toolbar && s.show_statusbar && !s.autoplay);
        assert_eq!(
            s.scoring,
            ScoreWeights {
                undo: 7,
                wrong_move: 8,
                redeal: 9,
                unhide: 10,
                foundation: 11,
                time: 12,
                bonus: 13
            }
        );
        assert_eq!(
            s.animations.autoplay,
            AnimSetting {
                enabled: false,
                speed: 201
            }
        );
        assert_eq!(
            s.animations.undo,
            AnimSetting {
                enabled: true,
                speed: 151
            }
        );
        assert_eq!(
            s.animations.right_click,
            AnimSetting {
                enabled: true,
                speed: 101
            }
        );
        assert_eq!(
            s.animations.stock,
            AnimSetting {
                enabled: false,
                speed: 51
            }
        );
        assert_eq!(
            s.last_game,
            Some(LastGame {
                game: "Klondike".into(),
                seed: 777
            })
        );
        assert_eq!(s.language, "Czech");
        assert_eq!(s.card_face.as_deref(), Some("cards.png"));
        assert_eq!(s.card_back.as_deref(), Some("back.png"));
        assert_eq!(s.background, None);
        assert_eq!(s.cell.as_deref(), Some("cell.png"));
        assert_eq!(s.player, Some(PathBuf::from("C:\\p\\Default.xol")));
    }

    #[test]
    fn legacy_ini_file_and_garbage() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("xmsol.ini");
        std::fs::write(&p, b"\xff\xfe junk\n[xmsol]\nwidth=abc\ndx=-3x\n=\n").unwrap();
        let s = import_legacy_ini(&p).unwrap();
        assert_eq!(s.window.width, 1); // atoi("abc") = 0, clamped
        assert_eq!(s.spacing.dx, -3);
        assert!(import_legacy_ini(d.path().join("none.ini")).is_err());
        assert_eq!(parse_legacy_ini(""), Settings::default());
    }
}
