use chillnote::app::{default_db_path, AppState};
use chillnote::storage::Repository;

fn main() -> eframe::Result<()> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn")).init();

    let db_path = default_db_path();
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
