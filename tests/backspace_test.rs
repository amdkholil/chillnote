//! Regression: editing rich content (especially Backspace) must not panic in the layouter.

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

#[test]
fn backspace_on_rich_content_does_not_panic() {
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
        "# Judul panjang dengan **tebal** dan *miring* serta `kode`\n\
         \n\
         - [ ] tugas satu #tag\n\
         - [x] tugas dua [[Tautan]]\n\
         \n\
         {}\n\
         \n\
         > kutipan dengan teks yang cukup panjang untuk mengisi baris\n\
         \n\
         ---\n\
         \n\
         Paragraf terakhir dengan beberapa kata tambahan di akhir.",
        image_token(&att.id, "foto", 120.0, 60.0)
    );
    repo.create_note(NoteKind::Note, None, "Kaya", true, &content, 100)
        .unwrap();
    let state = AppState::new(repo, None);
    let mut harness = harness_with(state);
    harness.run();

    // Put the caret at the end of the document and focus the editor.
    chillnote::editor::focus_editor(&harness.ctx);
    harness.run();
    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::End);
    harness.run();

    // Repeatedly delete backwards across all block types. The layouter must
    // always re-parse the live text, otherwise stale byte ranges panic.
    for _ in 0..60 {
        harness.key_press(egui::Key::Backspace);
        harness.run();
    }

    // The editor is still usable afterwards.
    harness.key_press(egui::Key::A);
    harness.run();
    assert!(harness.state().editor.buffer.contains('a'));
}
