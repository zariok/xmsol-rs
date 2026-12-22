// Release builds on Windows are GUI-subsystem (no console window).
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use std::process::ExitCode;

use xmsol_app::app::XmsolApp;
use xmsol_app::cli::{Cli, theme_list};
use xmsol_app::session::{Paths, Session};
use xmsol_app::theme::{ThemeLibrary, ThemeSelection, default_user_root};

/// A GUI-subsystem exe has no console; when started from a terminal, attach to the parent's so
/// `--screenshot` errors and usage text are visible (redirected handles are inherited anyway).
#[cfg(all(windows, not(debug_assertions)))]
fn attach_parent_console() {
    unsafe extern "system" {
        fn AttachConsole(process_id: u32) -> i32;
    }
    const ATTACH_PARENT_PROCESS: u32 = u32::MAX;
    // SAFETY: plain Win32 call with no pointers; failure (no parent console) is harmless.
    unsafe {
        AttachConsole(ATTACH_PARENT_PROCESS);
    }
}

/// Window icon, embedded PNG.
fn window_icon() -> Option<egui::IconData> {
    let png = include_bytes!("../../../packaging/icons/icon-256.png");
    let img = image::load_from_memory_with_format(png, image::ImageFormat::Png).ok()?;
    let rgba = img.into_rgba8();
    Some(egui::IconData {
        width: rgba.width(),
        height: rgba.height(),
        rgba: rgba.into_raw(),
    })
}

fn main() -> ExitCode {
    #[cfg(all(windows, not(debug_assertions)))]
    attach_parent_console();
    let mut cli = match Cli::parse(std::env::args().skip(1)) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("xmsol-app: {e}");
            eprintln!(
                "usage: xmsol-app [--screenshot FILE.png] [--game NAME] [--seed N] [--theme ID] \
                 [--deck ID] [--back ID] [--background ID] [--list-themes] [--mode theme|system|light|dark] [--size WxH] [--win-demo ID [--win-at SECONDS]] (demo game: Black Spider unless --game)"
            );
            return ExitCode::from(2);
        }
    };
    let screenshot = cli.screenshot.is_some();
    if cli.win_demo.is_some() && cli.game.is_none() {
        // a game with plenty of cards to show the animations off
        cli.game = Some(DEMO_GAME.to_string());
    }
    // Screenshots and win-animation demos must not depend on (or touch) the user's settings,
    // profile or unfinished game.
    let throwaway = screenshot || cli.win_demo.is_some();
    let mut paths = if throwaway {
        Paths::in_dir(&std::env::temp_dir().join(format!("xmsol-shot-{}", std::process::id())))
    } else {
        Paths::system()
    };
    if throwaway && !screenshot {
        // a demo may show the user's own decks and backgrounds; they are only read
        paths.user_root = default_user_root();
    }
    let lib = ThemeLibrary::new(paths.user_root.clone());
    if cli.list_themes {
        print!("{}", theme_list(&lib));
        return ExitCode::SUCCESS;
    }
    if let Err(e) = cli.selection(&lib, ThemeSelection::default()) {
        eprintln!("xmsol-app: {e}");
        return ExitCode::from(2);
    }
    drop(lib);
    let session = Session::open(paths, !throwaway);

    let s = &session.settings.window;
    let size = cli.size.map(|(w, h)| [w as f32, h as f32]).unwrap_or(
        if cli.win_demo.is_some() && !screenshot {
            DEMO_SIZE
        } else {
            [s.width as f32, s.height as f32]
        },
    );
    let mut viewport = egui::ViewportBuilder::default()
        .with_title(xmsol_app::about::APP_NAME)
        .with_inner_size(size)
        .with_min_inner_size([300.0, 200.0]);
    viewport = viewport.with_app_id("xmsol");
    if let Some(icon) = window_icon() {
        viewport = viewport.with_icon(icon);
    }
    // Throw-away runs (screenshots, demos) open a normal window, not the saved maximised one.
    if !throwaway {
        viewport = viewport.with_maximized(s.maximized);
        if let (Some(x), Some(y)) = (s.x, s.y) {
            viewport = viewport.with_position([x as f32, y as f32]);
        }
    }
    let options = eframe::NativeOptions {
        viewport,
        // OpenGL on Windows: wgpu's surface hangs and leaves stale black areas
        // when the window is dragged between sizes there.
        renderer: if cli.glow.unwrap_or(cfg!(windows)) {
            eframe::Renderer::Glow
        } else {
            eframe::Renderer::Wgpu
        },
        wgpu_options: eframe::WgpuConfiguration {
            on_surface_status: std::sync::Arc::new(surface_status),
            ..Default::default()
        },
        ..Default::default()
    };
    let result = eframe::run_native(
        xmsol_app::about::APP_NAME,
        options,
        Box::new(move |cc| Ok(Box::new(XmsolApp::new(cc, session, cli)))),
    );
    if let Err(e) = result {
        eprintln!("xmsol-app: {e}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

/// Game shown by `--win-demo` when no `--game` is given.
const DEMO_GAME: &str = "Black Spider";
/// Window size of a live `--win-demo` when no `--size` is given.
const DEMO_SIZE: [f32; 2] = [1280.0, 860.0];

/// What to do when the GPU gives no frame to draw into. eframe's default skips the frame on a
/// timeout without scheduling another, so after a fast resize (large windows especially) the
/// window could keep showing the old size until the next input. Reconfiguring also asks for a
/// repaint, so the frame is retried.
fn surface_status(
    status: &eframe::wgpu::CurrentSurfaceTexture,
) -> eframe::egui_wgpu::SurfaceErrorAction {
    use eframe::egui_wgpu::SurfaceErrorAction as A;
    use eframe::wgpu::CurrentSurfaceTexture as S;
    use std::sync::atomic::{AtomicU32, Ordering};
    // report the first few to a terminal (if started from one), for diagnosing display issues
    static REPORTED: AtomicU32 = AtomicU32::new(0);
    if !matches!(status, S::Occluded) && REPORTED.fetch_add(1, Ordering::Relaxed) < 20 {
        let what = match status {
            S::Timeout => "timeout",
            S::Outdated => "outdated",
            S::Lost => "lost",
            _ => "other",
        };
        eprintln!("xmsol-app: GPU gave no frame ({what}); retrying");
        xmsol_app::app::trace(&format!("GPU gave no frame ({what}); retrying"));
    }
    match status {
        S::Occluded => A::SkipFrame,
        S::Lost => A::RecreateSurface,
        _ => A::Reconfigure,
    }
}
