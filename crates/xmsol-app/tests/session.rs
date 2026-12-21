//! Game flow without a window: settings, restoring an unfinished game, logging results.

use xmsol_app::session::{Paths, Session, ThemeMode, load_games};
use xmsol_core::Board;
use xmsol_store::{Profile, Settings};

fn open(dir: &std::path::Path) -> Session {
    Session::open(Paths::in_dir(dir), true)
}

/// Make `n` legal moves with the engine API the UI uses.
fn play(board: &mut Board, n: usize) -> usize {
    let mut done = 0;
    for _ in 0..n {
        let moves = board.legal_moves();
        let Some(m) = moves.first() else { break };
        if board.drag(m.src, m.ind, m.dest) > 0 {
            done += 1;
        } else {
            break;
        }
    }
    board.take_events();
    done
}

#[test]
fn settings_and_prefs_round_trip() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = open(dir.path());
    assert!(s.warnings.is_empty(), "{:?}", s.warnings);
    s.settings.theme = "vector-dark".into();
    s.settings.mirror_x = true;
    s.settings.spacing.dx = 25;
    s.settings.window.width = 1111;
    s.settings.window.maximized = false;
    s.settings.language = "cs".into();
    s.set_theme_mode(ThemeMode::Light);
    s.save_at_exit();
    drop(s);

    let s = open(dir.path());
    assert_eq!(s.settings.theme, "vector-dark");
    assert!(s.settings.mirror_x);
    assert_eq!(s.settings.spacing.dx, 25);
    assert_eq!(s.settings.window.width, 1111);
    assert!(!s.settings.window.maximized);
    assert_eq!(s.settings.language, "cs");
    assert_eq!(s.theme_mode(), ThemeMode::Light);
}

#[test]
fn a_bad_settings_file_falls_back_to_defaults() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("settings.toml"), "garbage = = =").unwrap();
    let s = open(dir.path());
    assert_eq!(s.settings, Settings::default());
    assert_eq!(s.warnings.len(), 1);
}

#[test]
fn unfinished_game_is_saved_and_restored() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = open(dir.path());
    assert!(s.start_game("Klondike", Some(4242)));
    assert!(play(&mut s.board, 12) >= 5);
    s.board.set_playtime(77);
    let cells = s.board.cell_strings();
    let (moves, number, undo_pos) = (s.board.moves(), s.board.number(), s.board.undo_pos());
    assert!(s.in_progress());
    s.save_at_exit();
    assert_eq!(
        s.settings
            .last_game
            .as_ref()
            .map(|g| (g.game.as_str(), g.seed)),
        Some(("Klondike", 4242))
    );
    drop(s);

    let mut s = open(dir.path());
    assert!(s.settings.last_game.is_some());
    assert!(s.restore_last());
    assert_eq!(s.board.cell_strings(), cells);
    // (the score is recomputed by the engine's replay, which counts unhidden cards again)
    assert_eq!(
        (s.board.moves(), s.board.number(), s.board.undo_pos()),
        (moves, number, undo_pos)
    );
    assert_eq!(s.board.playtime(), 77);
    // the saved copy was taken out of the profile (as at the original's start-up)
    assert!(s.profile.positions().is_empty());
    assert!(s.settings.last_game.is_none());
}

#[test]
fn a_finished_or_untouched_game_is_not_saved() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = open(dir.path());
    s.start_game("Freecell", Some(1));
    s.save_at_exit();
    assert!(s.settings.last_game.is_none());
    assert!(s.profile.positions().is_empty());
    assert!(!s.restore_last());
}

#[test]
fn starting_a_new_game_logs_the_abandoned_one() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = open(dir.path());
    s.start_game("Klondike", Some(10));
    s.start_game("Freecell", Some(11)); // nothing played: no record
    assert!(s.profile.log.is_empty());
    assert!(play(&mut s.board, 3) > 0);
    s.new_game();
    assert_eq!(s.profile.log.len(), 1);
    let r = &s.profile.log[0];
    assert_eq!((r.game.as_str(), r.seed, r.won), ("Freecell", 11, false));
    assert!(r.moves > 0);
    // an unplayed deal is not logged again
    s.new_game_number(5);
    assert_eq!(s.profile.log.len(), 1);
    assert_eq!(s.board.number(), 5);
    // and it was written through to the file
    let on_disk = Profile::open(dir.path().join("Default.json")).unwrap();
    assert_eq!(on_disk.log.len(), 1);
}

#[test]
fn a_win_is_recorded_and_the_saved_copy_dropped() {
    let xml = r#"<xmsol><game name="Aces" rank="a"><foundation repeat="4"/><tableau repeat="4" count="1"/></game></xmsol>"#;
    let games = xmsol_rules::parse_str(xml, "test.xml").unwrap();
    let mut s = Session::new(
        Paths::in_dir(std::path::Path::new("unused")),
        Settings::default(),
        Profile::in_memory(),
        games,
        vec![],
        false,
    );
    assert!(s.start_game("Aces", Some(3)));
    s.board.set_playtime(30);
    s.board.fast_forward();
    let events = s.board.take_events();
    assert!(s.board.is_finished());
    assert!(s.handle_events(&events));
    assert_eq!(s.profile.log.len(), 1);
    let r = &s.profile.log[0];
    assert!(r.won);
    assert_eq!((r.game.as_str(), r.seed, r.time), ("Aces", 3, 30));
    // a finished game is neither saved nor counted again as abandoned
    assert!(!s.in_progress());
    s.new_game();
    assert_eq!(s.profile.log.len(), 1);
    let stats = s.stats();
    assert_eq!((stats.totals.played, stats.totals.won), (1, 1));
}

#[test]
fn switching_player_keeps_the_game_in_the_old_profile() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = open(dir.path());
    s.start_game("Klondike", Some(9));
    assert!(play(&mut s.board, 4) > 0);
    let other = dir.path().join("Other.json");
    s.switch_player(&other).unwrap();
    assert_eq!(s.settings.player.as_deref(), Some(other.as_path()));
    assert!(s.profile.log.is_empty());
    let old = Profile::open(dir.path().join("Default.json")).unwrap();
    assert_eq!(old.log.len(), 1);
    assert!(!old.log[0].won);
    // the new profile is used from now on and by the next start
    s.save_at_exit();
    drop(s);
    let s = open(dir.path());
    assert_eq!(s.profile.path().unwrap(), other.as_path());
}

#[test]
fn a_legacy_xol_profile_is_imported() {
    let dir = tempfile::tempdir().unwrap();
    let xol = dir.path().join("real.xol");
    std::fs::copy(
        concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../xmsol-store/tests/fixtures/real_default.xol"
        ),
        &xol,
    )
    .unwrap();
    let mut s = open(dir.path());
    s.switch_player(&xol).unwrap();
    assert_eq!(
        s.profile.path().unwrap().extension().unwrap(),
        "json",
        "converted next to the .xol"
    );
    assert!(!s.profile.log.is_empty());
}

#[test]
fn random_game_and_default_game() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = open(dir.path());
    assert!(s.start_default_game());
    assert_eq!(s.current_name().as_deref(), Some("Klondike"));
    let (games, warnings) = load_games(None);
    assert!(warnings.is_empty());
    assert_eq!(games.len(), s.games.len());
    let mut seen = std::collections::HashSet::new();
    for _ in 0..10 {
        assert!(s.random_game());
        seen.insert(s.current_name().unwrap());
    }
    assert!(seen.len() > 1);
}

#[test]
fn user_rules_are_added_and_bad_ones_reported() {
    let dir = tempfile::tempdir().unwrap();
    let rules = dir.path().join("user/rules");
    std::fs::create_dir_all(&rules).unwrap();
    std::fs::write(
        rules.join("mine.xml"),
        r#"<xmsol><game name="My Game"><foundation repeat="4"/><tableau repeat="4"/></game></xmsol>"#,
    )
    .unwrap();
    std::fs::write(
        rules.join("bad.xml"),
        "<xmsol><game><bogus/></game></xmsol>",
    )
    .unwrap();
    let s = open(dir.path());
    assert!(s.game_named("my game").is_some());
    assert_eq!(s.warnings.len(), 1);
}

#[test]
fn light_dark_preference_lives_in_settings_and_old_prefs_are_migrated() {
    let dir = tempfile::tempdir().unwrap();
    // a sidecar file of the previous version
    std::fs::write(dir.path().join("app-prefs.toml"), "theme_mode = \"dark\"\n").unwrap();
    let mut s = open(dir.path());
    assert_eq!(s.theme_mode(), ThemeMode::Dark);
    s.save_at_exit();
    assert!(!dir.path().join("app-prefs.toml").exists());
    let text = std::fs::read_to_string(dir.path().join("settings.toml")).unwrap();
    assert!(text.contains("theme_mode = \"dark\""), "{text}");
    drop(s);
    let mut s = open(dir.path());
    assert_eq!(s.theme_mode(), ThemeMode::Dark);
    // the settings value wins over a stale sidecar
    s.set_theme_mode(ThemeMode::Light);
    s.save_at_exit();
    std::fs::write(dir.path().join("app-prefs.toml"), "theme_mode = \"dark\"\n").unwrap();
    assert_eq!(open(dir.path()).theme_mode(), ThemeMode::Light);
}

#[test]
fn toolbar_layout_is_persisted() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = open(dir.path());
    assert!(s.settings.toolbar.is_none());
    s.settings.toolbar = Some(vec!["undo".into(), "|".into(), "options".into()]);
    s.save_at_exit();
    drop(s);
    let s = open(dir.path());
    assert_eq!(
        s.settings.toolbar.as_deref(),
        Some(&["undo".to_string(), "|".to_string(), "options".to_string()][..])
    );
}

#[test]
fn random_game_draws_from_the_boards_generator_like_the_original() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = open(dir.path());
    s.start_game("Klondike", Some(2024));
    for _ in 0..5 {
        // games[board.rand(games.len)], then newGame with the advanced seed
        let mut probe = s.board.clone();
        let idx = probe.rand(s.games.len() as u32) as usize;
        let seed = probe.seed();
        let name = s.games[idx].name.clone();
        assert!(s.random_game());
        assert_eq!(s.current_name().as_deref(), Some(name.as_str()));
        assert_eq!(s.board.number(), seed);
    }
}

#[test]
fn reload_and_last_game_use_the_current_seed() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = open(dir.path());
    s.start_game("Freecell", Some(77));
    let seed = s.board.seed();
    assert!(s.reload_game());
    assert_eq!(s.current_name().as_deref(), Some("Freecell"));
    assert_eq!(s.board.number(), seed);
    s.reload_rules();
    let last = s.games.last().unwrap().name.clone();
    assert!(s.last_game());
    assert_eq!(s.current_name().as_deref(), Some(last.as_str()));
}

#[test]
fn win_animation_setting_round_trips() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = open(dir.path());
    assert_eq!(s.settings.win_animation, "random");
    s.save_at_exit();
    drop(s);
    let mut s = open(dir.path());
    assert_eq!(s.settings.win_animation, "random");
    for v in ["none", "cascade", "random"] {
        s.settings.win_animation = v.into();
        s.save_at_exit();
        assert_eq!(open(dir.path()).settings.win_animation, v);
    }
    // an old settings file without the field gets the default
    std::fs::write(dir.path().join("settings.toml"), "game = \"Klondike\"\n").unwrap();
    assert_eq!(open(dir.path()).settings.win_animation, "random");
}
