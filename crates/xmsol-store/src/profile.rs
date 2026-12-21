//! Player profile: game log, saved unfinished games and statistics.
//!
//! See `PROFILE_FORMAT.md` in the crate root for the JSON schema.
//!
//! # Persistence model
//!
//! A [`Profile`] opened or created with a path is *write-through*: every
//! mutating method (`record_game`, `save_position`, `take_position`, ...)
//! updates memory and then atomically rewrites the file. If the write fails
//! the error is returned and the in-memory state keeps the change (call
//! [`Profile::save`] again to retry). A profile made with
//! [`Profile::in_memory`] never touches the disk.

use crate::atomic::write_atomic;
use crate::error::{Result, StoreError};
use crate::stats::{AllStats, BestScore, GameStats, StatsConfig, compute_all, compute_best};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use time::OffsetDateTime;

/// Value of the `format` field.
pub const FORMAT_NAME: &str = "xmsol-profile";
/// Highest profile version this build reads and the one it writes.
pub const PROFILE_VERSION: u32 = 1;
/// The legacy format stores name ids in 16 bits.
pub(crate) const MAX_NAMES: usize = 0x10000;

fn clamp_u8(v: i64) -> u8 {
    v.clamp(0, 255) as u8
}
fn clamp_u16(v: i64) -> u16 {
    v.clamp(0, 65535) as u16
}

/// One finished or abandoned game (`TgameStatRec`). Counters are saturated to
/// the original's field widths (`toByte` / `toWord` in save.cpp).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct GameRecord {
    /// Game (rules) name, e.g. `"Klondike"`.
    pub game: String,
    /// Deal number / shuffle seed.
    pub seed: u32,
    /// When the record was written.
    #[serde(with = "time::serde::rfc3339")]
    pub date: OffsetDateTime,
    /// Play time in seconds (saturates at 65535).
    pub time: u16,
    /// Number of moves (saturates at 65535).
    pub moves: u16,
    /// Whether the game was won.
    pub won: bool,
    /// Wrong-move counter (saturates at 255).
    pub wrong_move: u8,
    /// Redeal counter.
    pub redeal: u8,
    /// Undo counter.
    pub undo: u8,
    /// Unhidden-cards counter.
    pub unhide: u8,
    /// Cards on foundations ("done").
    pub done: u8,
}

impl Default for GameRecord {
    fn default() -> Self {
        GameRecord {
            game: String::new(),
            seed: 0,
            date: OffsetDateTime::UNIX_EPOCH,
            time: 0,
            moves: 0,
            won: false,
            wrong_move: 0,
            redeal: 0,
            undo: 0,
            unhide: 0,
            done: 0,
        }
    }
}

impl GameRecord {
    /// Empty record for `game`/`seed`, dated now.
    pub fn new(game: impl Into<String>, seed: u32) -> Self {
        GameRecord {
            game: game.into(),
            seed,
            date: OffsetDateTime::now_utc(),
            ..Default::default()
        }
    }

    /// Build a record from raw (possibly large) board counters, applying the
    /// same saturation as `TgameStatRec::init`. Date is now.
    #[allow(clippy::too_many_arguments)]
    pub fn from_counters(
        game: impl Into<String>,
        seed: u32,
        playtime: i64,
        moves: i64,
        won: bool,
        wrong_move: i64,
        redeal: i64,
        undo: i64,
        unhide: i64,
        done: i64,
    ) -> Self {
        GameRecord {
            game: game.into(),
            seed,
            date: OffsetDateTime::now_utc(),
            time: clamp_u16(playtime),
            moves: clamp_u16(moves),
            won,
            wrong_move: clamp_u8(wrong_move),
            redeal: clamp_u8(redeal),
            undo: clamp_u8(undo),
            unhide: clamp_u8(unhide),
            done: clamp_u8(done),
        }
    }
}

/// One move of a saved game (`TsavedMoveRec`): raw data, interpreted by the
/// engine. `move_rel` is the group delta against the previous move (0 for the
/// first move); the engine rebuilds undo groups from it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct SavedMove {
    /// Source cell index.
    pub src: u8,
    /// Destination cell index.
    pub dest: u8,
    /// Card index within the source cell.
    pub ind: u8,
    /// Group delta against the previous move.
    pub move_rel: u8,
}

/// An unfinished game that can be resumed.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct SavedGame {
    /// Game name, seed, counters at the time of saving.
    #[serde(flatten)]
    pub record: GameRecord,
    /// Full undo/redo history (all moves, including undone ones).
    pub history: Vec<SavedMove>,
}

/// A player profile.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Profile {
    /// Always [`FORMAT_NAME`].
    pub format: String,
    /// Schema version.
    pub version: u32,
    /// Display name of the player (new field, optional).
    pub player_name: String,
    /// All game names ever seen, in first-seen order.
    pub game_names: Vec<String>,
    /// Chronological game log.
    pub log: Vec<GameRecord>,
    /// Saved unfinished games, at most one per (game, seed).
    pub saved: Vec<SavedGame>,
    #[serde(skip)]
    path: Option<PathBuf>,
}

impl Default for Profile {
    fn default() -> Self {
        Profile {
            format: FORMAT_NAME.to_string(),
            version: PROFILE_VERSION,
            player_name: String::new(),
            game_names: Vec::new(),
            log: Vec::new(),
            saved: Vec::new(),
            path: None,
        }
    }
}

impl Profile {
    /// A profile that lives only in memory.
    pub fn in_memory() -> Self {
        Self::default()
    }

    /// Create a new empty profile file. Fails with
    /// [`StoreError::AlreadyExists`] if the file exists (like `CREATE_NEW`).
    pub fn create(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref();
        if path.exists() {
            return Err(StoreError::AlreadyExists(path.to_path_buf()));
        }
        let p = Profile {
            path: Some(path.to_path_buf()),
            ..Default::default()
        };
        p.save()?;
        Ok(p)
    }

    /// Open an existing JSON profile.
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref();
        let bytes = std::fs::read(path).map_err(|e| StoreError::io(path, e))?;
        let mut p = Self::from_json(&bytes)?;
        p.path = Some(path.to_path_buf());
        Ok(p)
    }

    /// Open the profile, creating an empty one if the file does not exist.
    pub fn open_or_create(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref();
        if path.exists() {
            Self::open(path)
        } else {
            Self::create(path)
        }
    }

    /// Parse profile JSON (no path attached).
    pub fn from_json(bytes: &[u8]) -> Result<Self> {
        #[derive(Deserialize)]
        struct Head {
            #[serde(default)]
            format: String,
            #[serde(default)]
            version: u32,
        }
        let head: Head = serde_json::from_slice(bytes)?;
        if head.format != FORMAT_NAME {
            return Err(StoreError::BadFormat(format!(
                "format field is {:?}, expected {FORMAT_NAME:?}",
                head.format
            )));
        }
        if head.version > PROFILE_VERSION {
            return Err(StoreError::UnsupportedVersion {
                found: head.version,
                supported: PROFILE_VERSION,
            });
        }
        let mut p: Profile = serde_json::from_slice(bytes)?;
        p.normalize();
        Ok(p)
    }

    /// Serialise to pretty JSON.
    pub fn to_json(&self) -> Result<Vec<u8>> {
        Ok(serde_json::to_vec_pretty(self)?)
    }

    /// Path of the backing file, if any.
    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    /// Attach (or change) the backing path without writing.
    pub fn set_path(&mut self, path: impl Into<PathBuf>) {
        self.path = Some(path.into());
    }

    /// Atomically write the profile to its path. Errors with
    /// [`StoreError::NoPath`] for in-memory profiles.
    pub fn save(&self) -> Result<()> {
        let path = self.path.as_ref().ok_or(StoreError::NoPath)?;
        write_atomic(path, &self.to_json()?)
    }

    /// Atomically write to a specific path (also makes it the backing path).
    pub fn save_as(&mut self, path: impl Into<PathBuf>) -> Result<()> {
        self.path = Some(path.into());
        self.save()
    }

    fn persist(&self) -> Result<()> {
        if self.path.is_some() {
            self.save()
        } else {
            Ok(())
        }
    }

    /// Make sure every game referenced by the log or saved games has an entry
    /// in `game_names`, and de-duplicate saved games by (game, seed).
    fn normalize(&mut self) {
        self.format = FORMAT_NAME.to_string();
        let mut names = std::mem::take(&mut self.game_names);
        let mut seen = std::collections::HashSet::new();
        names.retain(|n| seen.insert(n.clone()));
        for g in self
            .log
            .iter()
            .map(|r| &r.game)
            .chain(self.saved.iter().map(|s| &s.record.game))
        {
            if seen.insert(g.clone()) {
                names.push(g.clone());
            }
        }
        self.game_names = names;
        let mut keys = std::collections::HashSet::new();
        // Keep the last one for each key, like "delete then add".
        let mut kept: Vec<SavedGame> = Vec::new();
        for s in self.saved.drain(..).rev() {
            if keys.insert((s.record.game.clone(), s.record.seed)) {
                kept.push(s);
            }
        }
        kept.reverse();
        self.saved = kept;
    }

    fn ensure_name(&mut self, game: &str) -> Result<()> {
        if self.game_names.iter().any(|n| n == game) {
            return Ok(());
        }
        if self.game_names.len() >= MAX_NAMES {
            return Err(StoreError::TooManyNames);
        }
        self.game_names.push(game.to_string());
        Ok(())
    }

    /// Index of a game name (`getNameId`), or `None`.
    pub fn name_id(&self, game: &str) -> Option<usize> {
        self.game_names.iter().position(|n| n == game)
    }

    // ---- game log -------------------------------------------------------

    /// Append a game result (`saveGameStat`) and persist.
    pub fn record_game(&mut self, record: GameRecord) -> Result<()> {
        self.ensure_name(&record.game)?;
        self.log.push(record);
        self.persist()
    }

    // ---- saved positions ------------------------------------------------

    /// Save an unfinished game (`savePosition`). Replaces any existing save of
    /// the same (game, seed).
    pub fn save_position(&mut self, game: SavedGame) -> Result<()> {
        self.ensure_name(&game.record.game)?;
        self.saved
            .retain(|s| !(s.record.game == game.record.game && s.record.seed == game.record.seed));
        self.saved.push(game);
        self.persist()
    }

    /// Look at a saved game without removing it (`readPosition`).
    pub fn get_position(&self, game: &str, seed: u32) -> Option<&SavedGame> {
        self.saved
            .iter()
            .find(|s| s.record.game == game && s.record.seed == seed)
    }

    /// Remove and return a saved game (`readPosition` + `deletePosition`, as
    /// done at startup in the original). Persists only if something was
    /// removed.
    pub fn take_position(&mut self, game: &str, seed: u32) -> Result<Option<SavedGame>> {
        let Some(i) = self
            .saved
            .iter()
            .position(|s| s.record.game == game && s.record.seed == seed)
        else {
            return Ok(None);
        };
        let s = self.saved.remove(i);
        self.persist()?;
        Ok(Some(s))
    }

    /// Delete a saved game (`deletePosition`). Returns whether one existed.
    pub fn delete_position(&mut self, game: &str, seed: u32) -> Result<bool> {
        Ok(self.take_position(game, seed)?.is_some())
    }

    /// All saved games.
    pub fn positions(&self) -> &[SavedGame] {
        &self.saved
    }

    // ---- statistics -----------------------------------------------------

    /// Statistics for every known game plus totals (`readGameStat`).
    pub fn all_stats(&self, cfg: &StatsConfig) -> AllStats {
        compute_all(&self.game_names, &self.log, cfg)
    }

    /// Statistics for one game. A game never seen yields zeroed stats.
    pub fn stats_for(&self, game: &str, cfg: &StatsConfig) -> GameStats {
        let names = vec![game.to_string()];
        let log: Vec<GameRecord> = self
            .log
            .iter()
            .filter(|r| r.game == game)
            .cloned()
            .collect();
        compute_all(&names, &log, cfg)
            .games
            .pop()
            .unwrap_or_default()
    }

    /// What the last game of the log achieved, if it was won.
    pub fn win_report(&self, cfg: &StatsConfig) -> Option<crate::wins::WinReport> {
        crate::wins::win_report(&self.log, cfg)
    }

    /// Top-10 scores of one game (`bestScores`).
    pub fn best_scores(&self, game: &str, cfg: &StatsConfig) -> Vec<BestScore> {
        compute_best(game, &self.log, cfg)
    }
}

/// Switch to another profile file *without* the original's bug.
///
/// The C++ program let the user pick another `.xol` while a game was in
/// progress and later recorded that game's (abandoned) result into the *new*
/// profile. Call this instead: if `pending` is `Some` (typically the
/// in-progress game, unfinished with moves made, i.e. what `saveGameStat`
/// would log when starting a new game), it is first recorded in `current`
/// (and persisted), and only then is `new_path` opened (created if missing,
/// like `openUser`). The caller replaces its profile with the returned one and
/// must record all later results there.
///
/// If opening/creating the new profile fails, `current` still has the pending
/// record and the error is returned.
pub fn switch_profile(
    current: &mut Profile,
    pending: Option<GameRecord>,
    new_path: impl AsRef<Path>,
) -> Result<Profile> {
    if let Some(rec) = pending {
        current.record_game(rec)?;
    }
    Profile::open_or_create(new_path)
}

#[cfg(test)]
#[allow(clippy::field_reassign_with_default)]
mod tests {
    use super::*;
    use crate::stats::ScoreWeights;

    fn rec(game: &str, seed: u32, won: bool) -> GameRecord {
        let mut r = GameRecord::new(game, seed);
        r.won = won;
        r.time = 60;
        r.moves = 40;
        r.done = if won { 52 } else { 10 };
        r
    }

    fn cfg52() -> (ScoreWeights, fn(&str) -> Option<i32>) {
        (ScoreWeights::default(), |_| Some(52))
    }

    #[test]
    fn create_open_roundtrip() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("me.json");
        let mut prof = Profile::create(&p).unwrap();
        assert!(matches!(
            Profile::create(&p),
            Err(StoreError::AlreadyExists(_))
        ));
        prof.record_game(rec("Klondike", 5, true)).unwrap();
        prof.save_position(SavedGame {
            record: rec("Spider", 9, false),
            history: vec![SavedMove {
                src: 1,
                dest: 2,
                ind: 3,
                move_rel: 1,
            }],
        })
        .unwrap();
        let again = Profile::open(&p).unwrap();
        assert_eq!(again.log, prof.log);
        assert_eq!(again.saved, prof.saved);
        assert_eq!(again.game_names, vec!["Klondike", "Spider"]);
        // no stray temp file
        let n = std::fs::read_dir(d.path()).unwrap().count();
        assert_eq!(n, 1);
    }

    #[test]
    fn positions_replace_take_delete() {
        let mut p = Profile::in_memory();
        let mk = |t: u16| SavedGame {
            record: GameRecord {
                time: t,
                ..rec("K", 1, false)
            },
            history: vec![],
        };
        p.save_position(mk(1)).unwrap();
        p.save_position(mk(2)).unwrap();
        p.save_position(SavedGame {
            record: rec("K", 2, false),
            history: vec![],
        })
        .unwrap();
        assert_eq!(p.positions().len(), 2);
        assert_eq!(p.get_position("K", 1).unwrap().record.time, 2);
        assert_eq!(p.take_position("K", 1).unwrap().unwrap().record.time, 2);
        assert!(p.take_position("K", 1).unwrap().is_none());
        assert!(p.delete_position("K", 2).unwrap());
        assert!(!p.delete_position("K", 2).unwrap());
        assert!(p.positions().is_empty());
        // name stays known
        assert_eq!(p.name_id("K"), Some(0));
    }

    #[test]
    fn counters_saturate() {
        let r = GameRecord::from_counters("K", 1, 100_000, 70_000, true, 300, 255, -5, 1, 0);
        assert_eq!(
            (r.time, r.moves, r.wrong_move, r.redeal, r.undo),
            (65535, 65535, 255, 255, 0)
        );
    }

    #[test]
    fn stats_api() {
        let mut p = Profile::in_memory();
        p.record_game(rec("A", 1, true)).unwrap();
        p.record_game(rec("A", 2, false)).unwrap();
        p.record_game(rec("B", 3, false)).unwrap();
        let (w, f) = cfg52();
        let cfg = StatsConfig::new(w, &f);
        let a = p.stats_for("A", &cfg);
        assert_eq!((a.played, a.won, a.lost, a.percent), (2, 1, 1, 50));
        // won: 5200 + (5000-240)=9960 ; lost: 1000
        assert_eq!(a.score, (9960 + 1000) / 2);
        assert_eq!(a.score_won, 9960);
        let all = p.all_stats(&cfg);
        assert_eq!(all.games.len(), 2);
        assert_eq!(all.totals.played, 3);
        let best = p.best_scores("A", &cfg);
        assert_eq!(
            best.iter().map(|b| b.score).collect::<Vec<_>>(),
            vec![9960, 1000]
        );
        assert_eq!(p.stats_for("nope", &cfg).played, 0);
    }

    #[test]
    fn forward_compat_and_errors() {
        let json = br#"{"format":"xmsol-profile","version":1,"future":{"x":1},
            "log":[{"game":"Z","seed":3,"date":"2020-01-02T03:04:05Z","time":9,"extra":1}]}"#;
        let p = Profile::from_json(json).unwrap();
        assert_eq!(p.log[0].time, 9);
        assert_eq!(p.log[0].moves, 0);
        assert_eq!(p.game_names, vec!["Z"]); // normalised
        assert!(matches!(
            Profile::from_json(br#"{"format":"xmsol-profile","version":99}"#),
            Err(StoreError::UnsupportedVersion { found: 99, .. })
        ));
        assert!(matches!(
            Profile::from_json(br#"{"format":"other"}"#),
            Err(StoreError::BadFormat(_))
        ));
        assert!(Profile::from_json(b"{ not json").is_err());
        assert!(Profile::from_json(b"").is_err());
    }

    #[test]
    fn switch_profile_records_pending_in_old_profile() {
        let d = tempfile::tempdir().unwrap();
        let a = d.path().join("a.json");
        let b = d.path().join("b.json");
        let mut pa = Profile::create(&a).unwrap();
        let new = switch_profile(&mut pa, Some(rec("K", 7, false)), &b).unwrap();
        assert_eq!(Profile::open(&a).unwrap().log.len(), 1);
        assert!(new.log.is_empty());
        assert!(Profile::open(&b).unwrap().log.is_empty());
        // switching to an existing profile keeps its data
        let mut nb = new;
        nb.record_game(rec("K", 8, true)).unwrap();
        let back = switch_profile(&mut nb, None, &a).unwrap();
        assert_eq!(back.log.len(), 1);
        assert_eq!(Profile::open(&b).unwrap().log.len(), 1);
    }

    #[test]
    fn in_memory_save_errors() {
        assert!(matches!(
            Profile::in_memory().save(),
            Err(StoreError::NoPath)
        ));
    }
}
