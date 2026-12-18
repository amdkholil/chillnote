//! Tests for image input paths: clipboard button feedback and dropped files.

use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use chillnote::app::AppState;
use chillnote::domain::{NoteKind, SortMode};
use chillnote::storage::Repository;
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;
use image::{DynamicImage, ImageBuffer, ImageFormat, Rgba, RgbaImage};

#[derive(Debug)]
struct TestDroppedFile {
    path: PathBuf,
}

impl egui::DroppedFile for TestDroppedFile {
    fn path(&self) -> &Path {
        &self.path
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn bytes(&self) -> Result<Vec<u8>, String> {
        std::fs::read(&self.path).map_err(|e| e.to_string())
    }
}

fn harness_with(state: AppState) -> Harness<'static, AppState> {
    Harness::builder()
        .with_size(egui::vec2(1280.0, 820.0))
        .with_accessibility_check(false)
        .build_ui_state(|ui, app: &mut AppState| app.render(ui), state)
}

fn state_with_note() -> AppState {
    let mut repo = Repository::open_in_memory().unwrap();
    repo.create_note(NoteKind::Note, None, "Gambar", true, "", 100)
        .unwrap();
    // Keep the note selected; AppState::new loads the first note into the editor.
    let app = AppState::new(repo, None);
    assert!(
        app.editor.note_id.is_some(),
        "first note should be loaded into the editor"
    );
    app
}

#[test]
fn dropped_png_file_is_inserted_as_inline_image() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("foto.png");
    let rgba: RgbaImage = ImageBuffer::from_fn(24, 16, |x, y| {
        Rgba([(x * 10) as u8, (y * 10) as u8, 128, 255])
    });
    let mut png = Vec::new();
    DynamicImage::ImageRgba8(rgba)
        .write_to(&mut Cursor::new(&mut png), ImageFormat::Png)
        .unwrap();
    std::fs::write(&path, &png).unwrap();

    let mut harness = harness_with(state_with_note());
    harness.run();
    harness
        .input_mut()
        .dropped_files
        .push(Arc::new(TestDroppedFile { path: path.clone() }));

    for _ in 0..60 {
        harness.run();
        if harness.state().editor.buffer.contains("attachment:") {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }

    let buffer = harness.state().editor.buffer.clone();
    assert!(
        buffer.contains("attachment:"),
        "dropped image token was not inserted: {buffer:?}"
    );
    assert_eq!(harness.state().pending_image_jobs, 0);

    // The attachment must be persisted on flush.
    harness.state_mut().flush_current_note();
    assert_eq!(harness.state().repo.attachment_count().unwrap(), 1);
    let notes = harness
        .state()
        .repo
        .list_active_notes(NoteKind::Note, SortMode::Updated, None)
        .unwrap();
    assert!(notes[0].content.contains("attachment:"));
}

#[test]
fn dropped_unsupported_file_reports_error_and_inserts_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("data.txt");
    std::fs::write(&path, b"bukan gambar").unwrap();

    let mut harness = harness_with(state_with_note());
    harness.run();
    harness
        .input_mut()
        .dropped_files
        .push(Arc::new(TestDroppedFile { path }));
    harness.run();

    assert!(!harness.state().editor.buffer.contains("attachment:"));
    assert!(harness
        .state()
        .toasts
        .iter()
        .any(|t| t.error && t.text.contains("tidak didukung")));
}

#[test]
fn paste_image_toolbar_button_exists_and_reports_clipboard_failure() {
    let mut harness = harness_with(state_with_note());
    harness.run();

    // The button is present in the editor toolbar.
    assert!(harness.query_by_label("Tempel Gambar").is_some());

    harness.get_by_label("Tempel Gambar").click();
    harness.run();

    // In the headless test environment there is no image on the clipboard,
    // so the explicit button must surface a toast instead of failing silently.
    assert!(
        !harness.state().toasts.is_empty(),
        "explicit paste should report clipboard failure"
    );
}
