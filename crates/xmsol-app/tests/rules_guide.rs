//! The readable rules of every bundled game.

use xmsol_app::rules_guide::{guide_markdown, guide_sections};
use xmsol_app::strings::Tr;

fn games() -> Vec<xmsol_core::rules::GameDef> {
    xmsol_rules::parse_str(xmsol_app::session::BUNDLED_RULES, "standard.xml").unwrap()
}

#[test]
fn every_game_has_readable_rules_without_missing_messages() {
    let tr = Tr::new("en");
    for g in games() {
        let secs = guide_sections(&g, &tr);
        assert!(secs.len() >= 2, "{}: too few sections", g.name);
        assert!(!secs[0].lines.is_empty(), "{}: no goal", g.name);
        let md = guide_markdown(&secs);
        // an unknown key comes back as the key itself; a missing variable as {$name}
        assert!(!md.contains("guide-"), "{}: missing message\n{md}", g.name);
        assert!(
            !md.contains("{$") && !md.contains("{ $"),
            "{}: missing argument\n{md}",
            g.name
        );
        for s in &secs {
            assert!(!s.lines.is_empty(), "{}: empty section {}", g.name, s.title);
        }
    }
}

#[test]
fn a_language_without_the_guide_shows_it_in_english() {
    let g = games();
    let klondike = g.iter().find(|g| g.name == "Klondike").unwrap();
    let en = guide_markdown(&guide_sections(klondike, &Tr::new("en")));
    let cs = guide_markdown(&guide_sections(klondike, &Tr::new("cs")));
    assert_eq!(en, cs);
}

/// Development aid: `cargo test -p xmsol-app --test rules_guide dump -- --ignored --nocapture`
#[test]
#[ignore]
fn dump() {
    let tr = Tr::new("en");
    let only = std::env::var("XMSOL_GAME").ok();
    for g in games() {
        if only.as_ref().is_some_and(|o| !g.name.contains(o.as_str())) {
            continue;
        }
        println!(
            "## {}\n\n{}",
            g.name,
            guide_markdown(&guide_sections(&g, &tr))
        );
    }
}

#[test]
fn every_hand_written_guide_belongs_to_a_bundled_game() {
    let names: Vec<String> = games()
        .iter()
        .map(|g| xmsol_i18n::games::game_slug(&g.name))
        .collect();
    for (loc, slug, md) in xmsol_i18n::games::GAME_GUIDES {
        assert!(
            names.iter().any(|n| n == slug),
            "{loc}/games/{slug}.md: no such game"
        );
        assert!(
            !md.contains("TODO") && md.len() > 300,
            "{loc}/games/{slug}.md looks unfinished"
        );
    }
}
