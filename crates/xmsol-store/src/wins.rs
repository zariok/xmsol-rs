//! What a win achieved: records, streaks and totals, worked out from the game log.

use crate::profile::GameRecord;
use crate::stats::{StatsConfig, record_score};

/// A streak shorter than this is not worth a mention.
pub const STREAK_MIN: usize = 3;

/// What the last entry of the log, a win, achieved.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct WinReport {
    /// Game name.
    pub game: String,
    /// The first win of this game.
    pub first: bool,
    /// Faster than every earlier win of this game; the earlier best time in seconds.
    pub best_time: Option<u16>,
    /// Fewer moves than every earlier win; the earlier fewest.
    pub best_moves: Option<u16>,
    /// A higher score than every earlier win; the earlier best.
    pub best_score: Option<i32>,
    /// Wins in a row over all games, this one included.
    pub streak: usize,
    /// The streak is longer than any before it.
    pub best_streak: bool,
    /// Wins of all games, this one included.
    pub total_wins: usize,
    /// Won without a single undo.
    pub no_undo: bool,
    /// Share of the earlier games of this kind that were won, in percent, once there are
    /// enough of them to tell ([`HARD_PLAYED`]).
    pub win_percent: Option<usize>,
}

/// Earlier games needed before a game counts as hard or easy.
pub const HARD_PLAYED: usize = 5;
/// A game won less often than this (percent) is hard.
pub const HARD_PERCENT: usize = 20;

/// How special a win is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum WinGrade {
    #[default]
    Ordinary,
    Good,
    Grand,
}

impl WinReport {
    /// A best time, number of moves or score, or the longest streak.
    pub fn record(&self) -> bool {
        self.best_time.is_some()
            || self.best_moves.is_some()
            || self.best_score.is_some()
            || self.best_streak
    }

    /// The game is seldom won.
    pub fn hard(&self) -> bool {
        self.win_percent.is_some_and(|p| p < HARD_PERCENT)
    }

    /// Records and hard games make a win grand; so do two smaller things together.
    pub fn grade(&self) -> WinGrade {
        let points = 2 * usize::from(self.record())
            + 2 * usize::from(self.hard())
            + usize::from(self.first)
            + usize::from(self.no_undo)
            + usize::from(self.streak >= 5);
        match points {
            0 => WinGrade::Ordinary,
            1 => WinGrade::Good,
            _ => WinGrade::Grand,
        }
    }
}

/// The current and the longest run of wins over all games of the log.
pub fn streaks(log: &[GameRecord]) -> (usize, usize) {
    let (mut run, mut best) = (0, 0);
    for r in log {
        run = if r.won { run + 1 } else { 0 };
        best = best.max(run);
    }
    (run, best)
}

/// Wins in the log.
pub fn total_wins(log: &[GameRecord]) -> usize {
    log.iter().filter(|r| r.won).count()
}

/// The report for the last entry of `log`; `None` if that is not a win.
pub(crate) fn win_report(log: &[GameRecord], cfg: &StatsConfig) -> Option<WinReport> {
    let (win, before) = log.split_last()?;
    if !win.won {
        return None;
    }
    let same: Vec<&GameRecord> = before.iter().filter(|r| r.game == win.game).collect();
    let wins: Vec<&GameRecord> = same.iter().copied().filter(|r| r.won).collect();
    let cards = cfg.cards(&win.game);
    let score = |r: &GameRecord| record_score(&cfg.weights, r, cards);
    let time = wins.iter().map(|r| r.time).min();
    let moves = wins.iter().map(|r| r.moves).min();
    let top = wins.iter().map(|r| score(r)).max();
    let (streak, _) = streaks(log);
    let (_, longest) = streaks(before);
    Some(WinReport {
        game: win.game.clone(),
        first: wins.is_empty(),
        best_time: time.filter(|&t| win.time < t),
        best_moves: moves.filter(|&m| win.moves < m),
        best_score: top.filter(|&s| score(win) > s),
        streak,
        best_streak: streak >= STREAK_MIN && streak > longest,
        total_wins: total_wins(log),
        no_undo: win.undo == 0,
        win_percent: (same.len() >= HARD_PLAYED).then(|| 100 * wins.len() / same.len()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Profile;

    fn game(name: &str, won: bool, time: u16, moves: u16, undo: u8) -> GameRecord {
        GameRecord {
            time,
            moves,
            won,
            undo,
            done: if won { 52 } else { 10 },
            ..GameRecord::new(name, 1)
        }
    }

    fn report(log: &[GameRecord]) -> Option<WinReport> {
        let cards = |_: &str| Some(52);
        win_report(log, &StatsConfig::new(Default::default(), &cards))
    }

    #[test]
    fn a_first_win_beats_no_records() {
        let r = report(&[game("Klondike", true, 200, 90, 2)]).unwrap();
        assert!(r.first && !r.record() && !r.no_undo);
        assert_eq!((r.streak, r.total_wins, r.best_streak), (1, 1, false));
        assert_eq!(r.grade(), WinGrade::Good);
    }

    #[test]
    fn records_count_only_against_wins_of_the_same_game() {
        let mut log = vec![
            game("Klondike", true, 200, 90, 1),
            game("Klondike", false, 20, 9, 1),
            game("Golf", true, 30, 20, 1),
            game("Klondike", true, 150, 95, 1),
        ];
        let r = report(&log).unwrap();
        assert_eq!((r.best_time, r.best_moves), (Some(200), None));
        assert!(r.best_score.is_some() && !r.first);
        assert_eq!(r.grade(), WinGrade::Grand);
        // equalling a record is not beating it (and the loss ends the streak)
        log.push(game("Golf", false, 5, 5, 1));
        log.push(game("Klondike", true, 150, 90, 1));
        let r = report(&log).unwrap();
        assert_eq!(
            (r.best_time, r.best_moves, r.best_score),
            (None, None, None)
        );
        assert_eq!(r.grade(), WinGrade::Ordinary);
    }

    #[test]
    fn streaks_run_over_all_games_and_break_on_a_loss() {
        let w = |n| game(n, true, 100, 50, 1);
        let mut log = vec![w("A"), w("B"), game("A", false, 1, 1, 0), w("A"), w("B")];
        assert_eq!(streaks(&log), (2, 2));
        assert!(!report(&log).unwrap().best_streak);
        log.push(w("A"));
        let r = report(&log).unwrap();
        assert_eq!((r.streak, r.best_streak, r.total_wins), (3, true, 5));
        log.push(game("A", false, 1, 1, 0));
        assert_eq!(streaks(&log), (0, 3));
        assert!(report(&log).is_none());
        assert_eq!(streaks(&[]), (0, 0));
    }

    #[test]
    fn a_seldom_won_game_is_hard() {
        let mut log = vec![game("A", false, 1, 1, 1); 6];
        log.push(game("A", true, 500, 500, 1));
        let r = report(&log).unwrap();
        assert!(r.hard());
        assert_eq!(r.grade(), WinGrade::Grand);
        assert!(!report(&log[3..]).unwrap().hard(), "too few games to tell");
    }

    #[test]
    fn the_profile_gives_the_report() {
        let mut p = Profile::in_memory();
        p.record_game(game("A", true, 9, 9, 0)).unwrap();
        assert!(p.win_report(&StatsConfig::default()).unwrap().no_undo);
    }
}
