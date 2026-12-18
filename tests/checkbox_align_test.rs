use chillnote::app::AppState;
use chillnote::domain::NoteKind;
use chillnote::storage::Repository;
use egui_kittest::Harness;

fn state_with_task(content: &str) -> AppState {
    let mut repo = Repository::open_in_memory().unwrap();
    repo.create_note(NoteKind::Note, None, "Tugas", true, content, 100)
        .unwrap();
    AppState::new(repo, None)
}

#[test]
fn checkbox_is_vertically_aligned_with_task_text() {
    let state = state_with_task("- [ ] asdasd asdas d");
    let mut harness: Harness<'static, AppState> = Harness::builder()
        .with_size(egui::vec2(1280.0, 820.0))
        .with_accessibility_check(false)
        .build_ui_state(|ui, app: &mut AppState| app.render(ui), state);
    harness.run();

    let geo = harness.state().editor.last_geometry.clone();
    assert_eq!(geo.checkboxes.len(), 1);
    let cb = &geo.checkboxes[0];
    assert!(
        (cb.rect.center().y - cb.text_center_y).abs() < 0.5,
        "checkbox center {} should align with text center {}",
        cb.rect.center().y,
        cb.text_center_y
    );
    assert!(!cb.checked);
}

#[test]
fn checked_task_renders_checked_geometry() {
    let state = state_with_task("- [x] sudah selesai");
    let mut harness: Harness<'static, AppState> = Harness::builder()
        .with_size(egui::vec2(1280.0, 820.0))
        .with_accessibility_check(false)
        .build_ui_state(|ui, app: &mut AppState| app.render(ui), state);
    harness.run();

    let geo = harness.state().editor.last_geometry.clone();
    assert_eq!(geo.checkboxes.len(), 1);
    assert!(geo.checkboxes[0].checked);
    assert!((geo.checkboxes[0].rect.center().y - geo.checkboxes[0].text_center_y).abs() < 0.5);
}
