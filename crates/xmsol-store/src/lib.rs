//! Persistence for the Rust port of XM Solitaire: application settings,
//! player profiles (game log, saved games, statistics) and importers for the
//! legacy `xmsol.ini` / `.xol` files.

mod atomic;
mod error;
mod profile;
mod settings;
mod stats;
mod wins;
mod xol;

pub use atomic::write_atomic;
pub use error::{Result, StoreError};
pub use profile::{
    FORMAT_NAME, GameRecord, PROFILE_VERSION, Profile, SavedGame, SavedMove, switch_profile,
};
pub use settings::{
    AnimSetting, Animations, AutoplayHighlight, CardSpacing, LastGame, Settings,
    WIN_FLIGHT_SECONDS_DEFAULT, WIN_FLIGHT_SECONDS_RANGE, WindowSettings, import_legacy_ini,
    parse_legacy_ini,
};
pub use stats::{
    AllStats, BestScore, GameStats, MAX_BEST, ScoreWeights, StatsConfig, Totals, calc_score,
    record_score,
};
pub use wins::{HARD_PERCENT, HARD_PLAYED, STREAK_MIN, WinGrade, WinReport, streaks, total_wins};
pub use xol::{ImportReport, import_xol, import_xol_file, import_xol_with_report};
