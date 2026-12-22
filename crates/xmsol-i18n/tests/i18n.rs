use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use xmsol_i18n::convert;
use xmsol_i18n::{Args, Localizer, id_to_key, key_to_id};

fn i18n_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/i18n")
}

fn locales() -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(i18n_dir())
        .unwrap()
        .filter_map(|e| e.ok())
        .filter(|e| e.path().join("xmsol.ftl").is_file())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    v.sort();
    v
}

fn read(loc: &str) -> String {
    std::fs::read_to_string(i18n_dir().join(loc).join("xmsol.ftl")).unwrap()
}

/// key -> number of `$argN` placeholders (messages are single-line).
fn messages(src: &str) -> BTreeMap<String, usize> {
    src.lines()
        .filter(|l| !l.starts_with('#'))
        .filter_map(|l| {
            let (k, v) = l.split_once(" = ")?;
            Some((k.to_string(), v.matches("{ $arg").count()))
        })
        .collect()
}

#[test]
fn every_catalogue_parses_without_replacement_chars() {
    let locs = locales();
    assert!(locs.len() >= 12, "{locs:?}");
    for loc in &locs {
        let src = read(loc);
        assert!(!src.contains('\u{FFFD}'), "{loc}: replacement character");
        if let Err((_, errs)) = fluent_bundle::FluentResource::try_new(src) {
            panic!("{loc}: {errs:?}");
        }
    }
}

#[test]
fn english_has_every_key() {
    let en = messages(&read("en"));
    for loc in locales() {
        for k in messages(&read(&loc)).keys() {
            assert!(en.contains_key(k), "{loc}: {k} missing in en");
        }
    }
    assert!(en.len() >= 230);
}

/// The strings the port added are there in every language, and really translated.
#[test]
fn added_strings_are_translated_everywhere() {
    let mut l = Localizer::from_dir(&i18n_dir()).unwrap();
    let en = std::fs::read_to_string(i18n_dir().join("en/app.ftl")).unwrap();
    let keys: Vec<&str> = en
        .lines()
        .filter(|l| l.starts_with("app-"))
        .filter_map(|l| Some(l.split_once(" = ")?.0))
        .collect();
    assert!(keys.len() >= 79);
    // words that are the same in English
    let same = [
        ("ca", "app-opt-colors"),
        ("cs", "app-license"),
        ("es", "app-opt-general"),
        ("fr", "app-date"),
        ("pl", "app-separator"),
    ];
    for loc in locales() {
        assert!(l.set_language(&loc));
        for k in &keys {
            assert!(l.has_own(k), "{loc}: {k} missing");
            for n in [1, 3, 5, 21] {
                let args = Args::new().with("n", n);
                let s = l.tr_args(k, &args);
                assert!(!s.contains('{'), "{loc}: {k}: {s}");
                assert_eq!(
                    s.contains(&n.to_string()),
                    *k == "app-win-streak",
                    "{loc}: {s}"
                );
                assert_eq!(
                    s == l.tr_english(k, &args),
                    loc == "en" || same.contains(&(loc.as_str(), *k)),
                    "{loc}: {k}: {s}"
                );
            }
        }
    }
    // the plural forms are those of the language
    let mut streak = |loc: &str, n: i32| {
        l.set_language(loc);
        l.tr_args("app-win-streak", &Args::new().with("n", n))
    };
    assert_eq!(streak("cs", 3), "3 výhry v řadě");
    assert_eq!(streak("cs", 5), "5 výher v řadě");
    assert_eq!(streak("ru", 21), "21 победа подряд");
    assert_eq!(streak("sr-Latn", 3), "3 pobede zaredom");
    assert_eq!(streak("de", 3), "3 Siege in Folge");
}

#[test]
fn placeholder_counts_match_english() {
    // Known inconsistency in the original files: Spanish 753 lacks "%s".
    let known: BTreeSet<(&str, &str)> = [("es", "m-753")].into();
    let en = messages(&read("en"));
    let mut seen = BTreeSet::new();
    for loc in locales() {
        for (k, n) in messages(&read(&loc)) {
            if en.get(&k) != Some(&n) {
                seen.insert((loc.clone(), k));
            }
        }
    }
    let seen: BTreeSet<(&str, &str)> = seen.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
    assert_eq!(seen, known);
}

#[test]
fn bundled_matches_files_and_lists_native_names() {
    let l = Localizer::bundled();
    let langs = l.languages();
    assert_eq!(langs[0].code, "en");
    let names: BTreeMap<_, _> = langs
        .iter()
        .map(|x| (x.code.as_str(), x.native_name.as_str()))
        .collect();
    assert_eq!(names["cs"], "Čeština");
    assert_eq!(names["ru"], "Русский");
    assert_eq!(names["sr-Latn"], "Srpski");
    assert_eq!(langs.len(), 12);
    let d = Localizer::from_dir(&i18n_dir()).unwrap();
    assert_eq!(d.languages(), langs);
}

#[test]
fn translation_fallback_and_args() {
    let mut l = Localizer::bundled();
    assert_eq!(l.tr_id(202), "New game");
    assert!(l.set_language("cs"));
    assert_eq!(l.tr(&id_to_key(202)), "Nová hra");
    assert!(l.set_language("sr"));
    assert_eq!(l.language(), "sr-Latn");
    assert!(!l.set_language("xx"));
    assert_eq!(l.language(), "sr-Latn");
    // missing key => key itself, never a panic
    assert_eq!(l.tr("no-such-key"), "no-such-key");
    assert_eq!(
        l.tr_args("no-such-key", &Args::new().with("a", 1)),
        "no-such-key"
    );
    // Polish lacks some ids: falls back to English
    let en = Localizer::bundled();
    let pl = {
        let mut p = Localizer::bundled();
        p.set_language("pl");
        p
    };
    let missing: Vec<u32> = (1..1300u32)
        .filter(|id| en.has(&id_to_key(*id)) && !pl.has_own(&id_to_key(*id)))
        .collect();
    assert!(!missing.is_empty());
    assert_eq!(pl.tr_id(missing[0]), en.tr_id(missing[0]));
    // args, positional and named, no bidi isolation marks, newline escape
    let mut l = Localizer::bundled();
    assert_eq!(
        l.tr_id_args(733, &Args::positional(["a.xol"])),
        "Cannot create file a.xol"
    );
    assert_eq!(
        l.tr_id_args(
            755,
            &Args::positional([Into::<xmsol_i18n::Arg>::into("x.lng"), 7.into()])
        ),
        "Error in x.lng\nLine 7"
    );
    l.set_language("de");
    assert!(
        l.tr_id_args(733, &Args::new().with("arg1", "f"))
            .contains('f')
    );
    // tab escapes
    assert!(en.tr_id(538).contains('\t'));
}

#[test]
fn id_key_roundtrip() {
    assert_eq!(id_to_key(207), "m-207");
    assert_eq!(key_to_id("m-207"), Some(207));
    assert_eq!(key_to_id("language-name"), None);
}

#[test]
fn converter_units() {
    assert_eq!(convert::strip_accelerators("&Game"), "Game");
    assert_eq!(
        convert::strip_accelerators("Fish && &Chips"),
        "Fish & Chips"
    );
    assert_eq!(convert::strip_accelerators("Spiel (&S)"), "Spiel");
    assert_eq!(
        convert::to_fluent_pattern("Error in %s\\nLine %d", true),
        "Error in { $arg1 }\\nLine { $arg2 }"
    );
    assert_eq!(
        convert::to_fluent_pattern("100%% {x}", true),
        "100% { \"{\" }x{ \"}\" }"
    );
    assert_eq!(convert::count_printf("%s %d %% %u"), 3);
    let parsed =
        convert::parse_lng(";c\r\n1=a\\tb\r\n\r\n 2 = x\\\r\ny\r\n3=q\\0r\r\n", "t").unwrap();
    assert_eq!(
        parsed,
        vec![(1, "a\tb".into()), (2, " xy".into()), (3, "q\0r".into())]
    );
    assert!(convert::parse_lng("abc", "t").is_err());
}

fn original_root() -> Option<PathBuf> {
    let p = std::env::var_os("XMSOL_ORIGINAL")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Projects\xmsol-master"));
    p.join("language").is_dir().then_some(p)
}

#[test]
fn original_files_decode_cleanly_and_regenerate_identically() {
    let Some(root) = original_root() else {
        eprintln!("original sources not found; skipping");
        return;
    };
    for l in convert::legacy_languages() {
        let f = std::fs::read_dir(root.join("language"))
            .unwrap()
            .filter_map(|e| e.ok())
            .map(|e| e.path())
            .find(|p| {
                let s = p.file_stem().unwrap().to_string_lossy().into_owned();
                s == l.stem || (l.stem.ends_with("esky") && s.ends_with("esky"))
            })
            .unwrap_or_else(|| panic!("{}", l.stem));
        let text = convert::decode(&std::fs::read(&f).unwrap(), l.encoding, l.stem).unwrap();
        assert!(!text.contains('\u{FFFD}'));
    }
    // regenerate into a scratch dir and compare with the committed files
    let out = std::env::temp_dir().join(format!("xmsol-i18n-regen-{}", std::process::id()));
    let report = convert::run(&root, &out).unwrap();
    assert_eq!(report.placeholder_mismatches, vec![("es".to_string(), 753)]);
    for loc in locales() {
        let a = std::fs::read_to_string(out.join(&loc).join("xmsol.ftl")).unwrap();
        assert_eq!(a, read(&loc), "{loc} differs from regenerated output");
    }
    let _ = std::fs::remove_dir_all(&out);
}

fn help_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/help")
}

#[test]
fn help_index_points_at_existing_files() {
    use xmsol_i18n::help;
    for lang in ["en", "cs"] {
        let dir = help_dir().join(lang);
        let index: help::HelpIndex =
            toml_parse(&std::fs::read_to_string(dir.join("index.toml")).unwrap());
        assert_eq!(index.language, lang);
        assert_eq!(index.pages.len(), 7);
        let md: std::collections::BTreeSet<String> = std::fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| n.ends_with(".md"))
            .collect();
        let listed: std::collections::BTreeSet<String> =
            index.pages.iter().map(|p| p.file.clone()).collect();
        assert_eq!(md, listed, "{lang}: index and files differ");
        for p in &index.pages {
            let t = std::fs::read_to_string(dir.join(&p.file)).unwrap();
            assert!(t.starts_with("# "), "{lang}/{}: no title heading", p.file);
            assert!(
                !t.contains('\u{FFFD}') && !t.contains("<div") && !t.contains("<span"),
                "{lang}/{}",
                p.file
            );
        }
        let loaded = help::from_dir(&help_dir(), lang).unwrap();
        assert_eq!(loaded, help::bundled(lang));
    }
    // English and Czech list the same pages
    let en = help::bundled("en");
    let cs = help::bundled("cs-CZ");
    assert_eq!(
        en.iter().map(|p| &p.info.id).collect::<Vec<_>>(),
        cs.iter().map(|p| &p.info.id).collect::<Vec<_>>()
    );
    assert_ne!(en[0].info.title, cs[0].info.title);
    assert_eq!(help::bundled("xx")[0].info.title, "How to play");
}

fn toml_parse(s: &str) -> xmsol_i18n::help::HelpIndex {
    toml::from_str(s).unwrap()
}

#[test]
fn rules_modding_guide_is_complete() {
    // every attribute and word the game loader understands must be documented
    let attrs = [
        "name", "decks", "autoplay", "pair", "suit", "rank", "repeat", "lines", "x", "y", "w", "h",
        "count", "max", "show", "deal", "fill", "redeal", "shuffle", "dir", "spacing", "prev",
        "hide", "onhid", "shape", "under", "under2",
    ];
    let words = [
        "anyrank",
        "king4",
        "ak",
        "rand+1",
        "anysuit",
        "diffsuit",
        "alter",
        "anyseq",
        "noseq",
        "updownequ",
        "osmosis",
        "synch",
        "upequ",
        "downequ",
        "cont",
        "nogroup",
        "noempty",
        "anygroup",
        "pilegroup",
        "fillempty",
        "anygroupfreecell",
        "hdcs",
        "hsdc",
        "cdhs",
        "anycolor",
        "bottomtotop",
        "start_col",
        "pyramid",
        "braid",
        "bind",
        "next+1",
        "`out`",
        "`same`",
        "`prev`",
        "`init`",
        "<xmsol>",
    ];
    for lang in ["en", "cs"] {
        let t = std::fs::read_to_string(help_dir().join(lang).join("mods-rules.md")).unwrap();
        for a in attrs {
            assert!(
                t.contains(&format!("`{a}`")),
                "{lang}: attribute {a} not documented"
            );
        }
        for w in words {
            assert!(t.contains(w), "{lang}: {w} not documented");
        }
    }
}
