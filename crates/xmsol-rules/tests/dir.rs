use std::fs;
use xmsol_rules::*;

#[test]
fn directory_order_and_duplicates() {
    let dir = std::env::temp_dir().join(format!("xmsol-rules-test-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("sub.xml")).unwrap();
    let game = |name: &str, decks: i32| {
        format!("<xmsol><game name=\"{name}\" decks=\"{decks}\"><cell/></game></xmsol>")
    };
    fs::write(dir.join("standard.xml"), "<xmsol><game name=\"Same\" decks=\"1\"><cell/></game><game name=\"Std\"><cell/></game></xmsol>").unwrap();
    fs::write(dir.join("Mine.XML"), game("SAME", 2)).unwrap();
    fs::write(dir.join("notes.txt"), "ignored").unwrap();

    let games = load_dir(&dir).unwrap();
    // Mine.XML sorts before standard.xml; nothing is overridden or removed
    let names: Vec<_> = games.iter().map(|g| g.name.as_str()).collect();
    assert_eq!(names, ["SAME", "Same", "Std"]);
    // lookup is case-insensitive and returns the first match
    assert_eq!(find_game(&games, "same").unwrap().decks, 2);
    assert!(find_game(&games, "nope").is_none());

    // a bad file fails strict loading but not lenient loading
    fs::write(
        dir.join("bad.xml"),
        "<xmsol><game bogus=\"1\"><cell/></game></xmsol>",
    )
    .unwrap();
    assert!(load_dir(&dir).is_err());
    let (games, errors) = load_dir_lenient(&dir).unwrap();
    assert_eq!(games.len(), 3);
    assert_eq!(errors.len(), 1);
    assert!(errors[0].to_string().contains("bad.xml"));

    assert_eq!(load_path(dir.join("standard.xml")).unwrap().len(), 2);
    fs::remove_dir_all(&dir).unwrap();
}
