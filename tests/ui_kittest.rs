use chillnote::app::{AppMode, AppState, ConfirmAction};
use chillnote::domain::{NoteKind, SortMode, ThemeMode};
use chillnote::storage::Repository;
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;

fn state_with_notes() -> AppState {
    let mut repo = Repository::open_in_memory().unwrap();
    repo.create_note(
        NoteKind::Note,
        None,
        "Catatan A",
        true,
        "halo dunia #alpha",
        100,
    )
    .unwrap();
    AppState::new(repo, None)
}

fn harness_with(state: AppState) -> Harness<'static, AppState> {
    Harness::builder()
        .with_size(egui::vec2(1280.0, 820.0))
        .with_accessibility_check(false)
        .build_ui_state(|ui, app: &mut AppState| app.render(ui), state)
}

#[test]
fn kittest_notes_view_create_note_and_switch_modes() {
    let mut harness = harness_with(state_with_notes());
    harness.run();

    // The existing note is listed and its content is loaded in the editor.
    assert!(harness.query_by_label("Catatan A").is_some());
    assert_eq!(
        harness.state().selected_note_id.as_deref(),
        Some(harness.state().notes[0].id.as_str())
    );

    // Clicking "+ Baru" creates a new note.
    harness.get_by_label("Baru").click();
    harness.run();
    assert_eq!(harness.state().notes.len(), 2);
    assert!(harness.state().editor.note_id.is_some());

    // Switching to Daily mode shows the calendar.
    harness.get_by_label("Harian").click();
    harness.run();
    assert_eq!(harness.state().mode, AppMode::Daily);
    assert!(harness.query_by_label("Kalender").is_some());
}

#[test]
fn kittest_top_bar_is_compact_with_vector_icon() {
    let mut harness = harness_with(state_with_notes());
    harness.run();

    // The app bar is a lightweight drawn vector icon plus compact tabs;
    // there is no image texture or wordmark text in the header anymore.
    assert!(harness.query_all_by_label("Catatan").next().is_some());
    assert!(harness.query_all_by_label("Harian").next().is_some());
    assert!(harness.query_by_label("ChillNote").is_none());
}

#[test]
fn kittest_calendar_card_fits_inside_sidebar() {
    let mut state = state_with_notes();
    state.switch_mode(AppMode::Daily);
    let mut harness = harness_with(state);
    harness.run();

    // The month nav buttons and calendar grid must stay inside the sidebar,
    // not get clipped by the draggable divider on the right.
    let sidebar_right = 8.0 + harness.state().sidebar_width;
    for label in ["«", "»"] {
        let rect = harness.get_by_label(label).rect();
        assert!(
            rect.right() <= sidebar_right - 8.0,
            "{label} button overflows sidebar: right={}, sidebar_right={}",
            rect.right(),
            sidebar_right
        );
    }
}

#[test]
fn kittest_calendar_navigation_and_today() {
    let mut state = state_with_notes();
    state.switch_mode(AppMode::Daily);
    let original_month = state.cal_month;
    let mut harness = harness_with(state);
    harness.run();

    harness.get_by_label("»").click();
    harness.run();
    let after_next = harness.state().cal_month;
    assert_ne!(after_next, original_month);

    harness.get_by_label("Hari ini").click();
    harness.run();
    assert_eq!(harness.state().cal_month, original_month);
    assert_eq!(
        harness.state().selected_date,
        chillnote::domain::calendar::today_local()
    );
}

#[test]
fn kittest_search_overlay_opens_result_with_enter() {
    let mut state = state_with_notes();
    state.open_search();
    state.search_query = "alpha".to_string();
    state.update_search_results();
    assert_eq!(state.search_results.len(), 1);
    let target_id = state.search_results[0].note_id.clone();

    let mut harness = harness_with(state);
    harness.run();
    assert!(harness.state().search_open);

    harness.key_press(egui::Key::Enter);
    harness.run();
    assert!(!harness.state().search_open);
    assert_eq!(harness.state().mode, AppMode::Notes);
    assert_eq!(
        harness.state().selected_note_id.as_deref(),
        Some(target_id.as_str())
    );
}

#[test]
fn kittest_search_overlay_escape_closes() {
    let mut state = state_with_notes();
    state.open_search();
    let mut harness = harness_with(state);
    harness.run();
    harness.key_press(egui::Key::Escape);
    harness.run();
    assert!(!harness.state().search_open);
}

#[test]
fn kittest_all_tasks_toggle_from_view() {
    let mut repo = Repository::open_in_memory().unwrap();
    let note = repo
        .create_note(NoteKind::Note, None, "Tugas", true, "- [ ] beli kopi", 100)
        .unwrap();
    repo.create_note(
        NoteKind::Daily,
        Some("2026-12-17"),
        "",
        false,
        "- [ ] harian",
        110,
    )
    .unwrap();
    let mut state = AppState::new(repo, None);
    state.switch_mode(AppMode::Tasks);
    let mut harness = harness_with(state);
    harness.run();

    assert!(harness.query_by_label("Semua Tugas").is_some());
    assert!(harness.query_by_label("beli kopi").is_some());
    assert!(harness.query_by_label("harian").is_some());

    harness.get_by_label("beli kopi").click();
    harness.run();
    let updated = harness.state().repo.get_note(&note.id).unwrap().unwrap();
    assert!(updated.content.contains("- [x] beli kopi"));
}

#[test]
fn kittest_trash_empty_confirmation_modal() {
    let mut repo = Repository::open_in_memory().unwrap();
    let note = repo
        .create_note(NoteKind::Note, None, "Buang", true, "isi", 100)
        .unwrap();
    repo.trash_note(&note.id, 110).unwrap();
    let mut state = AppState::new(repo, None);
    state.switch_mode(AppMode::Trash);
    let mut harness = harness_with(state);
    harness.run();

    harness.get_by_label("Kosongkan sampah").click();
    harness.run();
    assert!(matches!(
        harness.state().confirm,
        Some(ConfirmAction::EmptyTrash)
    ));

    // Two buttons share this label (header + confirm dialog); click the last.
    let nodes: Vec<_> = harness.query_all_by_label("Kosongkan sampah").collect();
    nodes[nodes.len() - 1].click();
    harness.run();
    assert!(harness.state().confirm.is_none());
    assert!(harness.state().trash.is_empty());
    assert_eq!(harness.state().repo.list_trash().unwrap().len(), 0);
}

#[test]
fn kittest_editor_renders_formatting_checklist_and_inline_image() {
    use chillnote::domain::markdown::image_token;
    use chillnote::storage::images::process_rgba;

    let mut repo = Repository::open_in_memory().unwrap();
    let rgba: Vec<u8> = [20u8, 120, 220, 255].repeat(24 * 12);
    let processed = process_rgba(&rgba, 24, 12).unwrap();
    let att = repo.insert_attachment(&processed, 10).unwrap();
    let content = format!(
        "# Judul\n\n**tebal** *miring* `kode` ~~coret~~ <u>garis</u>\n\n- [ ] tugas pertama\n\n{} \n\n> kutipan\n\n---\n\n[situs](https://example.com) #tag",
        image_token(&att.id, "foto", 120.0, 60.0)
    );
    repo.create_note(NoteKind::Note, None, "Kaya", true, &content, 100)
        .unwrap();
    let mut state = AppState::new(repo, None);
    state.switch_mode(chillnote::app::AppMode::Notes);
    let mut harness = harness_with(state);
    harness.run();

    let geo = harness.state().editor.last_geometry.clone();
    assert_eq!(
        geo.checkboxes.len(),
        1,
        "task checkbox should have geometry"
    );
    assert_eq!(geo.images.len(), 1, "image should have geometry");
    assert!((geo.images[0].width - 120.0).abs() < 0.01);
    assert!((geo.images[0].height - 60.0).abs() < 0.01);
    assert_eq!(geo.rules.len(), 1, "horizontal rule geometry should exist");

    // Click the custom-painted checkbox to toggle it in place.
    let cb_pos = geo.checkboxes[0].rect.center();
    harness
        .input_mut()
        .events
        .push(egui::Event::PointerMoved(cb_pos));
    harness.input_mut().events.push(egui::Event::PointerButton {
        pos: cb_pos,
        button: egui::PointerButton::Primary,
        pressed: true,
        modifiers: egui::Modifiers::NONE,
    });
    harness.input_mut().events.push(egui::Event::PointerButton {
        pos: cb_pos,
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: egui::Modifiers::NONE,
    });
    harness.run();
    assert!(harness
        .state()
        .editor
        .buffer
        .contains("- [x] tugas pertama"));

    // Click the inline image to select it.
    let img_pos = geo.images[0].rect.center();
    harness
        .input_mut()
        .events
        .push(egui::Event::PointerMoved(img_pos));
    harness.input_mut().events.push(egui::Event::PointerButton {
        pos: img_pos,
        button: egui::PointerButton::Primary,
        pressed: true,
        modifiers: egui::Modifiers::NONE,
    });
    harness.input_mut().events.push(egui::Event::PointerButton {
        pos: img_pos,
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: egui::Modifiers::NONE,
    });
    harness.run();
    assert!(harness.state().editor.selected_image.is_some());

    // Drag the bottom-right handle to resize the inline image; aspect ratio stays 2:1.
    harness.run();
    let rect = harness.state().editor.last_geometry.images[0].rect;
    let start = rect.right_bottom();
    harness
        .input_mut()
        .events
        .push(egui::Event::PointerMoved(start));
    harness.run();
    harness
        .input_mut()
        .events
        .push(egui::Event::PointerMoved(start));
    harness.input_mut().events.push(egui::Event::PointerButton {
        pos: start,
        button: egui::PointerButton::Primary,
        pressed: true,
        modifiers: egui::Modifiers::NONE,
    });
    harness.run();
    let mid = start + egui::vec2(20.0, 10.0);
    harness
        .input_mut()
        .events
        .push(egui::Event::PointerMoved(mid));
    harness.run();
    let end = start + egui::vec2(40.0, 20.0);
    harness
        .input_mut()
        .events
        .push(egui::Event::PointerMoved(end));
    harness.run();
    harness.input_mut().events.push(egui::Event::PointerButton {
        pos: end,
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: egui::Modifiers::NONE,
    });
    harness.run();

    let buffer = harness.state().editor.buffer.clone();
    assert!(
        buffer.contains("?w=160&h=80)"),
        "image token should be resized to 160x80, got: {buffer} selected={:?} drag={:?}",
        harness.state().editor.selected_image,
        harness.state().editor.drag.is_some()
    );
    // The stored attachment bytes/intrinsic dimensions stay untouched.
    let stored = harness
        .state()
        .repo
        .get_attachment(&att.id)
        .unwrap()
        .unwrap();
    assert_eq!((stored.meta.width, stored.meta.height), (24, 12));
}

#[test]
fn kittest_global_shortcuts_open_search_and_create_note() {
    let state = state_with_notes();
    let mut harness = harness_with(state);
    harness.run();
    let before = harness.state().notes.len();

    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::K);
    harness.run();
    assert!(harness.state().search_open);

    harness.key_press(egui::Key::Escape);
    harness.run();
    assert!(!harness.state().search_open);

    harness.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::N);
    harness.run();
    assert_eq!(harness.state().notes.len(), before + 1);
}

#[test]
fn kittest_settings_theme_switch_and_shortcuts_visible() {
    let state = state_with_notes();
    let mut harness = harness_with(state);
    harness.run();
    harness.get_by_label("Pengaturan").click();
    harness.run();
    assert_eq!(harness.state().mode, AppMode::Settings);
    assert!(harness.query_by_label("Pintasan Keyboard").is_some());
    assert!(harness.query_by_label("Ctrl+K").is_some());

    harness.get_by_label("Terang").click();
    harness.run();
    assert_eq!(harness.state().settings.theme, ThemeMode::Light);
    assert!(!harness.state().palette.dark);
}

#[test]
fn kittest_sort_combo_and_tag_chip_filter() {
    let mut repo = Repository::open_in_memory().unwrap();
    repo.create_note(NoteKind::Note, None, "Alpha", true, "satu #alpha", 100)
        .unwrap();
    repo.create_note(NoteKind::Note, None, "Beta", true, "dua", 200)
        .unwrap();
    let mut state = AppState::new(repo, None);
    state.set_sort_mode(SortMode::Title);
    let mut harness = harness_with(state);
    harness.run();

    assert!(harness.query_by_label("#alpha").is_some());
    harness.get_by_label("#alpha").click();
    harness.run();
    assert_eq!(harness.state().notes.len(), 1);
    assert_eq!(harness.state().notes[0].title, "Alpha");

    harness.get_by_label("Semua").click();
    harness.run();
    assert_eq!(harness.state().notes.len(), 2);
    assert!(harness.state().tag_filter.is_none());
}

#[test]
fn kittest_settings_update_preference_and_manual_check() {
    let mut harness = harness_with(state_with_notes());
    harness.run();
    harness.get_by_label("Pengaturan").click();
    harness.run();

    assert!(harness.query_by_label("Pembaruan").is_some());
    harness
        .get_by_label("Cek versi baru saat aplikasi dibuka")
        .click();
    harness.run();
    assert!(!harness.state().settings.update_check_enabled);
    harness
        .get_by_label("Cek versi baru saat aplikasi dibuka")
        .click();
    harness.run();
    assert!(harness.state().settings.update_check_enabled);

    harness.get_by_label("Periksa sekarang").click();
    harness.run();
    assert!(
        harness.state().update_in_flight
            || harness.state().update_status != chillnote::updater::UpdateStatus::Idle
    );
}

#[test]
fn kittest_update_badge_can_be_dismissed() {
    use chillnote::updater::UpdateStatus;

    let mut state = state_with_notes();
    state.update_status = UpdateStatus::Available {
        version: "v0.2.0".to_string(),
        url: "https://github.com/amdkholil/chillnote/releases/tag/v0.2.0".to_string(),
    };
    state.update_badge_visible = true;
    let mut harness = harness_with(state);
    harness.run();

    assert!(harness.query_by_label("Pembaruan v0.2.0").is_some());
    harness.get_by_label("Tutup").click();
    harness.run();
    assert!(!harness.state().update_badge_visible);
    assert_eq!(
        harness.state().settings.last_notified_version.as_deref(),
        Some("v0.2.0")
    );
}

#[test]
fn kittest_language_switch_to_english() {
    let mut harness = harness_with(state_with_notes());
    harness.run();
    harness.get_by_label("Pengaturan").click();
    harness.run();

    harness.get_by_label("English").click();
    harness.run();

    assert_eq!(harness.state().lang, chillnote::i18n::Language::English);
    assert_eq!(harness.state().s.tab_notes, "Notes");
    assert!(harness.query_all_by_label("Settings").next().is_some());
    assert!(harness.query_all_by_label("Language").next().is_some());
    assert_eq!(
        harness.state().repo.load_settings().unwrap().language,
        chillnote::i18n::Language::English
    );

    // Switch back to Indonesian.
    harness.get_by_label("Indonesia").click();
    harness.run();
    assert_eq!(harness.state().lang, chillnote::i18n::Language::Indonesian);
    assert!(harness.query_all_by_label("Pengaturan").next().is_some());
}

#[test]
fn kittest_notes_archive_and_unarchive_flow() {
    let mut repo = Repository::open_in_memory().unwrap();
    repo.create_note(NoteKind::Note, None, "Satu", true, "isi satu", 100)
        .unwrap();
    repo.create_note(NoteKind::Note, None, "Dua", true, "isi dua", 101)
        .unwrap();
    let mut harness = harness_with(AppState::new(repo, None));
    harness.run();

    // Archive the first note from its card.
    let buttons: Vec<_> = harness.query_all_by_label("Arsip").collect();
    // Header toggle + one action per note card.
    assert_eq!(buttons.len(), 3);
    buttons[1].click();
    harness.run();
    assert_eq!(harness.state().archived_count, 1);
    assert_eq!(harness.state().notes.len(), 1);
    assert!(harness.query_by_label("Satu").is_some() ^ harness.query_by_label("Dua").is_some());

    // Open the archive view via the header toggle.
    harness.get_by_label("Arsip (1)").click();
    harness.run();
    assert!(harness.state().notes_view_archived);
    assert_eq!(harness.state().notes.len(), 1);

    // Unarchive it and go back.
    harness.get_by_label("Keluarkan").click();
    harness.run();
    assert_eq!(harness.state().archived_count, 0);
    harness
        .query_all_by_label("Catatan")
        .last()
        .unwrap()
        .click();
    harness.run();
    assert!(!harness.state().notes_view_archived);
    assert_eq!(harness.state().notes.len(), 2);
}

#[test]
fn kittest_sticky_toggle_from_notes_sidebar() {
    let mut harness = harness_with(state_with_notes());
    harness.run();

    let note_id = harness.state().notes[0].id.clone();
    harness.get_by_label("Sticky").click();
    harness.run();

    assert_eq!(
        harness.state().settings.sticky_note_id.as_deref(),
        Some(note_id.as_str())
    );
    assert!(harness.state().settings.autostart_enabled);
    assert_eq!(
        harness.state().sticky_buffer,
        harness.state().notes[0].content
    );

    harness.get_by_label("Sticky").click();
    harness.run();
    assert_eq!(harness.state().settings.sticky_note_id, None);
}
