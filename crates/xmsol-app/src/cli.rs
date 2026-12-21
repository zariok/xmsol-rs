//! Command line. The screenshot options are for development and the test suite:
//! `xmsol-app --screenshot out.png --game "Freecell" --seed 12345 [--theme vector-dark] [--size 1280x800]`.

use std::path::PathBuf;

use crate::session::ThemeMode;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Cli {
    pub screenshot: Option<PathBuf>,
    pub game: Option<String>,
    pub seed: Option<u32>,
    pub theme: Option<String>,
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
    fn rejects_garbage() {
        assert!(p(&["--bogus"]).is_err());
        assert!(p(&["--seed", "x"]).is_err());
        assert!(p(&["--size", "10x10"]).is_err());
        assert!(p(&["--game"]).is_err());
        assert_eq!(p(&[]).unwrap(), Cli::default());
    }
}
