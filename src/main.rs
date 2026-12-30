use chillnote::app::{default_db_path, AppState};
use chillnote::storage::Repository;
use std::os::unix::net::UnixStream;
use std::path::PathBuf;

fn wayland_available() -> bool {
    let display = match std::env::var("WAYLAND_DISPLAY") {
        Ok(d) => d,
        Err(_) => return false,
    };
    if display.is_empty() {
        return false;
    }
    let path = if display.starts_with('/') {
        display
    } else {
        let runtime = std::env::var("XDG_RUNTIME_DIR").unwrap_or_default();
        format!("{}/{}", runtime, display)
    };
    UnixStream::connect(path).is_ok()
}

fn main() -> eframe::Result<()> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn")).init();

    // If Wayland is advertised but the compositor socket is unreachable,
    // remove WAYLAND_DISPLAY so winit falls back to X11 (if DISPLAY is set).
    if std::env::var("WAYLAND_DISPLAY").is_ok() && !wayland_available() {
        eprintln!("Wayland compositor tidak terjangkau, mencoba backend X11.");
        std::env::remove_var("WAYLAND_DISPLAY");
    }

    let db_path = default_db_path();
    run_app(db_path)
}

fn run_app(db_path: PathBuf) -> eframe::Result<()> {
    let repo = match Repository::open(&db_path) {
        Ok(repo) => repo,
        Err(e) => {
            eprintln!("Gagal membuka database {}: {e}", db_path.display());
            std::process::exit(1);
        }
    };
    let settings = repo.load_settings().unwrap_or_default();

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("ChillNote")
        .with_icon(std::sync::Arc::new(chillnote::brand::window_icon()))
        .with_inner_size([1180.0, 780.0])
        .with_min_inner_size([920.0, 600.0]);
    if let Some(w) = settings.window {
        viewport = viewport
            .with_inner_size([w.width.max(480.0), w.height.max(360.0)])
            .with_position([w.x, w.y]);
    }

    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    let app_db_path = db_path.clone();
    eframe::run_native(
        "ChillNote",
        options,
        Box::new(move |cc| {
            let mut app = AppState::new(repo, Some(app_db_path.clone()));
            app.apply_theme(&cc.egui_ctx);
            app.start();
            Ok(Box::new(app))
        }),
    )
}
