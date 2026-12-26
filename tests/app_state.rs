use std::time::{Duration, Instant};

use chillnote::app::{clamp_window_to_monitor, AppMode, AppState, ConfirmAction};
use chillnote::domain::calendar::{date_key, today_local};
use chillnote::domain::{NoteKind, Settings, SortMode, ThemeMode, WindowGeometry};
use chillnote::storage::export::ImportMode;
use chillnote::storage::images::process_rgba;
use chillnote::storage::Repository;
use tempfile::tempdir;

fn app_mem() -> AppState {
    AppState::new(Repository::open_in_memory().unwrap(), None)
}

fn wait_jobs(app: &mut AppState) {
    let start = Instant::now();
    while app.busy() && start.elapsed() < Duration::from_secs(5) {
        app.poll_jobs();
        std::thread::sleep(Duration::from_millis(10));
    }
    app.poll_jobs();
}

#[test]
fn app_starts_with_notes_and_autosave_flush_persists() {
    let mut repo = Repository::open_in_memory().unwrap();
    repo.create_note(NoteKind::Note, None, "Awal", true, "isi awal", 100)
        .unwrap();
    let mut app = AppState::new(repo, None);
    assert_eq!(app.mode, AppMode::Notes);
    assert_eq!(app.notes.len(), 1);
    assert_eq!(
        app.editor.note_id.as_deref(),
        Some(app.notes[0].id.as_str())
    );
    assert_eq!(app.editor.buffer, "isi awal");

    app.editor.buffer = "isi awal yang diperbarui".to_string();
    app.editor.dirty = true;
    app.flush_current_note();
    assert!(!app.editor.dirty);
    let saved = app.repo.get_note(&app.notes[0].id).unwrap().unwrap();
    assert_eq!(saved.content, "isi awal yang diperbarui");
    // Derived title follows content when title was not manual.
    let derived = app
        .repo
        .create_note(NoteKind::Note, None, "", false, "", 200)
        .unwrap();
    app.select_note(&derived.id);
    app.editor.buffer = "# Judul Baru\nisi".to_string();
    app.editor.dirty = true;
    app.flush_current_note();
    let saved = app.repo.get_note(&derived.id).unwrap().unwrap();
    assert_eq!(saved.title, "Judul Baru");
    assert_eq!(app.title_edit, "Judul Baru");
}

#[test]
fn switching_notes_flushes_pending_edits() {
    let mut app = app_mem();
    app.new_note();
    let first = app.editor.note_id.clone().unwrap();
    app.editor.buffer = "catatan pertama".to_string();
    app.editor.dirty = true;
    app.new_note();
    let second = app.editor.note_id.clone().unwrap();
    assert_ne!(first, second);
    let saved = app.repo.get_note(&first).unwrap().unwrap();
    assert_eq!(saved.content, "catatan pertama");
    app.select_note(&first);
    assert_eq!(app.editor.buffer, "catatan pertama");
}

#[test]
fn daily_template_draft_persists_only_after_edit() {
    let mut app = app_mem();
    app.switch_mode(AppMode::Daily);
    assert_eq!(app.mode, AppMode::Daily);
    let today = today_local();
    let key = date_key(today);
    let template = app.settings.render_daily_template(&key);
    assert_eq!(app.editor.buffer, template);
    assert_eq!(app.draft_date.as_deref(), Some(key.as_str()));
    assert!(app.editor.note_id.is_none());

    // Untouched template must not persist.
    app.editor.dirty = true;
    app.flush_current_note();
    assert!(app.repo.get_active_daily(&key).unwrap().is_none());
    assert!(!app.marked_dates.contains(&key));

    // Editing creates the daily note and marker.
    app.editor.buffer = format!("{template}- [ ] satu tugas");
    app.editor.dirty = true;
    app.flush_current_note();
    assert!(app.repo.get_active_daily(&key).unwrap().is_some());
    assert!(app.draft_date.is_none());
    assert!(app.editor.note_id.is_some());
    assert!(app.marked_dates.contains(&key));
}

#[test]
fn opening_today_triggers_rollover_and_trash_removes_marker() {
    let mut app = app_mem();
    let today = today_local();
    let yesterday = today.pred_opt().unwrap();
    app.repo
        .create_note(
            NoteKind::Daily,
            Some(&date_key(yesterday)),
            "",
            false,
            "- [x] selesai\n- [ ] belum",
            100,
        )
        .unwrap();
    app.switch_mode(AppMode::Daily);
    let today_key = date_key(today);
    let note = app.repo.get_active_daily(&today_key).unwrap().unwrap();
    assert!(note.content.contains("- [ ] belum"));
    assert!(app.editor.buffer.contains("- [ ] belum"));
    assert!(app.marked_dates.contains(&today_key));

    app.delete_daily_note();
    assert!(app.repo.get_active_daily(&today_key).unwrap().is_none());
    assert!(!app.marked_dates.contains(&today_key));
    // The editor shows a fresh draft for the same date.
    assert!(app.draft_date.is_some());
}

#[test]
fn trash_restore_permanent_and_empty_flows() {
    let mut app = app_mem();
    app.new_note();
    let id = app.editor.note_id.clone().unwrap();
    app.editor.buffer = "akan dihapus".to_string();
    app.editor.dirty = true;
    app.flush_current_note();
    app.delete_selected_note();
    assert!(app.notes.is_empty());
    assert!(app.repo.get_note(&id).unwrap().is_some());
    app.switch_mode(AppMode::Trash);
    assert_eq!(app.trash.len(), 1);

    app.restore_from_trash(&id);
    assert!(app.trash.is_empty());
    app.reload_notes();
    assert_eq!(app.notes.len(), 1);

    app.repo.trash_note(&id, 999).unwrap();
    app.reload_trash();
    app.confirm_permanent_delete(&id);
    assert!(app.trash.is_empty());
    assert!(app.repo.get_note(&id).unwrap().is_none());

    let n2 = app
        .repo
        .create_note(NoteKind::Note, None, "Lagi", true, "x", 1000)
        .unwrap();
    app.repo.trash_note(&n2.id, 1001).unwrap();
    app.reload_trash();
    app.confirm_empty_trash();
    assert!(app.trash.is_empty());
}

#[test]
fn tags_pin_sort_search_and_wikilinks() {
    let mut app = app_mem();
    app.new_note();
    let a = app.editor.note_id.clone().unwrap();
    app.editor.buffer = "satu #alpha".to_string();
    app.title_edit = "Satu".to_string();
    app.set_title_from_field("Satu".into());
    app.editor.dirty = true;
    app.flush_current_note();
    app.new_note();
    let b = app.editor.note_id.clone().unwrap();
    app.editor.buffer = "dua [[Satu]]".to_string();
    app.set_title_from_field("dua".into());
    app.editor.dirty = true;
    app.flush_current_note();

    app.reload_backlinks();
    app.toggle_pin(&a);
    app.reload_notes();
    assert_eq!(app.notes[0].id, a);
    assert!(app.notes[0].pinned);

    app.set_sort_mode(SortMode::Title);
    assert_eq!(app.settings.sort_mode, SortMode::Title);
    assert!(app.notes[0].pinned); // pinned stays first regardless of sort
                                  // Unpin to test title order.
    app.toggle_pin(&a);
    app.reload_notes();
    let titles: Vec<String> = app.notes.iter().map(|n| n.title.clone()).collect();
    assert_eq!(titles, vec!["dua", "Satu"]);

    app.set_tag_filter(Some("alpha".into()));
    assert_eq!(app.notes.len(), 1);
    assert_eq!(app.notes[0].id, a);
    app.set_tag_filter(None);

    app.open_search();
    app.search_query = "alpha".into();
    app.update_search_results();
    assert_eq!(app.search_results.len(), 1);
    app.open_search_result(0);
    assert!(!app.search_open);
    assert_eq!(app.selected_note_id.as_deref(), Some(a.as_str()));

    // Wiki link to existing note opens it.
    app.open_wiki_target("Satu");
    assert_eq!(app.editor.note_id.as_deref(), Some(a.as_str()));

    // Wiki link to missing note asks for confirmation then creates it.
    app.open_wiki_target("Ide Liburan");
    match app.confirm.clone() {
        Some(ConfirmAction::CreateWikiNote(title)) => {
            app.perform_confirm_action(ConfirmAction::CreateWikiNote(title));
        }
        other => panic!("unexpected confirm state: {other:?}"),
    }
    assert!(app.notes.iter().any(|n| n.title == "Ide Liburan"));
    assert_eq!(
        app.editor.note_id.as_deref(),
        Some(
            app.notes
                .iter()
                .find(|n| n.title == "Ide Liburan")
                .unwrap()
                .id
                .as_str()
        )
    );
    let _ = b;
}

#[test]
fn all_tasks_view_toggle_updates_source_note() {
    let mut app = app_mem();
    app.new_note();
    let note_id = app.editor.note_id.clone().unwrap();
    app.editor.buffer = "- [ ] tugas satu\n- [x] selesai".to_string();
    app.editor.dirty = true;
    app.flush_current_note();
    app.switch_mode(AppMode::Tasks);
    assert_eq!(app.tasks.len(), 2);
    let task = app
        .tasks
        .iter()
        .find(|t| t.text == "tugas satu")
        .unwrap()
        .clone();
    app.toggle_task_entry(&task);
    let updated = app.repo.get_note(&note_id).unwrap().unwrap();
    assert!(updated.content.contains("- [x] tugas satu"));
    let task = app
        .tasks
        .iter()
        .find(|t| t.text == "tugas satu")
        .unwrap()
        .clone();
    assert!(task.checked);
    app.open_task_source(&task);
    assert_eq!(app.mode, AppMode::Notes);
    assert_eq!(app.editor.note_id.as_deref(), Some(note_id.as_str()));
}

#[test]
fn settings_theme_font_template_and_pane() {
    let mut app = app_mem();
    app.set_font_size(50.0);
    assert_eq!(app.settings.editor_font_size, 24.0);
    app.set_font_size(1.0);
    assert_eq!(app.settings.editor_font_size, 12.0);
    app.set_font_size(17.0);
    app.set_daily_template("Harian {{date}}".into());
    app.set_sort_mode(SortMode::Created);
    app.set_sidebar_width(100.0, 1000.0);
    assert!((app.sidebar_width - 240.0).abs() < 0.001);
    assert_eq!(app.settings.sidebar_width, Some(240.0));
    app.set_sidebar_width(999.0, 1000.0);
    assert!((app.sidebar_width - 480.0).abs() < 0.001);
    assert_eq!(app.settings.sidebar_width, Some(480.0));
    app.settings.theme = ThemeMode::Light;
    app.save_settings_now();
    let loaded = app.repo.load_settings().unwrap();
    assert_eq!(loaded.theme, ThemeMode::Light);
    assert_eq!(loaded.editor_font_size, 17.0);
    assert_eq!(loaded.daily_template, "Harian {{date}}");
    assert_eq!(loaded.sort_mode, SortMode::Created);
}

#[test]
fn window_clamp_brings_offscreen_windows_back() {
    let geom = WindowGeometry {
        x: 9000.0,
        y: -400.0,
        width: 4000.0,
        height: 3000.0,
    };
    let clamped = clamp_window_to_monitor(geom, egui::vec2(1920.0, 1080.0));
    assert!(clamped.x >= 0.0 && clamped.x <= 1920.0);
    assert!(clamped.y >= 0.0 && clamped.y <= 1080.0);
    assert_eq!(clamped.width, 1920.0);
    assert_eq!(clamped.height, 1080.0);

    let normal = WindowGeometry {
        x: 100.0,
        y: 80.0,
        width: 1000.0,
        height: 700.0,
    };
    let same = clamp_window_to_monitor(normal, egui::vec2(1920.0, 1080.0));
    assert_eq!(same, normal);

    let tiny = WindowGeometry {
        x: 10.0,
        y: 10.0,
        width: 100.0,
        height: 100.0,
    };
    let grown = clamp_window_to_monitor(tiny, egui::vec2(1920.0, 1080.0));
    assert!(grown.width >= 480.0);
    assert!(grown.height >= 360.0);
}

#[test]
fn image_job_result_is_inserted_and_stored() {
    let mut app = app_mem();
    app.new_note();
    let note_id = app.editor.note_id.clone().unwrap();
    let rgba: Vec<u8> = [10u8, 20, 30, 255].repeat(16 * 16);
    let processed = process_rgba(&rgba, 16, 16).unwrap();
    app.image_tx
        .send(chillnote::app::ImageJobResult {
            note_id: Some(note_id.clone()),
            byte_index: 0,
            result: Ok(processed),
        })
        .unwrap();
    app.poll_jobs();
    assert!(app.editor.buffer.contains("attachment:"));
    assert!(app.editor.selected_image.is_some());
    assert_eq!(app.pending_image_jobs, 0);
    app.editor.dirty = true;
    app.flush_current_note();
    assert_eq!(app.repo.attachment_count().unwrap(), 1);
    let note = app.repo.get_note(&note_id).unwrap().unwrap();
    assert_eq!(
        app.repo.referenced_attachment_ids(&note_id).unwrap().len(),
        1
    );
    assert!(note.content.contains("attachment:"));
}

#[test]
fn autosave_waits_for_debounce_then_flushes() {
    let ctx = egui::Context::default();
    let mut app = app_mem();
    app.new_note();
    let id = app.editor.note_id.clone().unwrap();
    app.editor.buffer = "tersimpan otomatis".to_string();
    app.editor.dirty = true;
    // First tick records the edit time without saving yet.
    app.autosave_tick(&ctx);
    assert!(app.editor.dirty);
    assert_eq!(app.repo.get_note(&id).unwrap().unwrap().content, "");
    std::thread::sleep(Duration::from_millis(540));
    app.autosave_tick(&ctx);
    assert!(!app.editor.dirty);
    assert_eq!(
        app.repo.get_note(&id).unwrap().unwrap().content,
        "tersimpan otomatis"
    );
}

#[test]
fn image_job_error_shows_toast_and_leaves_note_unchanged() {
    let mut app = app_mem();
    app.new_note();
    let note_id = app.editor.note_id.clone().unwrap();
    app.editor.buffer = "isi tetap".to_string();
    app.image_tx
        .send(chillnote::app::ImageJobResult {
            note_id: Some(note_id.clone()),
            byte_index: 0,
            result: Err("gambar rusak".to_string()),
        })
        .unwrap();
    app.poll_jobs();
    assert!(app
        .toasts
        .iter()
        .any(|t| t.error && t.text.contains("Gagal memproses gambar")));
    assert_eq!(app.editor.buffer, "isi tetap");
    assert_eq!(app.pending_image_jobs, 0);
}

#[test]
fn export_import_worker_roundtrip() {
    let dir = tempdir().unwrap();
    let db_path = dir.path().join("app.db");
    let backup = dir.path().join("backup.json");
    {
        let repo = Repository::open(&db_path).unwrap();
        let mut app = AppState::new(repo, Some(db_path.clone()));
        app.new_note();
        app.editor.buffer = "catatan untuk diekspor".to_string();
        app.editor.dirty = true;
        app.flush_current_note();
        app.start_export_json(backup.clone());
        assert!(app.busy());
        wait_jobs(&mut app);
        assert!(!app.busy());
        assert!(backup.exists());
        assert!(app
            .toasts
            .iter()
            .any(|t| !t.error && t.text.contains("Ekspor JSON selesai")));

        // Replace import through the worker (after clearing via confirm).
        app.confirm = Some(ConfirmAction::ReplaceImport(backup.clone()));
        app.perform_confirm_action(ConfirmAction::ReplaceImport(backup.clone()));
        wait_jobs(&mut app);
        assert!(!app.busy());
        let notes = app.repo.list_all_active().unwrap();
        assert_eq!(notes.len(), 1);
        assert_eq!(notes[0].content, "catatan untuk diekspor");
    }
}

#[test]
fn markdown_export_worker_creates_zip() {
    let dir = tempdir().unwrap();
    let db_path = dir.path().join("app.db");
    let zip_path = dir.path().join("out.zip");
    let repo = Repository::open(&db_path).unwrap();
    let mut app = AppState::new(repo, Some(db_path.clone()));
    app.new_note();
    app.editor.buffer = "isi markdown".to_string();
    app.editor.dirty = true;
    app.flush_current_note();
    app.start_export_markdown(zip_path.clone());
    wait_jobs(&mut app);
    assert!(zip_path.exists());
    assert!(app
        .toasts
        .iter()
        .any(|t| t.text.contains("Ekspor Markdown selesai")));
    let _ = ImportMode::Merge;
    let _ = Settings::default();
}

#[test]
fn update_check_result_is_processed_without_touching_editor() {
    use chillnote::updater::UpdateStatus;

    let mut app = app_mem();
    app.new_note();
    app.editor.buffer = "isi penting".to_string();
    let buffer = app.editor.buffer.clone();
    let toast_count = app.toasts.len();
    app.update_in_flight = true;

    let status = UpdateStatus::Available {
        version: "v0.2.0".to_string(),
        url: "https://github.com/amdkholil/chillnote/releases/tag/v0.2.0".to_string(),
    };
    app.update_tx.send(status.clone()).unwrap();
    app.poll_jobs();

    assert_eq!(app.update_status, status);
    assert!(app.update_badge_visible);
    assert!(!app.update_in_flight);
    assert_eq!(app.toasts.len(), toast_count);
    assert_eq!(app.editor.buffer, buffer);
    assert_eq!(
        app.settings.last_notified_version.as_deref(),
        Some("v0.2.0")
    );
    assert!(app.settings.last_update_check.is_some());
}

#[test]
fn failed_update_check_is_silent_and_does_not_show_badge() {
    use chillnote::updater::UpdateStatus;

    let mut app = app_mem();
    app.new_note();
    app.editor.buffer = "catatan penting".to_string();
    let buffer = app.editor.buffer.clone();
    let toast_count = app.toasts.len();
    app.update_tx.send(UpdateStatus::Failed).unwrap();
    app.poll_jobs();
    assert_eq!(app.update_status, UpdateStatus::Failed);
    assert!(!app.update_badge_visible);
    assert_eq!(app.toasts.len(), toast_count);
    assert!(!app.update_in_flight);
    assert_eq!(app.editor.buffer, buffer);
}

#[test]
fn sticky_note_persists_and_saves_edits() {
    let dir = tempdir().unwrap();
    let db_path = dir.path().join("app.db");
    let mut repo = Repository::open(&db_path).unwrap();
    let note = repo
        .create_note(NoteKind::Note, None, "Sticky", true, "isi awal", 100)
        .unwrap();
    let mut app = AppState::new(repo, Some(db_path.clone()));

    app.set_sticky_note(Some(&note.id));
    assert_eq!(
        app.settings.sticky_note_id.as_deref(),
        Some(note.id.as_str())
    );
    assert_eq!(app.sticky_buffer, "isi awal");
    assert!(app.settings.autostart_enabled);
    assert_eq!(
        Repository::open(&db_path)
            .unwrap()
            .load_settings()
            .unwrap()
            .sticky_note_id,
        Some(note.id.clone())
    );

    app.sticky_buffer = "isi baru".to_string();
    app.sticky_dirty = true;
    app.save_sticky_now();
    assert_eq!(
        Repository::open(&db_path)
            .unwrap()
            .get_note(&note.id)
            .unwrap()
            .unwrap()
            .content,
        "isi baru"
    );

    app.set_sticky_note(None);
    assert_eq!(app.settings.sticky_note_id, None);
    assert!(app.sticky_buffer.is_empty());
}
