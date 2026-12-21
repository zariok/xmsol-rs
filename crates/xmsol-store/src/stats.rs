//! Score formula and statistics, mirroring `calcScore` (game.cpp) and
//! `TplayerFile::readStat` / `statistics` / `bestScores` (save.cpp).
//!
//! All divisions are C `int` divisions (truncation toward zero), exactly as in
//! the original. Sums are held in `i64` so they cannot overflow where the C++
//! `int` could.

use crate::profile::GameRecord;
use serde::{Deserialize, Serialize};

/// Score weights (the `SCORE_*` globals in `xmsol.cpp`, user-configurable in
/// the original options dialog).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ScoreWeights {
    /// Penalty per undo (`SCORE_UNDO`, default 100).
    pub undo: i32,
    /// Penalty per wrong move (`SCORE_WRONG_MOVE`, default 20).
    pub wrong_move: i32,
    /// Penalty per redeal (`SCORE_REDEAL`, default 20).
    pub redeal: i32,
    /// Bonus per unhidden card (`SCORE_UNHIDE`, default 10).
    pub unhide: i32,
    /// Bonus per card on foundation (`SCORE_FOUNDATION`, default 100).
    pub foundation: i32,
    /// Win bonus numerator (`SCORE_BONUS`, default 5000).
    pub bonus: i32,
    /// Win time penalty per second (`SCORE_TIME`, default 4).
    pub time: i32,
}

impl Default for ScoreWeights {
    fn default() -> Self {
        ScoreWeights {
            undo: 100,
            wrong_move: 20,
            redeal: 20,
            unhide: 10,
            foundation: 100,
            bonus: 5000,
            time: 4,
        }
    }
}

/// Port of `calcScore`. `cards` is the total number of cards in the game
/// (`Tgame::cards`); 52 is the standard deck.
#[allow(clippy::too_many_arguments)]
pub fn calc_score(
    w: &ScoreWeights,
    unhide: i32,
    done: i32,
    redeal: i32,
    undo: i32,
    wrong: i32,
    time: i32,
    won: bool,
    cards: i32,
) -> i32 {
    let mut result = unhide * w.unhide + done * w.foundation
        - redeal * w.redeal
        - undo * w.undo
        - wrong * w.wrong_move;
    if won {
        result += (cards * w.bonus / 52 - time * w.time).max(0);
    }
    if cards != 0 {
        result = result * 52 / cards;
    }
    result
}

/// Score of one logged game given the game's card count.
pub fn record_score(w: &ScoreWeights, r: &GameRecord, cards: i32) -> i32 {
    calc_score(
        w,
        r.unhide as i32,
        r.done as i32,
        r.redeal as i32,
        r.undo as i32,
        r.wrong_move as i32,
        r.time as i32,
        r.won,
        cards,
    )
}

/// Inputs needed to evaluate scores: the weights and a lookup of how many
/// cards each game has (from the rules). Unknown games use 1 card, exactly as
/// `readStat` does (`g->cards=1`).
pub struct StatsConfig<'a> {
    /// Score weights.
    pub weights: ScoreWeights,
    /// Card-count lookup by game name.
    pub cards_of: &'a dyn Fn(&str) -> Option<i32>,
}

fn no_cards(_: &str) -> Option<i32> {
    None
}

impl Default for StatsConfig<'_> {
    fn default() -> Self {
        StatsConfig {
            weights: ScoreWeights::default(),
            cards_of: &no_cards,
        }
    }
}

impl<'a> StatsConfig<'a> {
    /// Config with the given weights and card lookup.
    pub fn new(weights: ScoreWeights, cards_of: &'a dyn Fn(&str) -> Option<i32>) -> Self {
        StatsConfig { weights, cards_of }
    }

    pub(crate) fn cards(&self, game: &str) -> i32 {
        (self.cards_of)(game).unwrap_or(1)
    }
}

/// Per-game statistics (`Tstat`). Averages are already divided as in the
/// original (`score`, `time`, `moves`, `score_won`, `time_won`, `moves_won`).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct GameStats {
    /// Game name.
    pub game: String,
    /// Games played.
    pub played: i64,
    /// Games won.
    pub won: i64,
    /// Games lost (`played - won`).
    pub lost: i64,
    /// `100 * won / played` (integer; 0 when never played).
    pub percent: i64,
    /// Average time per game in seconds.
    pub time: i64,
    /// Average moves per game.
    pub moves: i64,
    /// Average score per game.
    pub score: i64,
    /// Card count used for scoring.
    pub cards: i64,
    /// Latest play date, unix seconds (0 when never played). Note the original
    /// `amin(g->date, r->date)` is really a *maximum*.
    pub last_played: i64,
    /// Average score of won games.
    pub score_won: i64,
    /// Average time of won games (seconds).
    pub time_won: i64,
    /// Average moves of won games.
    pub moves_won: i64,
}

/// Totals over all games (`totalPlayed`, ...).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Totals {
    /// Games played.
    pub played: i64,
    /// Games won.
    pub won: i64,
    /// Total time in seconds.
    pub time: i64,
    /// Total moves.
    pub moves: i64,
}

impl Totals {
    /// Games lost.
    pub fn lost(&self) -> i64 {
        self.played - self.won
    }
    /// Winning percentage as printed by `statistics()` (`%.2f`).
    pub fn win_percent(&self) -> f64 {
        if self.played == 0 {
            0.0
        } else {
            100.0 * self.won as f64 / self.played as f64
        }
    }
    /// Total time in whole hours (`totalTime/3600`).
    pub fn hours(&self) -> i64 {
        self.time / 3600
    }
    /// Average time per game in seconds (`totalTime/n`); 0 if none played.
    pub fn time_per_game(&self) -> i64 {
        if self.played == 0 {
            0
        } else {
            self.time / self.played
        }
    }
    /// Average moves per game; 0 if none played.
    pub fn moves_per_game(&self) -> i64 {
        if self.played == 0 {
            0
        } else {
            self.moves / self.played
        }
    }
}

/// Result of [`crate::Profile::all_stats`].
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AllStats {
    /// One entry per known game name, in name-table order (includes games
    /// with zero plays, like the original `gameNames` list).
    pub games: Vec<GameStats>,
    /// Totals across all games.
    pub totals: Totals,
}

/// One row of the "best scores" table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BestScore {
    /// Computed score.
    pub score: i32,
    /// The log record that achieved it.
    pub record: GameRecord,
}

/// Number of best scores kept (`Mbest`).
pub const MAX_BEST: usize = 10;

#[derive(Default)]
struct Acc {
    played: i64,
    won: i64,
    score: i64,
    time: i64,
    moves: i64,
    date: i64,
    score_won: i64,
    time_won: i64,
    moves_won: i64,
}

fn finish(game: &str, cards: i32, a: &Acc) -> GameStats {
    let k = a.played;
    let mut s = GameStats {
        game: game.to_string(),
        played: a.played,
        won: a.won,
        cards: cards as i64,
        last_played: a.date,
        ..Default::default()
    };
    if k != 0 {
        s.score = a.score / k;
        s.time = a.time / k;
        s.moves = a.moves / k;
        s.percent = 100 * a.won / k;
    }
    if a.won != 0 {
        s.score_won = a.score_won / a.won;
        s.time_won = a.time_won / a.won;
        s.moves_won = a.moves_won / a.won;
    }
    s.lost = a.played - a.won;
    s
}

/// Port of the aggregation loop in `readStat`.
pub(crate) fn compute_all(names: &[String], log: &[GameRecord], cfg: &StatsConfig) -> AllStats {
    let mut accs: Vec<Acc> = names.iter().map(|_| Acc::default()).collect();
    let cards: Vec<i32> = names.iter().map(|n| cfg.cards(n)).collect();
    for r in log {
        let Some(i) = names.iter().position(|n| *n == r.game) else {
            continue; // `r->nameId<N` check
        };
        let a = &mut accs[i];
        let s = record_score(&cfg.weights, r, cards[i]) as i64;
        a.played += 1;
        a.score += s;
        if r.won {
            a.score_won += s;
            a.time_won += r.time as i64;
            a.moves_won += r.moves as i64;
            a.won += 1;
        }
        a.time += r.time as i64;
        a.moves += r.moves as i64;
        a.date = a.date.max(r.date.unix_timestamp());
    }
    let mut totals = Totals::default();
    let mut games = Vec::with_capacity(names.len());
    for (i, n) in names.iter().enumerate() {
        let a = &accs[i];
        totals.played += a.played;
        totals.won += a.won;
        totals.time += a.time;
        totals.moves += a.moves;
        games.push(finish(n, cards[i], a));
    }
    AllStats { games, totals }
}

/// Port of the best-score insertion in `readStat` (top [`MAX_BEST`], only
/// strictly positive scores qualify because empty slots hold score 0; ties go
/// after earlier equal scores).
pub(crate) fn compute_best(game: &str, log: &[GameRecord], cfg: &StatsConfig) -> Vec<BestScore> {
    let cards = cfg.cards(game);
    let mut best: [(i32, Option<&GameRecord>); MAX_BEST] = [(0, None); MAX_BEST];
    for r in log.iter().filter(|r| r.game == game) {
        let s = record_score(&cfg.weights, r, cards);
        let mut j = MAX_BEST as isize - 1;
        while j >= 0 {
            if s <= best[j as usize].0 {
                break;
            }
            j -= 1;
        }
        j += 1;
        if (j as usize) < MAX_BEST {
            let j = j as usize;
            for k in (j + 1..MAX_BEST).rev() {
                best[k] = best[k - 1];
            }
            best[j] = (s, Some(r));
        }
    }
    best.iter()
        .map_while(|(s, r)| {
            r.map(|r| BestScore {
                score: *s,
                record: r.clone(),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rec(game: &str, won: bool, time: u16, moves: u16, done: u8) -> GameRecord {
        let mut r = GameRecord::new(game, 1);
        r.won = won;
        r.time = time;
        r.moves = moves;
        r.done = done;
        r
    }

    #[test]
    fn calc_score_hand_computed() {
        let w = ScoreWeights::default();
        // 52 cards, lost: 5*10 + 20*100 - 2*20 - 1*100 - 3*20 = 50+2000-40-100-60 = 1850
        assert_eq!(calc_score(&w, 5, 20, 2, 1, 3, 100, false, 52), 1850);
        // won in 300s: bonus = 52*5000/52 - 300*4 = 5000-1200 = 3800; foundation 52*100.
        assert_eq!(calc_score(&w, 0, 52, 0, 0, 0, 300, true, 52), 5200 + 3800);
        // bonus clamps at 0
        assert_eq!(calc_score(&w, 0, 52, 0, 0, 0, 5000, true, 52), 5200);
        // 104 cards: bonus = 104*5000/52 = 10000; result scaled *52/104
        assert_eq!(
            calc_score(&w, 0, 104, 0, 0, 0, 0, true, 104),
            (104 * 100 + 10000) * 52 / 104
        );
        // negative truncates toward zero: -20*1 -> -20 *52/1 with cards=1 => -1040
        assert_eq!(calc_score(&w, 0, 0, 0, 0, 1, 0, false, 1), -1040);
        // cards == 0: no scaling
        assert_eq!(calc_score(&w, 0, 3, 0, 0, 0, 0, false, 0), 300);
    }

    #[test]
    fn aggregates_with_integer_division() {
        let names = vec!["A".to_string(), "B".to_string()];
        // cards=52 for both (cfg lookup).
        let f = |_: &str| Some(52);
        let cfg = StatsConfig::new(ScoreWeights::default(), &f);
        let mut r3 = rec("A", false, 10, 7, 1);
        r3.date = time::OffsetDateTime::from_unix_timestamp(2_000_000).unwrap();
        let mut r1 = rec("A", true, 100, 50, 52);
        r1.date = time::OffsetDateTime::from_unix_timestamp(5_000_000).unwrap();
        let mut r2 = rec("A", true, 200, 71, 52);
        r2.date = time::OffsetDateTime::from_unix_timestamp(1_000_000).unwrap();
        let log = vec![r1, r2, r3];
        let all = compute_all(&names, &log, &cfg);
        let a = &all.games[0];
        // scores: r1: 5200 + (5000-400)=9800; r2: 5200 + (5000-800)=9400; r3: 100
        assert_eq!(a.played, 3);
        assert_eq!(a.won, 2);
        assert_eq!(a.lost, 1);
        assert_eq!(a.percent, 66); // 100*2/3
        assert_eq!(a.score, (9800 + 9400 + 100) / 3); // 6433
        assert_eq!(a.time, 310 / 3); // 103
        assert_eq!(a.moves, 128 / 3); // 42
        assert_eq!(a.score_won, 9600);
        assert_eq!(a.time_won, 150);
        assert_eq!(a.moves_won, 60); // 121/2
        assert_eq!(a.last_played, 5_000_000);
        let b = &all.games[1];
        assert_eq!(b.played, 0);
        assert_eq!(b.percent, 0);
        assert_eq!(
            all.totals,
            Totals {
                played: 3,
                won: 2,
                time: 310,
                moves: 128
            }
        );
        assert_eq!(all.totals.hours(), 0);
        assert_eq!(all.totals.time_per_game(), 103);
        assert_eq!(all.totals.moves_per_game(), 42);
        assert!((all.totals.win_percent() - 66.6666).abs() < 0.001);
    }

    #[test]
    fn unknown_game_uses_one_card() {
        let names = vec!["A".to_string()];
        let cfg = StatsConfig::default();
        let log = vec![rec("A", false, 0, 0, 2)];
        // cards=1: 200 * 52 / 1
        assert_eq!(compute_all(&names, &log, &cfg).games[0].score, 10400);
    }

    #[test]
    fn records_with_unknown_names_are_skipped() {
        let names = vec!["A".to_string()];
        let log = vec![rec("Z", true, 1, 1, 1)];
        let all = compute_all(&names, &log, &StatsConfig::default());
        assert_eq!(all.totals.played, 0);
    }

    #[test]
    fn best_scores_order_ties_and_cap() {
        let f = |_: &str| Some(52);
        let cfg = StatsConfig::new(ScoreWeights::default(), &f);
        let mut log = Vec::new();
        // scores = done*100 for lost games; 12 records, plus zero & other game.
        for (i, d) in [3u8, 5, 5, 1, 9, 7, 2, 8, 4, 6, 10, 11].iter().enumerate() {
            let mut r = rec("A", false, 0, 0, *d);
            r.seed = i as u32;
            log.push(r);
        }
        log.push(rec("A", false, 0, 0, 0)); // score 0: never qualifies
        log.push(rec("B", false, 0, 0, 50));
        let best = compute_best("A", &log, &cfg);
        let scores: Vec<i32> = best.iter().map(|b| b.score).collect();
        assert_eq!(
            scores,
            vec![1100, 1000, 900, 800, 700, 600, 500, 500, 400, 300]
        );
        // tie: seed 1 (earlier) precedes seed 2
        assert_eq!(best[6].record.seed, 1);
        assert_eq!(best[7].record.seed, 2);
        assert!(compute_best("C", &log, &cfg).is_empty());
    }
}
