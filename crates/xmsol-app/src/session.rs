//! Game flow without any UI: settings, profile, rules, the board and the rules for recording,
//! saving and restoring games (what `newGame`, `saveAtExit`, `WinMain` of the original do).

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use xmsol_core::rules::GameDef;
use xmsol_core::saved::{SavedMove as CoreMove, SavedPosition};
use xmsol_core::score::{GameStatRec, ScoreParams};
use xmsol_core::{Board, Event};
use xmsol_store::{
    AllStats, GameRecord, LastGame, Profile, SavedGame, SavedMove, Settings, StatsConfig,
    WinReport, switch_profile,
};

/// The bundled rules (the original's `rules/standard.xml`).
pub const BUNDLED_RULES: &str = include_str!("../../../assets/rules/standard.xml");

/// Where everything lives. Tests point it at a temporary directory.
#[derive(Clone, Debug)]
pub struct Paths {
    pub settings_file: PathBuf,
    pub prefs_file: PathBuf,
    pub default_profile: PathBuf,
    /// `<config dir>/xmsol`: user themes, faces, ... and `rules/`.
    pub user_root: Option<PathBuf>,
}

impl Paths {
    pub fn system() -> Paths {
        let settings_file =
            Settings::default_path().unwrap_or_else(|_| PathBuf::from("settings.toml"));
        Paths {
            prefs_file: settings_file.with_file_name("app-prefs.toml"),
            settings_file,
            default_profile: dirs::data_dir()
                .unwrap_or_else(|| PathBuf::from("."))
                .join("xmsol")
                .join("Default.json"),
            user_root: crate::theme::default_user_root(),
        }
    }

    /// Everything below `dir` (tests).
    pub fn in_dir(dir: &Path) -> Paths {
        Paths {
            settings_file: dir.join("settings.toml"),
            prefs_file: dir.join("app-prefs.toml"),
            default_profile: dir.join("Default.json"),
            user_root: Some(dir.join("user")),
        }
    }

    pub fn user_rules_dir(&self) -> Option<PathBuf> {
        self.user_root.as_ref().map(|r| r.join("rules"))
    }
}

/// UI look-and-feel mode (the egui light/dark preference on top of a theme).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemeMode {
    /// Whatever the theme asks for.
    #[default]
    Theme,
    System,
    Light,
    Dark,
}

/// Old sidecar file with the light/dark preference; read once to migrate it into `Settings`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppPrefs {
    pub theme_mode: ThemeMode,
}

impl ThemeMode {
    pub fn as_str(self) -> &'static str {
        match self {
            ThemeMode::Theme => "theme",
            ThemeMode::System => "system",
            ThemeMode::Light => "light",
            ThemeMode::Dark => "dark",
        }
    }

    pub fn parse(s: &str) -> ThemeMode {
        match s {
            "system" => ThemeMode::System,
            "light" => ThemeMode::Light,
            "dark" => ThemeMode::Dark,
            _ => ThemeMode::Theme,
        }
    }
}

impl AppPrefs {
    pub fn load(path: &Path) -> AppPrefs {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|t| toml::from_str(&t).ok())
            .unwrap_or_default()
    }
}

/// Parse the bundled rules plus the user's `rules/*.xml` (bad user files are reported, not fatal).
pub fn load_games(user_dir: Option<&Path>) -> (Vec<GameDef>, Vec<String>) {
    let mut warnings = Vec::new();
    let mut games = xmsol_rules::parse_str(BUNDLED_RULES, "standard.xml")
        .expect("the bundled rules are valid (checked by tests)");
    if let Some(dir) = user_dir
        && dir.is_dir()
    {
        match xmsol_rules::load_dir_lenient(dir) {
            Ok((g, errs)) => {
                games.extend(g);
                warnings.extend(errs.iter().map(|e| e.to_string()));
            }
            Err(e) => warnings.push(e.to_string()),
        }
    }
    (games, warnings)
}

fn record_from_stat(name: &str, s: &GameStatRec) -> GameRecord {
    let mut r = GameRecord::new(name, s.seed);
    r.time = s.time;
    r.moves = s.moves;
    r.won = s.won != 0;
    r.wrong_move = s.wrong_move;
    r.redeal = s.redeal;
    r.undo = s.undo;
    r.unhide = s.unhide;
    r.done = s.done;
    r
}

fn stat_from_record(r: &GameRecord) -> GameStatRec {
    GameStatRec {
        seed: r.seed,
        time: r.time,
        moves: r.moves,
        won: r.won as u8,
        wrong_move: r.wrong_move,
        redeal: r.redeal,
        undo: r.undo,
        unhide: r.unhide,
        done: r.done,
    }
}

pub fn score_params(s: &Settings) -> ScoreParams {
    ScoreParams {
        undo: s.scoring.undo,
        wrong_move: s.scoring.wrong_move,
        redeal: s.scoring.redeal,
        unhide: s.scoring.unhide,
        foundation: s.scoring.foundation,
        bonus: s.scoring.bonus,
        time: s.scoring.time,
    }
}

pub struct Session {
    pub paths: Paths,
    pub settings: Settings,
    pub profile: Profile,
    pub games: Vec<GameDef>,
    pub board: Board,
    /// Problems worth showing to the user (bad files...), oldest first.
    pub warnings: Vec<String>,
    /// What the last win achieved.
    pub last_win: Option<WinReport>,
    /// False for throw-away sessions (screenshots, tests): nothing is written at exit.
    pub persist: bool,
}

impl Session {
    /// Load settings, preferences, player profile and rules from `paths`.
    pub fn open(paths: Paths, persist: bool) -> Session {
        let mut warnings = Vec::new();
        let settings = match Settings::load_from(&paths.settings_file) {
            Ok(s) => s,
            Err(e) => {
                warnings.push(e.to_string());
                Settings::default()
            }
        };
        let mut settings = settings;
        if settings.theme_mode == "theme" && paths.prefs_file.is_file() {
            settings.theme_mode = AppPrefs::load(&paths.prefs_file).theme_mode.as_str().into();
        }
        let profile_path = settings
            .player
            .clone()
            .unwrap_or_else(|| paths.default_profile.clone());
        let profile = if persist {
            match Profile::open_or_create(&profile_path) {
                Ok(p) => p,
                Err(e) => {
                    warnings.push(e.to_string());
                    Profile::in_memory()
                }
            }
        } else {
            Profile::in_memory()
        };
        let (games, w) = load_games(paths.user_rules_dir().as_deref());
        warnings.extend(w);
        Session::new(paths, settings, profile, games, warnings, persist)
    }

    pub fn new(
        paths: Paths,
        settings: Settings,
        profile: Profile,
        games: Vec<GameDef>,
        warnings: Vec<String>,
        persist: bool,
    ) -> Session {
        let mut board = Board::new();
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(12345);
        board.set_seed_global((nanos ^ (nanos >> 32)) as u32);
        let mut s = Session {
            paths,
            settings,
            profile,
            games,
            board,
            warnings,
            last_win: None,
            persist,
        };
        s.apply_options();
        s
    }

    pub fn theme_mode(&self) -> ThemeMode {
        ThemeMode::parse(&self.settings.theme_mode)
    }

    pub fn set_theme_mode(&mut self, m: ThemeMode) {
        self.settings.theme_mode = m.as_str().into();
    }

    /// Push the user options that influence the engine into the board.
    pub fn apply_options(&mut self) {
        self.board.options.global_autoplay = self.settings.autoplay;
        self.board.options.score = score_params(&self.settings);
    }

    pub fn game_named(&self, name: &str) -> Option<&GameDef> {
        xmsol_rules::find_game(&self.games, name)
    }

    pub fn current_name(&self) -> Option<String> {
        self.board.game().map(|g| g.rules.name.clone())
    }

    pub fn current_def(&self) -> Option<&GameDef> {
        let name = self.current_name()?;
        self.game_named(&name)
    }

    /// A game with moves made that is not finished (what `saveGameStat` / `saveAtExit` look at).
    pub fn in_progress(&self) -> bool {
        self.board.game().is_some()
            && !self.board.is_finished()
            && (self.board.moves() != 0 || self.board.redo_pos() != 0)
    }

    fn current_record(&self, won: Option<bool>) -> Option<GameRecord> {
        let name = self.current_name()?;
        let mut r = record_from_stat(&name, &self.board.stat_record());
        if let Some(w) = won {
            r.won = w;
        }
        Some(r)
    }

    fn warn(&mut self, e: impl std::fmt::Display) {
        self.warnings.push(e.to_string());
    }

    /// Record an abandoned game in the log (done before another game replaces it).
    pub fn abandon_current(&mut self) {
        if self.in_progress()
            && let Some(rec) = self.current_record(Some(false))
            && let Err(e) = self.profile.record_game(rec)
        {
            self.warn(e);
        }
    }

    /// Start `name`; `seed` `None` draws a new game number.
    pub fn start_game(&mut self, name: &str, seed: Option<u32>) -> bool {
        let Some(def) = self.game_named(name).cloned() else {
            return false;
        };
        self.abandon_current();
        match seed {
            Some(s) => self.board.new_game_with_seed(&def, s),
            None => {
                self.board.new_seed();
                self.board.new_game(&def);
            }
        }
        self.settings.game = def.name.clone();
        true
    }

    /// "New game": the same game, a new deal.
    pub fn new_game(&mut self) -> bool {
        match self.current_name() {
            Some(n) => self.start_game(&n, None),
            None => false,
        }
    }

    /// "New game number": the same game with a chosen deal.
    pub fn new_game_number(&mut self, seed: u32) -> bool {
        match self.current_name() {
            Some(n) => self.start_game(&n, Some(seed)),
            None => false,
        }
    }

    /// Reread the rules (the bundled ones and the user's `rules/` folder).
    pub fn reload_rules(&mut self) {
        let (games, warnings) = load_games(self.paths.user_rules_dir().as_deref());
        if !games.is_empty() {
            self.games = games;
        }
        self.warnings.extend(warnings);
    }

    /// `ID_RELOADGAME`: deal the current game again from the board's current seed.
    pub fn reload_game(&mut self) -> bool {
        let Some(name) = self.current_name() else {
            return false;
        };
        let seed = self.board.seed();
        self.start_game(&name, Some(seed))
    }

    /// `ID_LASTGAME`: the last game of the rules file (for rule authors).
    pub fn last_game(&mut self) -> bool {
        let Some(name) = self.games.last().map(|g| g.name.clone()) else {
            return false;
        };
        let seed = self.board.seed();
        self.start_game(&name, Some(seed))
    }

    /// `ID_RANDOM_GAME`: `games[board.rand(games.len)]`, dealt from the advanced seed.
    pub fn random_game(&mut self) -> bool {
        if self.games.is_empty() {
            return false;
        }
        let i = self.board.rand(self.games.len() as u32) as usize;
        let seed = self.board.seed();
        let name = self.games[i].name.clone();
        self.start_game(&name, Some(seed))
    }

    /// Look at the events of an action: a win is recorded in the log and the saved copy dropped.
    /// Returns true if the game was won.
    pub fn handle_events(&mut self, events: &[Event]) -> bool {
        let won = events.iter().any(|e| matches!(e, Event::Won));
        if won {
            self.on_won();
        }
        won
    }

    pub fn on_won(&mut self) {
        let Some(rec) = self.current_record(Some(true)) else {
            return;
        };
        let (game, seed) = (rec.game.clone(), rec.seed);
        if let Err(e) = self.profile.record_game(rec) {
            self.warn(e);
        }
        let cards = |name: &str| self.game_named(name).map(|g| g.card_count());
        let report = self
            .profile
            .win_report(&StatsConfig::new(self.settings.scoring, &cards));
        self.last_win = report;
        if let Err(e) = self.profile.delete_position(&game, seed) {
            self.warn(e);
        }
    }

    /// Save the unfinished game in the profile and remember it in the settings
    /// (`Tboard::saveAtExit`); then write the settings if this session persists.
    pub fn save_at_exit(&mut self) {
        self.settings.last_game = None;
        if self.in_progress() {
            let pos = self.board.save_position();
            let name = self.current_name().unwrap_or_default();
            let saved = SavedGame {
                record: record_from_stat(&name, &pos.stat),
                history: pos
                    .moves
                    .iter()
                    .map(|m| SavedMove {
                        src: m.src,
                        dest: m.dest,
                        ind: m.ind,
                        move_rel: m.move_rel,
                    })
                    .collect(),
            };
            match self.profile.save_position(saved) {
                Ok(()) => {
                    self.settings.last_game = Some(LastGame {
                        game: name,
                        seed: pos.stat.seed,
                    });
                }
                Err(e) => self.warn(e),
            }
        }
        if self.persist {
            if let Err(e) = self.settings.save_to(&self.paths.settings_file) {
                self.warn(e);
            }
            // migrated into settings.toml
            let _ = std::fs::remove_file(&self.paths.prefs_file);
        }
    }

    /// Resume the game of `settings.last_game` from the profile. False if there is none.
    pub fn restore_last(&mut self) -> bool {
        let Some(last) = self.settings.last_game.take() else {
            return false;
        };
        let Some(def) = self.game_named(&last.game).cloned() else {
            return false;
        };
        let saved = match self.profile.take_position(&def.name, last.seed) {
            Ok(Some(s)) => s,
            Ok(None) => return false,
            Err(e) => {
                self.warn(e);
                return false;
            }
        };
        let pos = SavedPosition {
            stat: stat_from_record(&saved.record),
            moves: saved
                .history
                .iter()
                .map(|m| CoreMove {
                    src: m.src,
                    dest: m.dest,
                    ind: m.ind,
                    move_rel: m.move_rel,
                })
                .collect(),
        };
        self.board.load_position(&def, &pos);
        self.settings.game = def.name.clone();
        true
    }

    /// Start the game of the settings (or Klondike / the first game) when nothing was restored.
    pub fn start_default_game(&mut self) -> bool {
        let name = if self.game_named(&self.settings.game).is_some() {
            self.settings.game.clone()
        } else if self.game_named("Klondike").is_some() {
            "Klondike".to_owned()
        } else if let Some(g) = self.games.first() {
            g.name.clone()
        } else {
            return false;
        };
        self.start_game(&name, None)
    }

    /// Change the player profile. The game in progress is first logged in the profile being
    /// left (so it is not counted for the new player). A `.xol` file of the original program
    /// is converted to a JSON profile next to it first.
    pub fn switch_player(&mut self, path: &Path) -> Result<(), String> {
        let mut target = path.to_path_buf();
        if path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("xol"))
        {
            target = path.with_extension("json");
            if !target.exists() {
                let mut imported = xmsol_store::import_xol_file(path).map_err(|e| e.to_string())?;
                imported.save_as(&target).map_err(|e| e.to_string())?;
            }
        }
        let pending = if self.in_progress() {
            self.current_record(Some(false))
        } else {
            None
        };
        let new = switch_profile(&mut self.profile, pending, &target).map_err(|e| e.to_string())?;
        self.profile = new;
        self.settings.player = Some(target);
        Ok(())
    }

    /// Statistics of the current profile.
    /// Fill the profile with made-up results (screenshots of the statistics dialogs).
    pub fn add_demo_records(&mut self) {
        let base = record_from_stat("Klondike", &self.board.stat_record()).date;
        let games = [
            "Klondike",
            "Freecell",
            "Spider Two Suits",
            "Pyramid",
            "Gaps",
            "Golf",
        ];
        let mut x = 12345u32;
        for i in 0..70u32 {
            x = x.wrapping_mul(1_103_515_245).wrapping_add(12345);
            let game = games[(x >> 16) as usize % games.len()];
            let won = (x >> 8).is_multiple_of(3);
            let rec = GameRecord {
                game: game.to_owned(),
                seed: x >> 4,
                date: base - time::Duration::hours(i64::from(i) * 19),
                time: (60 + (x >> 12) % 900) as u16,
                moves: (30 + (x >> 10) % 200) as u16,
                won,
                undo: ((x >> 6) % 4) as u8,
                unhide: 8,
                done: if won { 52 } else { ((x >> 3) % 40) as u8 },
                ..GameRecord::default()
            };
            let _ = self.profile.record_game(rec);
        }
    }

    /// The best results of `game` (`Mbest` rows), best first.
    pub fn best_scores(&self, game: &str) -> Vec<xmsol_store::BestScore> {
        let cards = |name: &str| self.game_named(name).map(|g| g.card_count());
        let cfg = StatsConfig::new(self.settings.scoring, &cards);
        self.profile.best_scores(game, &cfg)
    }

    /// The win animations open to the player.
    pub fn unlocks(&self) -> crate::win_anim::Unlocks {
        crate::win_anim::Unlocks {
            wins: xmsol_store::total_wins(&self.profile.log),
            all: self.settings.win_unlock_all,
        }
    }

    pub fn stats(&self) -> AllStats {
        let cards = |name: &str| self.game_named(name).map(|g| g.card_count());
        let cfg = StatsConfig::new(self.settings.scoring, &cards);
        self.profile.all_stats(&cfg)
    }
}
