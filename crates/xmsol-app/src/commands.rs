//! Menu / toolbar / keyboard commands and the keyboard shortcut table.

use std::collections::BTreeMap;

use egui::{Key, KeyboardShortcut, Modifiers};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Command {
    SelectGame,
    NewGame,
    NewGameNumber,
    RandomGame,
    ChangePlayer,
    Statistics,
    Options,
    Exit,
    Undo,
    Redo,
    UndoAll,
    RedoAll,
    FastForward,
    MirrorLr,
    MirrorUd,
    Spread,
    Tighten,
    ToggleToolbar,
    ToggleStatusBar,
    Refresh,
    ReloadGame,
    LastGame,
    NextFaces,
    PrevFaces,
    NextBack,
    PrevBack,
    NextCell,
    PrevCell,
    NextBackground,
    PrevBackground,
    Help,
    Rules,
    About,
}

impl Command {
    pub const ALL: [Command; 33] = [
        Command::SelectGame,
        Command::NewGame,
        Command::NewGameNumber,
        Command::RandomGame,
        Command::ChangePlayer,
        Command::Statistics,
        Command::Options,
        Command::Exit,
        Command::Undo,
        Command::Redo,
        Command::UndoAll,
        Command::RedoAll,
        Command::FastForward,
        Command::MirrorLr,
        Command::MirrorUd,
        Command::Spread,
        Command::Tighten,
        Command::ToggleToolbar,
        Command::ToggleStatusBar,
        Command::Refresh,
        Command::ReloadGame,
        Command::LastGame,
        Command::NextFaces,
        Command::PrevFaces,
        Command::NextBack,
        Command::PrevBack,
        Command::NextCell,
        Command::PrevCell,
        Command::NextBackground,
        Command::PrevBackground,
        Command::Help,
        Command::Rules,
        Command::About,
    ];

    /// Stable id used as the key in `Settings::shortcuts`.
    pub fn id(self) -> &'static str {
        match self {
            Command::SelectGame => "select_game",
            Command::NewGame => "new_game",
            Command::NewGameNumber => "new_game_number",
            Command::RandomGame => "random_game",
            Command::ChangePlayer => "change_player",
            Command::Statistics => "statistics",
            Command::Options => "options",
            Command::Exit => "exit",
            Command::Undo => "undo",
            Command::Redo => "redo",
            Command::UndoAll => "undo_all",
            Command::RedoAll => "redo_all",
            Command::FastForward => "fast_forward",
            Command::MirrorLr => "mirror_lr",
            Command::MirrorUd => "mirror_ud",
            Command::Spread => "spread",
            Command::Tighten => "tighten",
            Command::ToggleToolbar => "toggle_toolbar",
            Command::ToggleStatusBar => "toggle_statusbar",
            Command::Refresh => "refresh",
            Command::ReloadGame => "reload_game",
            Command::LastGame => "last_game",
            Command::NextFaces => "next_faces",
            Command::PrevFaces => "prev_faces",
            Command::NextBack => "next_back",
            Command::PrevBack => "prev_back",
            Command::NextCell => "next_cell",
            Command::PrevCell => "prev_cell",
            Command::NextBackground => "next_background",
            Command::PrevBackground => "prev_background",
            Command::Help => "help",
            Command::Rules => "rules",
            Command::About => "about",
        }
    }

    /// Toolbar glyph.
    pub fn icon(self) -> &'static str {
        match self {
            Command::NewGame => "\u{2795}",
            Command::SelectGame => "\u{1F0CF}",
            Command::NewGameNumber => "#",
            Command::RandomGame => "\u{1F500}",
            Command::ChangePlayer => "\u{1F464}",
            Command::Statistics => "\u{1F4CA}",
            Command::Options => "\u{2699}",
            Command::Exit => "\u{2716}",
            Command::Undo => "\u{21B6}",
            Command::Redo => "\u{21B7}",
            Command::UndoAll => "\u{23EE}",
            Command::RedoAll => "\u{23ED}",
            Command::FastForward => "\u{23E9}",
            Command::MirrorLr => "\u{2194}",
            Command::MirrorUd => "\u{2195}",
            Command::Spread => "\u{2B0D}",
            Command::Tighten => "\u{2B0C}",
            Command::Help => "\u{2753}",
            Command::Rules => "?",
            Command::About => "\u{2139}",
            Command::Refresh | Command::ReloadGame | Command::LastGame => "\u{21BB}",
            _ => "\u{25A3}",
        }
    }

    /// The legacy message id of the menu text.
    pub fn label_id(self) -> Option<u32> {
        Some(match self {
            Command::Exit => 201,
            Command::NewGame => 202,
            Command::SelectGame => 203,
            Command::Options => 206,
            Command::ChangePlayer => 207,
            Command::Undo => 209,
            Command::Redo => 210,
            Command::UndoAll => 211,
            Command::RedoAll => 212,
            Command::MirrorLr => 213,
            Command::MirrorUd => 214,
            Command::Help => 215,
            Command::Rules => 216,
            Command::About => 217,
            Command::Spread => 218,
            Command::Tighten => 219,
            Command::Refresh => 220,
            Command::ToggleToolbar => 221,
            Command::NextBack
            | Command::NextFaces
            | Command::NextCell
            | Command::NextBackground => 222,
            Command::PrevBack
            | Command::PrevFaces
            | Command::PrevCell
            | Command::PrevBackground => 223,
            Command::NewGameNumber => 226,
            Command::RandomGame => 227,
            Command::Statistics => 228,
            Command::ToggleStatusBar => 231,
            Command::FastForward => 232,
            Command::ReloadGame | Command::LastGame => return None,
        })
    }

    /// Display name for lists (shortcut editor, toolbar editor).
    pub fn label(self, tr: &crate::strings::Tr) -> String {
        let base = match self.label_id() {
            Some(id) => tr.id(id),
            None => match self {
                Command::ReloadGame => tr.s("app-cmd-reload", "Reload game"),
                _ => tr.s("app-cmd-last", "Last game"),
            },
        };
        let base = base.replace('&', "");
        let base = base
            .split('\t')
            .next()
            .unwrap_or("")
            .trim_end_matches('.')
            .to_owned();
        let group = match self {
            Command::NextFaces | Command::PrevFaces => Some(tr.id(402)),
            Command::NextBack | Command::PrevBack => Some(tr.id(403)),
            Command::NextCell | Command::PrevCell => Some(tr.id(408)),
            Command::NextBackground | Command::PrevBackground => Some(tr.id(404)),
            _ => None,
        };
        match group {
            Some(g) => format!("{}: {}", g.replace('&', ""), base),
            None => base,
        }
    }

    pub fn from_id(id: &str) -> Option<Command> {
        Command::ALL.into_iter().find(|c| c.id() == id)
    }

    /// The accelerator of the original (`IDR_ACCELERATOR` in xmsol.rc).
    pub fn default_shortcut(self) -> Option<&'static str> {
        Some(match self {
            Command::NextBack => "Ctrl+K",
            Command::PrevBack => "Ctrl+Shift+K",
            Command::NextBackground => "Ctrl+B",
            Command::PrevBackground => "Ctrl+Shift+B",
            Command::NextFaces => "Ctrl+N",
            Command::PrevFaces => "Ctrl+Shift+N",
            Command::NextCell => "Ctrl+L",
            Command::PrevCell => "Ctrl+Shift+L",
            Command::Undo => "Delete",
            Command::Spread => "Alt+Down",
            Command::Tighten => "Alt+Up",
            Command::RedoAll => "End",
            Command::UndoAll => "Home",
            Command::Redo => "Insert",
            Command::Rules => "F1",
            Command::NewGame => "F2",
            Command::SelectGame => "F3",
            Command::Refresh => "F5",
            Command::ReloadGame => "F7",
            Command::LastGame => "F8",
            _ => return None,
        })
    }
}

/// Parse text like `Ctrl+Shift+K`, `Alt+Down`, `F2`. `Ctrl` means the platform command key.
pub fn parse_shortcut(text: &str) -> Option<KeyboardShortcut> {
    let mut mods = Modifiers::NONE;
    let mut key = None;
    for part in text.split('+') {
        let part = part.trim();
        match part.to_ascii_lowercase().as_str() {
            "ctrl" | "control" | "cmd" | "command" => mods |= Modifiers::COMMAND,
            "shift" => mods |= Modifiers::SHIFT,
            "alt" | "option" => mods |= Modifiers::ALT,
            "" => return None,
            _ => {
                if key.is_some() {
                    return None;
                }
                key = Some(Key::from_name(part)?);
            }
        }
    }
    Some(KeyboardShortcut::new(mods, key?))
}

/// Separator entry of the toolbar item list.
pub const TOOLBAR_SEPARATOR: &str = "|";

/// The toolbar of the original (`tbb[]`), as command ids.
pub const DEFAULT_TOOLBAR: [&str; 12] = [
    "new_game",
    "select_game",
    "change_player",
    "|",
    "undo",
    "redo",
    "undo_all",
    "redo_all",
    "fast_forward",
    "|",
    "rules",
    "options",
];

/// Inverse of [`parse_shortcut`] (portable text, `Ctrl` for the command key).
pub fn format_shortcut(sc: &KeyboardShortcut) -> String {
    let mut s = String::new();
    if sc.modifiers.command || sc.modifiers.ctrl {
        s.push_str("Ctrl+");
    }
    if sc.modifiers.shift {
        s.push_str("Shift+");
    }
    if sc.modifiers.alt {
        s.push_str("Alt+");
    }
    s.push_str(sc.logical_key.name());
    s
}

/// The active shortcut table: defaults overridden by `Settings::shortcuts`.
#[derive(Clone, Debug, Default)]
pub struct Shortcuts {
    list: Vec<(Command, KeyboardShortcut)>,
}

impl Shortcuts {
    /// An override of `""` or `"none"` disables the shortcut; an unparsable one is ignored.
    pub fn new(overrides: &BTreeMap<String, String>) -> Shortcuts {
        let mut list = Vec::new();
        for c in Command::ALL {
            let text = match overrides.get(c.id()) {
                Some(t) if t.trim().is_empty() || t.trim().eq_ignore_ascii_case("none") => {
                    continue;
                }
                Some(t) => parse_shortcut(t)
                    .map(|_| t.as_str())
                    .or(c.default_shortcut()),
                None => c.default_shortcut(),
            };
            if let Some(sc) = text.and_then(parse_shortcut) {
                list.push((c, sc));
            }
        }
        // More specific shortcuts first, so Ctrl+Shift+K is not eaten by Ctrl+K.
        list.sort_by_key(|(_, sc)| {
            let m = sc.modifiers;
            std::cmp::Reverse(m.alt as u8 + m.shift as u8 + (m.command || m.ctrl) as u8)
        });
        Shortcuts { list }
    }

    pub fn get(&self, c: Command) -> Option<KeyboardShortcut> {
        self.list.iter().find(|(k, _)| *k == c).map(|(_, s)| *s)
    }

    pub fn all(&self) -> &[(Command, KeyboardShortcut)] {
        &self.list
    }

    /// The command whose shortcut is pressed now (consumes the key).
    pub fn poll(&self, ctx: &egui::Context) -> Option<Command> {
        if ctx.egui_wants_keyboard_input() {
            return None;
        }
        ctx.input_mut(|i| {
            self.list
                .iter()
                .find(|(_, sc)| i.consume_shortcut(sc))
                .map(|(c, _)| *c)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_and_format() {
        let sc = parse_shortcut("Ctrl+Shift+K").unwrap();
        assert_eq!(sc.logical_key, Key::K);
        assert!(sc.modifiers.shift && sc.modifiers.command);
        assert_eq!(format_shortcut(&sc), "Ctrl+Shift+K");
        assert_eq!(
            parse_shortcut("Alt+Down").unwrap().logical_key,
            Key::ArrowDown
        );
        assert_eq!(parse_shortcut("F2").unwrap().logical_key, Key::F2);
        assert!(parse_shortcut("Ctrl+").is_none());
        assert!(parse_shortcut("Ctrl+Nonsense").is_none());
        assert!(parse_shortcut("A+B").is_none());
    }

    #[test]
    fn defaults_and_overrides() {
        let mut o = BTreeMap::new();
        let s = Shortcuts::new(&o);
        assert_eq!(s.get(Command::Undo).unwrap().logical_key, Key::Delete);
        assert_eq!(s.get(Command::NewGame).unwrap().logical_key, Key::F2);
        assert!(s.get(Command::Exit).is_none());
        // Specific shortcuts come first.
        let pos = |c| s.all().iter().position(|(k, _)| *k == c).unwrap();
        assert!(pos(Command::PrevBack) < pos(Command::NextBack));
        o.insert("undo".into(), "Ctrl+Z".into());
        o.insert("new_game".into(), "none".into());
        o.insert("redo".into(), "garbage++".into());
        let s = Shortcuts::new(&o);
        assert_eq!(s.get(Command::Undo).unwrap().logical_key, Key::Z);
        assert!(s.get(Command::NewGame).is_none());
        assert_eq!(s.get(Command::Redo).unwrap().logical_key, Key::Insert);
    }

    #[test]
    fn ids_roundtrip() {
        for c in Command::ALL {
            assert_eq!(Command::from_id(c.id()), Some(c));
        }
    }

    #[test]
    fn default_toolbar_and_new_commands() {
        for id in DEFAULT_TOOLBAR {
            assert!(
                id == TOOLBAR_SEPARATOR || Command::from_id(id).is_some(),
                "{id}"
            );
        }
        assert_eq!(Command::ReloadGame.default_shortcut(), Some("F7"));
        assert_eq!(Command::LastGame.default_shortcut(), Some("F8"));
        // every command can be shown in lists and on a button
        let tr = crate::strings::Tr::new("en");
        for c in Command::ALL {
            assert!(!c.label(&tr).is_empty(), "{c:?}");
            assert!(!c.icon().is_empty());
        }
    }
}
