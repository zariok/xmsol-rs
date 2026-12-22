//! Command line. The screenshot options are for development and the test suite:
//! `xmsol-app --screenshot out.png --game "Freecell" --seed 12345 [--theme vector-dark] [--size 1280x800]`.

use std::path::PathBuf;

use crate::session::ThemeMode;
use crate::theme::{ItemKind, ThemeLibrary, ThemeSelection};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Cli {
    pub screenshot: Option<PathBuf>,
    pub game: Option<String>,
    pub seed: Option<u32>,
    pub theme: Option<String>,
    /// Card faces, card back and table background that replace the theme's own.
    pub deck: Option<String>,
    pub back: Option<String>,
    pub background: Option<String>,
    /// Print the names the options above take, and leave.
    pub list_themes: bool,
    pub mode: Option<ThemeMode>,
    pub size: Option<(u32, u32)>,
    /// Open this dialog at start (for screenshots): select, number, player, rules, help, about,
    /// stats, options, keys, toolbar, win.
    pub dialog: Option<String>,
    /// Fill the profile with made-up results (for screenshots).
    pub demo: bool,
    /// Show this win animation over a made-up won position (`cascade`).
    pub win_demo: Option<String>,
    /// Seconds into the win demo to freeze at.
    pub win_at: f32,
    /// Pixels per point override.
    pub scale: Option<f32>,
    /// `--renderer glow|wgpu`: `Some(true)` for OpenGL; `None` picks the platform default.
    pub glow: Option<bool>,
}

impl Cli {
    pub fn parse<I: IntoIterator<Item = String>>(args: I) -> Result<Cli, String> {
        let mut cli = Cli::default();
        let mut it = args.into_iter();
        while let Some(arg) = it.next() {
            let (flag, inline) = match arg.split_once('=') {
                Some((f, v)) if f.starts_with("--") => (f.to_owned(), Some(v.to_owned())),
                _ => (arg.clone(), None),
            };
            let mut value = |name: &str| -> Result<String, String> {
                inline
                    .clone()
                    .or_else(|| it.next())
                    .ok_or_else(|| format!("{name} needs a value"))
            };
            match flag.as_str() {
                "--screenshot" => cli.screenshot = Some(PathBuf::from(value("--screenshot")?)),
                "--game" => cli.game = Some(value("--game")?),
                "--seed" => {
                    let v = value("--seed")?;
                    cli.seed = Some(v.parse().map_err(|_| format!("bad seed {v:?}"))?);
                }
                "--demo" => cli.demo = true,
                "--win-demo" => cli.win_demo = Some(value("--win-demo")?),
                "--win-at" => {
                    let v = value("--win-at")?;
                    cli.win_at = v.parse().map_err(|_| format!("bad time {v:?}"))?;
                }
                "--scale" => {
                    let v = value("--scale")?;
                    cli.scale = Some(
                        v.parse::<f32>()
                            .ok()
                            .filter(|s| (0.5..=4.0).contains(s))
                            .ok_or_else(|| format!("bad scale {v:?}"))?,
                    );
                }
                "--dialog" => cli.dialog = Some(value("--dialog")?),
                "--renderer" => {
                    cli.glow = Some(match value("--renderer")?.as_str() {
                        "glow" | "opengl" => true,
                        "wgpu" => false,
                        v => return Err(format!("bad renderer {v:?} (wgpu, glow)")),
                    })
                }
                "--theme" => cli.theme = Some(value("--theme")?),
                "--deck" => cli.deck = Some(value("--deck")?),
                "--back" => cli.back = Some(value("--back")?),
                "--background" => cli.background = Some(value("--background")?),
                "--list-themes" => cli.list_themes = true,
                "--mode" => {
                    cli.mode = Some(match value("--mode")?.as_str() {
                        "theme" => ThemeMode::Theme,
                        "system" => ThemeMode::System,
                        "light" => ThemeMode::Light,
                        "dark" => ThemeMode::Dark,
                        v => return Err(format!("bad mode {v:?} (theme, system, light, dark)")),
                    });
                }
                "--size" => {
                    let v = value("--size")?;
                    let (w, h) = v
                        .split_once(['x', 'X'])
                        .ok_or_else(|| format!("bad size {v:?}, expected WxH"))?;
                    let parse = |s: &str| s.trim().parse::<u32>().ok().filter(|n| *n >= 200);
                    cli.size = Some(
                        parse(w)
                            .zip(parse(h))
                            .ok_or_else(|| format!("bad size {v:?}, expected WxH"))?,
                    );
                }
                other => return Err(format!("unknown argument {other:?}")),
            }
        }
        Ok(cli)
    }

    /// The look asked for on the command line, on top of `base`. An unknown name is an error
    /// that lists the known ones.
    pub fn selection(
        &self,
        lib: &ThemeLibrary,
        base: ThemeSelection,
    ) -> Result<ThemeSelection, String> {
        let mut sel = base;
        if let Some(t) = &self.theme {
            let known = lib
                .themes()
                .iter()
                .find(|k| k.id.eq_ignore_ascii_case(t) || k.name.eq_ignore_ascii_case(t));
            let known = known.ok_or_else(|| {
                let ids: Vec<&str> = lib.themes().iter().map(|k| k.id.as_str()).collect();
                format!("unknown theme {t:?} (known: {})", ids.join(", "))
            })?;
            sel = ThemeSelection::with_theme(&known.id);
        }
        for (kind, option, name) in [
            (ItemKind::Faces, "deck", &self.deck),
            (ItemKind::Back, "back", &self.back),
            (ItemKind::Background, "background", &self.background),
        ] {
            let Some(name) = name else { continue };
            let items = lib.items(kind);
            // by id or by the name in the menus; a theme's id also finds its first item
            let found = items
                .iter()
                .find(|i| i.id.eq_ignore_ascii_case(name) || i.label.eq_ignore_ascii_case(name))
                .or_else(|| {
                    items.iter().find(|i| {
                        i.id.split_once('/')
                            .is_some_and(|(theme, _)| theme.eq_ignore_ascii_case(name))
                    })
                });
            let found = found.ok_or_else(|| {
                let ids: Vec<&str> = items.iter().map(|i| i.id.as_str()).collect();
                format!("unknown {option} {name:?} (known: {})", ids.join(", "))
            })?;
            sel.set_item(kind, Some(found.id.clone()));
        }
        Ok(sel)
    }
}

/// What `--list-themes` prints.
pub fn theme_list(lib: &ThemeLibrary) -> String {
    let mut out = String::from("--theme (everything at once)\n");
    for t in lib.themes() {
        out += &format!("  {:<24}{}\n", t.id, t.name);
    }
    for (kind, title) in [
        (ItemKind::Faces, "--deck"),
        (ItemKind::Back, "--back"),
        (ItemKind::Background, "--background"),
    ] {
        out += &format!("{title}\n");
        for i in lib.items(kind) {
            out += &format!("  {:<24}{}\n", i.id, i.label);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(args: &[&str]) -> Result<Cli, String> {
        Cli::parse(args.iter().map(|s| s.to_string()))
    }

    #[test]
    fn parses_all_options() {
        let c = p(&[
            "--screenshot",
            "a.png",
            "--game",
            "Freecell",
            "--seed=12345",
            "--theme",
            "vector-dark",
            "--size",
            "1280x800",
            "--mode",
            "dark",
            "--dialog",
            "stats",
        ])
        .unwrap();
        assert_eq!(c.screenshot, Some(PathBuf::from("a.png")));
        assert_eq!(c.game.as_deref(), Some("Freecell"));
        assert_eq!(c.seed, Some(12345));
        assert_eq!(c.theme.as_deref(), Some("vector-dark"));
        assert_eq!(c.size, Some((1280, 800)));
        assert_eq!(c.mode, Some(ThemeMode::Dark));
        assert_eq!(c.dialog.as_deref(), Some("stats"));
    }

    #[test]
    fn decks_backs_and_backgrounds_can_be_mixed() {
        let lib = ThemeLibrary::new(None);
        let pick = |args: &[&str]| p(args).unwrap().selection(&lib, ThemeSelection::default());
        assert_eq!(pick(&[]).unwrap(), ThemeSelection::default());
        // every name in the list works, by id and by the name in the menus
        for (kind, option) in [
            (ItemKind::Faces, "--deck"),
            (ItemKind::Back, "--back"),
            (ItemKind::Background, "--background"),
        ] {
            assert!(lib.items(kind).len() > 1);
            for i in lib.items(kind) {
                assert_eq!(pick(&[option, &i.id]).unwrap().item(kind), Some(&*i.id));
                let by_label = pick(&[option, &i.label.to_uppercase()]).unwrap();
                assert!(by_label.item(kind).is_some(), "{}", i.label);
            }
            let e = pick(&[option, "nonsense"]).unwrap_err();
            assert!(
                e.contains("nonsense") && e.contains(&lib.items(kind)[0].id),
                "{e}"
            );
        }
        assert!(pick(&["--theme", "nonsense"]).is_err());
        // a mix resolves without a complaint, and the theme keeps the rest
        let mix = [
            "--theme=classic",
            "--deck=ace-white",
            "--back=vector-dark",
            "--background=vector-light",
        ];
        let sel = pick(&mix).unwrap();
        assert_eq!((sel.theme.as_str(), &sel.cell), ("classic", &None));
        assert!(lib.resolve(&sel).warnings.is_empty());
        for i in lib.items(ItemKind::Background) {
            assert!(theme_list(&lib).contains(&i.id));
        }
    }

    #[test]
    fn rejects_garbage() {
        assert!(p(&["--bogus"]).is_err());
        assert!(p(&["--seed", "x"]).is_err());
        assert!(p(&["--size", "10x10"]).is_err());
        assert!(p(&["--game"]).is_err());
        assert_eq!(p(&[]).unwrap(), Cli::default());
    }
}
