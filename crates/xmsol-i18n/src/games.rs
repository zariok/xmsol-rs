//! Hand-written guides for popular games: `assets/help/<language>/games/<slug>.md`, where the
//! slug is the game name in lower case with every run of other characters turned into `-`
//! ("Baker's Dozen" → `baker-s-dozen`). Languages without a guide show the English one.

use crate::FALLBACK_LOCALE;

macro_rules! game_guides {
    ($($loc:literal: [$($slug:literal),* $(,)?]),* $(,)?) => {
        &[$($(($loc, $slug, include_str!(concat!("../../../assets/help/", $loc, "/games/", $slug, ".md")))),*),*]
    };
}

/// Guides compiled into the binary: `(locale, slug, markdown)`.
pub const GAME_GUIDES: &[(&str, &str, &str)] = game_guides!(
    "en": [
        "baker-s-dozen", "baker-s-game", "bisley", "black-hole", "canfield", "eight-off",
        "flower-garden", "forty-thieves-1", "four-seasons", "freecell", "gaps", "golf",
        "grandmother-s-clock", "king-albert", "klondike", "klondike-3", "la-belle-lucie",
        "penguin", "pyramid", "russian-solitaire", "scorpion-ii", "simple-simon",
        "spider-two-suits", "tower-of-hanoi", "yukon",
    ],
);

/// File name stem of a game's guide.
pub fn game_slug(name: &str) -> String {
    let mut out = String::new();
    for c in name.chars() {
        if c.is_alphanumeric() {
            out.extend(c.to_lowercase());
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
    }
    out.trim_end_matches('-').to_owned()
}

/// The guide of `game` in `language` (primary subtag is enough), else in English.
pub fn game_guide(language: &str, game: &str) -> Option<&'static str> {
    let primary = language
        .split(['-', '_'])
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    let slug = game_slug(game);
    let find = |loc: &str| {
        GAME_GUIDES
            .iter()
            .find(|g| g.0 == loc && g.1 == slug)
            .map(|g| g.2)
    };
    find(&primary).or_else(|| find(FALLBACK_LOCALE))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slugs() {
        assert_eq!(game_slug("Baker's Dozen"), "baker-s-dozen");
        assert_eq!(game_slug("Forty Thieves 1"), "forty-thieves-1");
        assert_eq!(game_slug("  Odd -- Name! "), "odd-name");
    }

    #[test]
    fn every_guide_file_is_bundled() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/help");
        for loc in std::fs::read_dir(&dir).unwrap() {
            let games = loc.unwrap().path().join("games");
            let Ok(files) = std::fs::read_dir(&games) else {
                continue;
            };
            let loc = games
                .parent()
                .unwrap()
                .file_name()
                .unwrap()
                .to_string_lossy()
                .into_owned();
            for f in files {
                let stem = f
                    .unwrap()
                    .path()
                    .file_stem()
                    .unwrap()
                    .to_string_lossy()
                    .into_owned();
                assert!(
                    GAME_GUIDES.iter().any(|g| g.0 == loc && g.1 == stem),
                    "{loc}/games/{stem}.md is not listed in GAME_GUIDES"
                );
            }
        }
    }

    #[test]
    fn czech_falls_back_to_english() {
        assert_eq!(game_guide("cs", "Klondike"), game_guide("en", "Klondike"));
        assert!(game_guide("en", "Klondike").is_some());
        assert!(game_guide("en", "No Such Game").is_none());
    }
}
