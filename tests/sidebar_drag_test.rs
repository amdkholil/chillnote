use chillnote::app::{AppMode, AppState};
use chillnote::storage::Repository;
use egui_kittest::Harness;

fn harness_with(state: AppState) -> Harness<'static, AppState> {
    Harness::builder()
        .with_size(egui::vec2(1280.0, 820.0))
        .with_accessibility_check(false)
        .build_ui_state(|ui, app: &mut AppState| app.render(ui), state)
}

#[test]
fn daily_sidebar_drag_persists_after_release() {
    let mut state = AppState::new(Repository::open_in_memory().unwrap(), None);
    state.switch_mode(AppMode::Daily);
    let mut harness = harness_with(state);
    harness.run();

    // Root ui starts at x = 8 (window inner margin). The handle sits in the
    // last 6px inside the panel's right edge.
    let left = 8.0_f32;
    let width_before = harness.state().sidebar_width;
    let handle_x = left + width_before - 3.0;
    eprintln!("width before = {}, handle x = {}", width_before, handle_x);

    // Hover, press, then move right by 90px in one queued batch.
    harness.hover_at(egui::pos2(handle_x, 400.0));
    harness.drag_at(egui::pos2(handle_x, 400.0));
    harness.hover_at(egui::pos2(handle_x + 90.0, 400.0));
    harness.run();
    harness.run();
    let width_during = harness.state().sidebar_width;
    eprintln!("width during = {}", width_during);

    harness.drop_at(egui::pos2(handle_x + 90.0, 400.0));
    harness.run();
    harness.run();
    harness.run();
    let width_after = harness.state().sidebar_width;
    eprintln!("width after = {}", width_after);

    assert!(
        width_during > width_before + 40.0,
        "drag did not widen sidebar"
    );
    assert!(
        width_after > width_before + 40.0,
        "sidebar snapped back after release: before={}, after={}",
        width_before,
        width_after
    );
    // Multiple idle frames must not creep the width.
    for _ in 0..5 {
        harness.run();
    }
    assert_eq!(
        harness.state().sidebar_width,
        width_after,
        "sidebar width crept after settling"
    );
}
