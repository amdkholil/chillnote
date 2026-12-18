use chillnote::app::AppState;
use chillnote::domain::{markdown::image_token, NoteKind};
use chillnote::storage::Repository;
use egui_kittest::Harness;

fn harness_with(state: AppState) -> Harness<'static, AppState> {
    Harness::builder()
        .with_size(egui::vec2(1280.0, 820.0))
        .with_accessibility_check(false)
        .build_ui_state(|ui, app: &mut AppState| app.render(ui), state)
}

fn state_with_image() -> AppState {
    let mut repo = Repository::open_in_memory().unwrap();
    let processed = chillnote::storage::images::ProcessedImage {
        bytes: b"fake".to_vec(),
        mime: "image/png".to_string(),
        width: 10,
        height: 10,
        sha256: chillnote::storage::images::sha256_hex(b"fake"),
    };
    let att = repo.insert_attachment(&processed, 100).unwrap();
    let content = format!(
        "teks\n\n{} setelah",
        image_token(&att.id, "foto", 120.0, 60.0)
    );
    repo.create_note(NoteKind::Note, None, "Gambar", true, &content, 100)
        .unwrap();
    AppState::new(repo, None)
}

fn click(harness: &mut Harness<'static, AppState>, pos: egui::Pos2) {
    harness
        .input_mut()
        .events
        .push(egui::Event::PointerMoved(pos));
    harness.input_mut().events.push(egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed: true,
        modifiers: egui::Modifiers::NONE,
    });
    harness.input_mut().events.push(egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: egui::Modifiers::NONE,
    });
    harness.run();
}

#[test]
fn selected_inline_image_can_be_deleted_with_keyboard() {
    let mut harness = harness_with(state_with_image());
    harness.run();

    let geo = harness.state().editor.last_geometry.clone();
    assert_eq!(geo.images.len(), 1);
    click(&mut harness, geo.images[0].rect.center());

    assert!(harness.state().editor.selected_image.is_some());
    // Clicking the image must keep editor focus so Delete is handled.
    assert!(chillnote::editor::editor_focused(&harness.ctx));

    harness.key_press(egui::Key::Delete);
    harness.run();
    assert!(!harness.state().editor.buffer.contains("attachment:"));
}

fn set_caret(harness: &mut Harness<'static, AppState>, char_index: usize) {
    let id = egui::Id::unique(chillnote::editor::EDITOR_ID);
    let mut state =
        egui::widgets::text_edit::TextEditState::load(&harness.ctx, id).unwrap_or_default();
    state
        .cursor
        .set_char_range(Some(egui::text::CCursorRange::one(
            egui::text::CCursor::new(char_index),
        )));
    state.store(&harness.ctx, id);
    chillnote::editor::focus_editor(&harness.ctx);
    harness.run();
}

fn state_with_image_trailing() -> AppState {
    let mut repo = Repository::open_in_memory().unwrap();
    let processed = chillnote::storage::images::ProcessedImage {
        bytes: b"fake".to_vec(),
        mime: "image/png".to_string(),
        width: 10,
        height: 10,
        sha256: chillnote::storage::images::sha256_hex(b"fake"),
    };
    let att = repo.insert_attachment(&processed, 100).unwrap();
    let content = format!("teks\n\n{}", image_token(&att.id, "foto", 120.0, 60.0));
    repo.create_note(NoteKind::Note, None, "Gambar", true, &content, 100)
        .unwrap();
    AppState::new(repo, None)
}

#[test]
fn backspace_right_after_image_removes_the_whole_token() {
    let mut harness = harness_with(state_with_image_trailing());
    harness.run();
    let chars = harness.state().editor.buffer.chars().count();
    set_caret(&mut harness, chars);

    harness.key_press(egui::Key::Backspace);
    harness.run();

    let buffer = harness.state().editor.buffer.clone();
    assert_eq!(
        buffer, "teks\n\n",
        "whole token should be removed: {buffer:?}"
    );
    assert!(!buffer.contains("!["), "no markdown fragment should remain");
}

#[test]
fn delete_right_before_image_removes_the_whole_token() {
    let mut repo = Repository::open_in_memory().unwrap();
    let processed = chillnote::storage::images::ProcessedImage {
        bytes: b"fake".to_vec(),
        mime: "image/png".to_string(),
        width: 10,
        height: 10,
        sha256: chillnote::storage::images::sha256_hex(b"fake"),
    };
    let att = repo.insert_attachment(&processed, 100).unwrap();
    let content = format!("{}\n\nteks", image_token(&att.id, "foto", 120.0, 60.0));
    repo.create_note(NoteKind::Note, None, "Gambar", true, &content, 100)
        .unwrap();
    let mut harness = harness_with(AppState::new(repo, None));
    harness.run();
    set_caret(&mut harness, 0);

    harness.key_press(egui::Key::Delete);
    harness.run();

    let buffer = harness.state().editor.buffer.clone();
    assert_eq!(
        buffer, "\n\nteks",
        "whole token should be removed: {buffer:?}"
    );
    assert!(!buffer.contains("!["), "no markdown fragment should remain");
}

#[test]
fn selected_inline_image_has_clickable_delete_button() {
    let mut harness = harness_with(state_with_image());
    harness.run();

    let geo = harness.state().editor.last_geometry.clone();
    let rect = geo.images[0].rect;
    click(&mut harness, rect.center());
    assert!(harness.state().editor.selected_image.is_some());

    // The "×" button is at the top-center of the selected image.
    let delete_pos = egui::pos2(rect.center().x, rect.top() + 11.0);
    click(&mut harness, delete_pos);

    let buffer = harness.state().editor.buffer.clone();
    assert!(
        !buffer.contains("attachment:"),
        "delete button should remove the token: {buffer:?}"
    );
    assert!(harness.state().editor.selected_image.is_none());
}
