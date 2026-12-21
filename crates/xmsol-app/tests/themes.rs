use std::fs;
use std::path::Path;

use egui::{Rect, pos2, vec2};
use xmsol_app::theme::items::{BackSpec, BackgroundSpec, CellSpec, FacesKind, ImageMode, Origin};
use xmsol_app::theme::{
    CardFace, CardPainter, CellKind, HighlightKind, ItemKind, SheetLayout, Suit, ThemeLibrary,
    ThemePreference, ThemeSelection,
};

/// Bundled themes in menu order.
const BUNDLED: [&str; 11] = [
    "classic",
    "classic-small",
    "vector-light",
    "vector-dark",
    "ace-dark",
    "ace-white",
    "aguilar-black-white",
    "aguilar-color",
    "aguilar-grayscale",
    "aguilar-inverted",
    "aguilar-platinum",
];

fn lib() -> ThemeLibrary {
    ThemeLibrary::bundled_only()
}

fn write_png(path: &Path, w: u32, h: u32) {
    image::RgbaImage::from_pixel(w, h, image::Rgba([10, 120, 30, 255]))
        .save(path)
        .unwrap();
}

#[test]
fn every_bundled_manifest_parses_and_validates() {
    let l = lib();
    assert!(l.issues().is_empty(), "issues: {:?}", l.issues());
    let ids: Vec<_> = l.themes().iter().map(|t| t.id.as_str()).collect();
    assert_eq!(ids, BUNDLED);
    // The Theme menu offers the full looks; the SVG decks are cards (and backs) only.
    let full: Vec<_> = l
        .themes()
        .iter()
        .filter(|t| !t.parts_only)
        .map(|t| t.id.as_str())
        .collect();
    assert_eq!(
        full,
        ["classic", "classic-small", "vector-light", "vector-dark"]
    );
    for t in l.themes() {
        assert!(!t.name.is_empty());
        assert!(t.bundled);
        if t.parts_only {
            assert!(t.faces.is_some(), "{}", t.id);
            assert!(t.cell.is_none() && t.background.is_none(), "{}", t.id);
            continue;
        }
        // Every full theme provides all four parts.
        assert!(
            t.faces.is_some() && t.cell.is_some() && t.background.is_some(),
            "{}",
            t.id
        );
        assert!(!t.backs.is_empty(), "{}", t.id);
    }
}

#[test]
fn classic_sheets_slice_like_cpp() {
    let l = lib();
    let classic = l.theme("classic").unwrap();
    let FacesKind::Image { layout, src, .. } = &classic.faces.as_ref().unwrap().spec.kind else {
        panic!("classic faces should be an image")
    };
    assert_eq!(src.size, [1920, 920]);
    // C++: w/13 = 147, h/4 = 230.
    assert_eq!(layout.card, [147, 230]);
    let r = layout.card_rect_px(CardFace::new(12, Suit::Diamond));
    assert_eq!(
        r,
        Rect::from_min_size(pos2(11.0 * 147.0, 230.0), vec2(147.0, 230.0))
    );

    let small = l.theme("classic-small").unwrap();
    let FacesKind::Image { layout, src, .. } = &small.faces.as_ref().unwrap().spec.kind else {
        panic!()
    };
    assert_eq!(src.size, [923, 384]);
    assert_eq!(layout.card, [71, 96]);
    let r = layout.card_rect_px(CardFace::new(13, Suit::Spade));
    assert_eq!((r.min.x, r.min.y), (852.0, 288.0));

    let CellSpec::Image { strip, .. } = &classic.cell.as_ref().unwrap().spec else {
        panic!()
    };
    assert_eq!(strip.strip, [4800, 400]);
    assert_eq!(strip.slot_rect_px(15).min.x, 4500.0);
    let CellSpec::Image { strip, .. } = &small.cell.as_ref().unwrap().spec else {
        panic!()
    };
    assert_eq!(strip.strip, [1136, 96]);
    assert_eq!(strip.slot_rect_px(1).min.x, 71.0);

    let BackgroundSpec::Image { mode, src, .. } = &classic.background.as_ref().unwrap().spec else {
        panic!()
    };
    assert_eq!(*mode, ImageMode::Tile);
    assert_eq!(src.size, [1900, 1900]);
    let BackSpec::Image(b) = &classic.backs[0].spec else {
        panic!()
    };
    assert_eq!(b.size, [529, 720]);
}

#[test]
fn sheet_layout_helpers() {
    let l = SheetLayout::classic([1920, 920]);
    assert!((l.aspect() - 147.0 / 230.0).abs() < 1e-6);
}

#[test]
fn selection_override_resolution() {
    let l = lib();
    // Default: everything from classic.
    let r = l.resolve(&ThemeSelection::default());
    assert_eq!(r.theme.id, "classic");
    assert_eq!(
        (
            r.faces.id.as_str(),
            r.back.id.as_str(),
            r.cell.id.as_str(),
            r.background.id.as_str()
        ),
        ("classic", "classic", "classic", "classic")
    );
    assert!(r.warnings.is_empty());

    // Mix: vector faces and background from other themes, classic back and cell stay.
    let sel = ThemeSelection {
        theme: "classic".into(),
        faces: Some("vector-dark".into()),
        back: None,
        cell: Some("classic-small".into()),
        background: Some("vector-light".into()),
    };
    let r = l.resolve(&sel);
    assert_eq!(r.theme.id, "classic");
    assert!(matches!(r.faces.spec.kind, FacesKind::Vector(_)));
    assert_eq!(r.back.id, "classic");
    assert_eq!(r.cell.id, "classic-small");
    assert!(matches!(r.background.spec, BackgroundSpec::Gradient { .. }));
    assert!(r.warnings.is_empty());

    // Unknown ids and themes fall back with warnings instead of failing.
    let sel = ThemeSelection {
        theme: "nope".into(),
        faces: Some("also-nope".into()),
        ..Default::default()
    };
    let r = l.resolve(&sel);
    assert_eq!(r.theme.id, "classic");
    assert_eq!(r.warnings.len(), 2, "{:?}", r.warnings);
    assert_eq!(r.faces.id, "classic");
}

#[test]
fn selection_serde_roundtrip() {
    let sel = ThemeSelection {
        theme: "vector-dark".into(),
        faces: Some("classic".into()),
        ..Default::default()
    };
    let s = toml::to_string(&sel).unwrap();
    assert_eq!(toml::from_str::<ThemeSelection>(&s).unwrap(), sel);
    // Missing keys default.
    assert_eq!(
        toml::from_str::<ThemeSelection>("").unwrap(),
        ThemeSelection::default()
    );
}

#[test]
fn next_previous_wrap_like_the_original() {
    let l = lib();
    let items = l.items(ItemKind::Faces);
    let ids: Vec<_> = items.iter().map(|i| i.id.clone()).collect();
    assert_eq!(ids, BUNDLED);
    assert_eq!(
        l.step_item(ItemKind::Faces, "aguilar-platinum", true)
            .unwrap(),
        "classic"
    );
    assert_eq!(
        l.step_item(ItemKind::Faces, "classic", false).unwrap(),
        "aguilar-platinum"
    );
    assert_eq!(
        l.step_item(ItemKind::Faces, "classic", true).unwrap(),
        "classic-small"
    );
    // Unknown current id: forward starts at the first, backward at the last.
    assert_eq!(
        l.step_item(ItemKind::Faces, "zzz", true).unwrap(),
        "classic"
    );
    assert_eq!(
        l.step_item(ItemKind::Faces, "zzz", false).unwrap(),
        "aguilar-platinum"
    );
}

#[test]
fn a_parts_only_theme_becomes_its_cards_on_the_default_theme() {
    let l = lib();
    let s = l.settle_parts_only(ThemeSelection::with_theme("ace-dark"));
    assert_eq!(s.theme, "classic");
    assert_eq!(s.faces.as_deref(), Some("ace-dark"));
    assert_eq!(s.back.as_deref(), Some("ace-dark"));
    // a deck without a back keeps the theme's back; own choices are kept
    let mut sel = ThemeSelection::with_theme("aguilar-color");
    sel.faces = Some("vector-dark".into());
    let s = l.settle_parts_only(sel);
    assert_eq!(s.theme, "classic");
    assert_eq!(s.faces.as_deref(), Some("vector-dark"));
    assert_eq!(s.back, None);
    // full themes are left alone
    let s = l.settle_parts_only(ThemeSelection::with_theme("vector-light"));
    assert_eq!(s, ThemeSelection::with_theme("vector-light"));
}

#[test]
fn svg_decks_draw_every_card() {
    use xmsol_app::theme::svg;
    let l = lib();
    let mut decks = 0;
    for t in l.themes() {
        let Some(FacesKind::Svg(deck)) = t.faces.as_ref().map(|f| &f.spec.kind) else {
            continue;
        };
        decks += 1;
        assert!(
            (0.68..0.75).contains(&deck.aspect),
            "{}: aspect {}",
            t.id,
            deck.aspect
        );
        for card in svg::all_cards() {
            let tree = deck.tree(card).unwrap_or_else(|e| panic!("{e}"));
            let img = svg::rasterize(&tree, [71, 96]);
            // the middle of every card is opaque art, not a hole or an empty file
            let mid = img.pixels()[48 * 71 + 35];
            assert!(mid.a() > 200, "{} {card:?}: centre pixel {mid:?}", t.id);
        }
    }
    assert_eq!(decks, 7);
    // the ace decks bring an SVG back, drawn as a plain image
    for id in ["ace-dark", "ace-white"] {
        let t = l.theme(id).unwrap();
        let BackSpec::Image(src) = &t.backs[0].spec else {
            panic!("{id}: back should be the SVG image")
        };
        let img = src.decode().unwrap();
        assert_eq!([img.width(), img.height()], src.size);
        assert_eq!(
            src.size[1], 1536,
            "{id}: drawn with its long side at 1536 px"
        );
    }
}

#[test]
fn user_folders_are_scanned() {
    let root = tempfile::tempdir().unwrap();
    let r = root.path();
    for d in [
        "faces",
        "backs",
        "cells",
        "backgrounds",
        "themes/mine",
        "themes/broken",
    ] {
        fs::create_dir_all(r.join(d)).unwrap();
    }
    // 13x4 grid of 10x20 cards (+3 spare columns).
    write_png(&r.join("faces/zeta.png"), 133, 80);
    write_png(&r.join("faces/alpha.png"), 260, 160);
    write_png(&r.join("faces/tiny.png"), 5, 5); // too small -> issue
    fs::write(r.join("faces/notes.txt"), "ignore me").unwrap();
    write_png(&r.join("backs/blue.png"), 50, 70);
    write_png(&r.join("cells/strip.png"), 320, 40);
    write_png(&r.join("backgrounds/felt.png"), 64, 64);
    // A user theme with a vector table only.
    fs::write(
        r.join("themes/mine/theme.toml"),
        "name = \"Mine\"\n[table]\ncolor = \"#102030\"\n",
    )
    .unwrap();
    // A broken one: unknown key and a missing image.
    fs::write(
        r.join("themes/broken/theme.toml"),
        "[cards]\nimage = \"missing.png\"\n[back]\nimagez = []\n",
    )
    .unwrap();

    let l = ThemeLibrary::new(Some(r.to_path_buf()));
    let faces: Vec<_> = l.items(ItemKind::Faces).into_iter().map(|i| i.id).collect();
    // theme items first, then files by name.
    assert!(
        faces.ends_with(&["@faces/alpha".to_string(), "@faces/zeta".to_string()]),
        "{faces:?}"
    );
    assert!(!faces.iter().any(|i| i.contains("tiny")));
    assert!(
        l.items(ItemKind::Back)
            .iter()
            .any(|i| i.id == "@backs/blue")
    );
    assert!(
        l.items(ItemKind::Cell)
            .iter()
            .any(|i| i.id == "@cells/strip")
    );
    assert!(
        l.items(ItemKind::Background)
            .iter()
            .any(|i| i.id == "@backgrounds/felt")
    );
    assert!(l.theme("mine").is_some());
    assert!(l.theme("broken").is_none());

    // Issues are readable.
    let msgs: Vec<String> = l
        .issues()
        .iter()
        .map(|i| format!("{} {}", i.what, i.message))
        .collect();
    assert!(msgs.iter().any(|m| m.contains("tiny.png")), "{msgs:?}");
    assert!(
        msgs.iter()
            .any(|m| m.contains("broken") && m.contains("imagez")),
        "{msgs:?}"
    );

    // Plain files use the C++ slicing rules.
    let r1 = l.resolve(&ThemeSelection {
        faces: Some("@faces/zeta".into()),
        back: Some("@backs/blue".into()),
        cell: Some("@cells/strip".into()),
        background: Some("@backgrounds/felt".into()),
        ..Default::default()
    });
    assert!(r1.warnings.is_empty(), "{:?}", r1.warnings);
    assert_eq!(r1.faces.origin, Origin::UserFile);
    let FacesKind::Image { layout, .. } = &r1.faces.spec.kind else {
        panic!()
    };
    assert_eq!(layout.card, [133 / 13, 20]); // 10 x 20
    let CellSpec::Image { strip, .. } = &r1.cell.spec else {
        panic!()
    };
    assert_eq!(strip.slot_rect_px(2).min.x, 40.0);
    let BackgroundSpec::Image { mode, .. } = &r1.background.spec else {
        panic!()
    };
    assert_eq!(*mode, ImageMode::Tile);

    // A missing user folder is fine.
    let l2 = ThemeLibrary::new(Some(r.join("does-not-exist")));
    assert!(l2.issues().is_empty());
}

#[test]
fn invalid_manifests_give_readable_errors() {
    use std::sync::Arc;
    use xmsol_app::theme::items::Theme;
    use xmsol_app::theme::source::ThemeRoot;

    let dir = tempfile::tempdir().unwrap();
    let load = |toml: &str| {
        fs::write(dir.path().join("theme.toml"), toml).unwrap();
        Theme::load(
            "t",
            Arc::new(ThemeRoot::Dir(dir.path().to_path_buf())),
            false,
        )
    };
    let e = load("[cards]\ncolumns = 0\nimage = \"x.png\"")
        .unwrap_err()
        .to_string();
    assert!(e.contains("x.png"), "{e}");
    write_png(&dir.path().join("x.png"), 100, 100);
    let e = load("[cards]\nimage = \"x.png\"\ncolumns = 5")
        .unwrap_err()
        .to_string();
    assert!(e.contains("13 columns"), "{e}");
    let e =
        load("[cards]\nimage = \"x.png\"\nsuit_order = [\"heart\",\"heart\",\"club\",\"spade\"]")
            .unwrap_err()
            .to_string();
    assert!(e.contains("suit_order"), "{e}");
    let e = load("[ui]\naccent = \"red\"").unwrap_err().to_string();
    assert!(e.contains("not a colour"), "{e}");
    let e = load("[table]\nmode = \"gradient\"")
        .unwrap_err()
        .to_string();
    assert!(e.contains("gradient"), "{e}");
    // Fully empty manifest is fine and falls back to built-in art at resolve time.
    let t = load("").unwrap();
    assert_eq!(t.name, "t");
    assert!(t.faces.is_none());
}

#[test]
fn apply_visuals_follows_theme_and_preference() {
    let l = lib();
    let ctx = egui::Context::default();
    let dark = l.theme("vector-dark").unwrap();
    dark.apply_visuals(&ctx);
    assert_eq!(ctx.theme(), egui::Theme::Dark);
    assert!(ctx.global_style().visuals.dark_mode);
    let light = l.theme("vector-light").unwrap();
    light.apply_visuals(&ctx);
    assert_eq!(ctx.theme(), egui::Theme::Light);
    // User preference beats the theme's base.
    light.apply_visuals_with(&ctx, Some(ThemePreference::Dark));
    assert_eq!(ctx.theme(), egui::Theme::Dark);
    // System follows the OS (no OS in a headless context: defaults to dark).
    l.theme("classic").unwrap().apply_visuals(&ctx);
    assert_eq!(
        l.theme("classic").unwrap().preference(),
        ThemePreference::System
    );
    // Accent override of the classic theme reached both styles.
    let st = ctx.style_of(egui::Theme::Dark);
    assert_eq!(
        st.visuals.hyperlink_color,
        egui::Color32::from_rgb(0x2f, 0x7d, 0x4f)
    );
}

#[test]
fn every_theme_paints_headless() {
    let l = lib();
    let ctx = egui::Context::default();
    for t in l.themes() {
        let painter = CardPainter::new(&ctx, l.resolve(&ThemeSelection::with_theme(&t.id)));
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(900.0, 600.0))),
            ..Default::default()
        };
        let out = ctx.run_ui(input, |ui| {
            let p = ui.painter().clone();
            let board = Rect::from_min_size(pos2(0.0, 0.0), vec2(900.0, 600.0));
            painter.paint_background(&p, board);
            let size = painter.card_size_for(board.size());
            let r = Rect::from_min_size(pos2(10.0, 10.0), size);
            for suit in Suit::ALL {
                for rank in 1..=13 {
                    painter.paint_face(&p, r, CardFace::new(rank, suit));
                }
            }
            painter.paint_back(&p, r);
            painter.paint_shadow(&p, r);
            for k in [
                CellKind::Empty,
                CellKind::Rank(13),
                CellKind::Suit(Suit::Club),
                CellKind::Blocked,
                CellKind::Redeal,
            ] {
                painter.paint_cell(&p, r, k);
            }
            for k in [
                HighlightKind::DropTarget,
                HighlightKind::Selected,
                HighlightKind::Hint,
            ] {
                painter.paint_highlight(&p, r, k);
            }
        });
        assert!(!out.shapes.is_empty(), "{}", t.id);
        assert!(
            painter.errors().is_empty(),
            "{}: {:?}",
            t.id,
            painter.errors()
        );
        out.drop_without_applying_deltas();
    }
}
