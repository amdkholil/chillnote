use std::io::{Cursor, Read};

use chillnote::domain::markdown::{image_token, parse_document};
use chillnote::domain::{NoteKind, Settings, SortMode, ThemeMode, WindowGeometry};
use chillnote::storage::export::ImportMode;
use chillnote::storage::images::{process_rgba, ProcessedImage};
use chillnote::storage::Repository;
use tempfile::tempdir;

fn processed(color: [u8; 4], w: u32, h: u32) -> ProcessedImage {
    let mut rgba = Vec::with_capacity((w * h * 4) as usize);
    for _ in 0..w * h {
        rgba.extend_from_slice(&color);
    }
    process_rgba(&rgba, w, h).unwrap()
}

#[test]
fn migrations_create_schema_at_current_version() {
    let repo = Repository::open_in_memory().unwrap();
    assert_eq!(repo.schema_version().unwrap(), 2);
    let archived: i64 = repo
        .conn
        .query_row(
            "SELECT COUNT(*) FROM pragma_table_info('notes') WHERE name = 'archived_at'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(archived, 1);
    for table in [
        "notes",
        "attachments",
        "note_attachments",
        "note_tags",
        "note_links",
        "notes_fts",
        "settings",
    ] {
        let count: i64 = repo
            .conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE name = ?1",
                [table],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(count, 1, "missing table {table}");
    }
}

#[test]
fn note_create_save_title_and_derived_data() {
    let mut repo = Repository::open_in_memory().unwrap();
    let note = repo
        .create_note(NoteKind::Note, None, "", false, "", 100)
        .unwrap();
    assert_eq!(note.title, "Untitled");

    let saved = repo
        .save_note_content(&note.id, "# Belanja bulanan\n- [ ] beli kopi #rumah", 200)
        .unwrap();
    assert_eq!(saved.title, "Belanja bulanan");
    assert_eq!(saved.plain_text, "Belanja bulanan\nbeli kopi #rumah");
    let tags: Vec<String> = repo
        .conn
        .prepare("SELECT tag FROM note_tags WHERE note_id = ?1")
        .unwrap()
        .query_map([&note.id], |r| r.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(tags, vec!["rumah"]);

    repo.set_note_title(&note.id, "Rencana", true, 300).unwrap();
    let saved = repo
        .save_note_content(&note.id, "Isi baru tanpa judul", 400)
        .unwrap();
    assert_eq!(saved.title, "Rencana");

    // FTS reflects updates.
    let hits = repo.search("baru", 10).unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].note_id, note.id);
}

#[test]
fn notes_sort_pin_trash_restore_delete() {
    let mut repo = Repository::open_in_memory().unwrap();
    let a = repo
        .create_note(NoteKind::Note, None, "Alpha", true, "a", 100)
        .unwrap();
    let b = repo
        .create_note(NoteKind::Note, None, "Beta", true, "b", 200)
        .unwrap();
    let c = repo
        .create_note(NoteKind::Note, None, "Gamma", true, "c", 300)
        .unwrap();

    let updated: Vec<String> = repo
        .list_active_notes(NoteKind::Note, SortMode::Updated, None)
        .unwrap()
        .into_iter()
        .map(|n| n.id)
        .collect();
    assert_eq!(updated, vec![c.id.clone(), b.id.clone(), a.id.clone()]);

    let by_title: Vec<String> = repo
        .list_active_notes(NoteKind::Note, SortMode::Title, None)
        .unwrap()
        .into_iter()
        .map(|n| n.title)
        .collect();
    assert_eq!(by_title, vec!["Alpha", "Beta", "Gamma"]);

    repo.set_pin(&a.id, true, 500).unwrap();
    let pinned_first = repo
        .list_active_notes(NoteKind::Note, SortMode::Updated, None)
        .unwrap();
    assert_eq!(pinned_first[0].id, a.id);
    assert!(pinned_first[0].pinned);

    repo.trash_note(&b.id, 600).unwrap();
    let active = repo
        .list_active_notes(NoteKind::Note, SortMode::Updated, None)
        .unwrap();
    assert!(!active.iter().any(|n| n.id == b.id));
    let trash = repo.list_trash().unwrap();
    assert_eq!(trash.len(), 1);
    assert_eq!(trash[0].id, b.id);
    assert!(repo.search("Beta", 10).unwrap().is_empty());

    let restored_id = repo.restore_note(&b.id, 700).unwrap();
    assert_eq!(restored_id, b.id);
    assert!(repo.list_trash().unwrap().is_empty());
    assert!(repo
        .list_active_notes(NoteKind::Note, SortMode::Updated, None)
        .unwrap()
        .iter()
        .any(|n| n.id == b.id));

    repo.trash_note(&b.id, 800).unwrap();
    repo.permanent_delete(&b.id).unwrap();
    assert!(repo.get_note(&b.id).unwrap().is_none());

    repo.trash_note(&c.id, 900).unwrap();
    repo.empty_trash().unwrap();
    assert!(repo.get_note(&c.id).unwrap().is_none());
}

#[test]
fn attachments_cleanup_and_shared_retention() {
    let mut repo = Repository::open_in_memory().unwrap();
    let img1 = processed([255, 0, 0, 255], 20, 10);
    let img2 = processed([0, 255, 0, 255], 20, 10);
    let att1 = repo.insert_attachment(&img1, 100).unwrap();
    let att2 = repo.insert_attachment(&img2, 100).unwrap();
    // Dedup by checksum.
    let att1_dup = repo.insert_attachment(&img1, 101).unwrap();
    assert_eq!(att1.id, att1_dup.id);
    assert_eq!(repo.attachment_count().unwrap(), 2);

    let content = format!(
        "{} dan {}",
        image_token(&att1.id, "a", 100.0, 50.0),
        image_token(&att2.id, "b", 80.0, 40.0)
    );
    let n1 = repo
        .create_note(NoteKind::Note, None, "Satu", true, &content, 100)
        .unwrap();
    let n2 = repo
        .create_note(
            NoteKind::Note,
            None,
            "Dua",
            true,
            &image_token(&att1.id, "a", 100.0, 50.0),
            100,
        )
        .unwrap();
    assert_eq!(repo.referenced_attachment_ids(&n1.id).unwrap().len(), 2);

    // Shared attachment retained when one note is permanently deleted.
    repo.permanent_delete(&n2.id).unwrap();
    assert!(repo.get_attachment(&att1.id).unwrap().is_some());
    assert!(repo.get_attachment(&att2.id).unwrap().is_some());

    // Removing image from the last referencing note allows cleanup.
    repo.save_note_content(&n1.id, "tanpa gambar", 200).unwrap();
    repo.cleanup_orphan_attachments().unwrap();
    assert_eq!(repo.attachment_count().unwrap(), 0);
    assert!(repo.get_attachment(&att1.id).unwrap().is_none());
}

#[test]
fn daily_markers_and_restore_merge() {
    let mut repo = Repository::open_in_memory().unwrap();
    let empty = repo
        .create_note(NoteKind::Daily, Some("2026-12-10"), "", false, "", 100)
        .unwrap();
    assert!(!repo
        .list_daily_dates_with_content()
        .unwrap()
        .contains("2026-12-10"));
    repo.save_note_content(&empty.id, "isi hari itu", 200)
        .unwrap();
    assert!(repo
        .list_daily_dates_with_content()
        .unwrap()
        .contains("2026-12-10"));

    repo.trash_note(&empty.id, 300).unwrap();
    assert!(!repo
        .list_daily_dates_with_content()
        .unwrap()
        .contains("2026-12-10"));

    // Create a new active note on the same date while the old one is in trash.
    let active = repo
        .create_note(
            NoteKind::Daily,
            Some("2026-12-10"),
            "",
            false,
            "konten baru",
            400,
        )
        .unwrap();
    let merged_id = repo.restore_note(&empty.id, 500).unwrap();
    assert_eq!(merged_id, active.id);
    let merged = repo.get_note(&active.id).unwrap().unwrap();
    assert!(merged.content.contains("konten baru"));
    assert!(merged.content.contains("isi hari itu"));
    assert!(repo.get_note(&empty.id).unwrap().is_none());
    let count: i64 = repo
        .conn
        .query_row(
            "SELECT COUNT(*) FROM notes WHERE kind='daily' AND daily_date='2026-12-10' AND deleted_at IS NULL",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(count, 1);
}

#[test]
fn rollover_moves_unfinished_tasks_once_and_keeps_completed() {
    let mut repo = Repository::open_in_memory().unwrap();
    repo.save_settings(&Settings::default()).unwrap();
    let yesterday = repo
        .create_note(
            NoteKind::Daily,
            Some("2026-12-16"),
            "",
            false,
            "# Kemarin\n- [x] selesai\n- [ ] belum satu\n  detail\n- [ ] belum dua",
            100,
        )
        .unwrap();
    assert!(repo.rollover_tasks("2026-12-17", 200).unwrap());
    let src = repo.get_note(&yesterday.id).unwrap().unwrap();
    assert!(src.content.contains("- [x] selesai"));
    assert!(!src.content.contains("belum satu"));
    let today = repo.get_active_daily("2026-12-17").unwrap().unwrap();
    assert!(today.content.contains("# 2026-12-17"));
    assert!(today.content.contains("- [ ] belum satu"));
    assert!(today.content.contains("  detail"));
    assert!(today.content.contains("- [ ] belum dua"));

    // Second call same day is a no-op.
    let snapshot = repo.get_note(&today.id).unwrap().unwrap().content;
    assert!(!repo.rollover_tasks("2026-12-17", 300).unwrap());
    assert_eq!(repo.get_note(&today.id).unwrap().unwrap().content, snapshot);
}

#[test]
fn rollover_no_unfinished_and_code_excluded() {
    let mut repo = Repository::open_in_memory().unwrap();
    repo.create_note(
        NoteKind::Daily,
        Some("2026-12-15"),
        "",
        false,
        "- [x] selesai\n```\n- [ ] dalam kode\n```",
        100,
    )
    .unwrap();
    assert!(!repo.rollover_tasks("2026-12-16", 200).unwrap());
    assert!(repo.get_active_daily("2026-12-16").unwrap().is_none());
    // Guard was set even though nothing moved.
    repo.create_note(
        NoteKind::Daily,
        Some("2026-12-20"),
        "",
        false,
        "- [ ] telat",
        300,
    )
    .unwrap();
    assert!(!repo.rollover_tasks("2026-12-16", 400).unwrap());
}

#[test]
fn search_prefix_case_recent_trash_and_fallback() {
    let mut repo = Repository::open_in_memory().unwrap();
    let n1 = repo
        .create_note(
            NoteKind::Note,
            None,
            "Resep kopi",
            true,
            "Panduan menyeduh kopi tubruk yang nikmat",
            100,
        )
        .unwrap();
    let n2 = repo
        .create_note(
            NoteKind::Note,
            None,
            "Belanja",
            true,
            "Beli kopi dan gula",
            200,
        )
        .unwrap();
    let n3 = repo
        .create_note(NoteKind::Note, None, "Terhapus", true, "kopi juga", 300)
        .unwrap();
    repo.trash_note(&n3.id, 350).unwrap();

    let hits = repo.search("KOPI", 10).unwrap();
    assert_eq!(hits.len(), 2);
    assert!(!hits.iter().any(|h| h.note_id == n3.id));

    // Word-prefix matching.
    let hits = repo.search("menyed", 10).unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].note_id, n1.id);
    assert!(hits[0].snippet.contains("menyeduh"));

    // Empty query returns recent active notes.
    let recent = repo.search("   ", 10).unwrap();
    assert_eq!(recent.len(), 2);
    assert_eq!(recent[0].note_id, n2.id);

    // No match.
    assert!(repo.search("zzzzz", 10).unwrap().is_empty());

    // Punctuation-only query falls back to substring LIKE.
    let hits = repo.search("...", 10).unwrap();
    assert!(hits.is_empty());
    let n4 = repo
        .create_note(NoteKind::Note, None, "Simbol", true, "c++ & rust", 400)
        .unwrap();
    let hits = repo.search("c++", 10).unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].note_id, n4.id);
}

#[test]
fn tags_filter_and_trash_exclusion() {
    let mut repo = Repository::open_in_memory().unwrap();
    let a = repo
        .create_note(NoteKind::Note, None, "A", true, "teks #alpha #beta", 100)
        .unwrap();
    let _b = repo
        .create_note(NoteKind::Note, None, "B", true, "teks #alpha", 200)
        .unwrap();
    let c = repo
        .create_note(NoteKind::Note, None, "C", true, "teks #gamma", 300)
        .unwrap();
    assert_eq!(
        repo.list_tags(NoteKind::Note).unwrap(),
        vec!["alpha", "beta", "gamma"]
    );

    let alpha = repo
        .list_active_notes(NoteKind::Note, SortMode::Updated, Some("alpha"))
        .unwrap();
    assert_eq!(alpha.len(), 2);
    assert!(alpha.iter().any(|n| n.id == a.id));

    repo.trash_note(&c.id, 400).unwrap();
    assert_eq!(
        repo.list_tags(NoteKind::Note).unwrap(),
        vec!["alpha", "beta"]
    );

    // Remove a tag from a saved note.
    repo.save_note_content(&a.id, "teks #beta", 500).unwrap();
    let alpha = repo
        .list_active_notes(NoteKind::Note, SortMode::Updated, Some("alpha"))
        .unwrap();
    assert_eq!(alpha.len(), 1);
    assert_ne!(alpha[0].id, a.id);
}

#[test]
fn wiki_links_backlinks_and_resolution() {
    let mut repo = Repository::open_in_memory().unwrap();
    let target = repo
        .create_note(NoteKind::Note, None, "Belanja", true, "daftar", 100)
        .unwrap();
    let source = repo
        .create_note(
            NoteKind::Note,
            None,
            "Rencana",
            true,
            "lihat [[ belanja ]] dan [[2026-12-17]]",
            200,
        )
        .unwrap();
    let daily = repo
        .create_note(
            NoteKind::Daily,
            Some("2026-12-17"),
            "",
            false,
            "hari ini",
            250,
        )
        .unwrap();

    let found = repo.find_active_by_title("BELANJA").unwrap().unwrap();
    assert_eq!(found.id, target.id);
    let found_daily = repo.find_active_by_title("2026-12-17").unwrap().unwrap();
    assert_eq!(found_daily.id, daily.id);
    assert!(repo.find_active_by_title("Tidak Ada").unwrap().is_none());

    let backlinks = repo.list_backlinks(&target.id, "Belanja").unwrap();
    assert_eq!(backlinks.len(), 1);
    assert_eq!(backlinks[0].id, source.id);
    // Self-links excluded.
    repo.save_note_content(&target.id, "daftar [[Belanja]]", 300)
        .unwrap();
    let backlinks = repo.list_backlinks(&target.id, "Belanja").unwrap();
    assert_eq!(backlinks.len(), 1);

    // Trashed source disappears from backlinks.
    repo.trash_note(&source.id, 400).unwrap();
    assert!(repo
        .list_backlinks(&target.id, "Belanja")
        .unwrap()
        .is_empty());
}

#[test]
fn all_tasks_collects_toggles_and_excludes_code_and_trash() {
    let mut repo = Repository::open_in_memory().unwrap();
    let note = repo
        .create_note(
            NoteKind::Note,
            None,
            "Tugas",
            true,
            "- [ ] satu\n- [x] dua\n```\n- [ ] kode\n```",
            100,
        )
        .unwrap();
    let daily = repo
        .create_note(
            NoteKind::Daily,
            Some("2026-12-17"),
            "",
            false,
            "- [ ] harian",
            200,
        )
        .unwrap();

    let tasks = repo.all_tasks().unwrap();
    assert_eq!(tasks.len(), 3);
    assert!(tasks
        .iter()
        .any(|t| t.note_id == note.id && !t.checked && t.text == "satu"));
    assert!(tasks
        .iter()
        .any(|t| t.note_id == note.id && t.checked && t.text == "dua"));
    let daily_task = tasks.iter().find(|t| t.note_id == daily.id).unwrap();
    assert_eq!(daily_task.note_title, "2026-12-17");
    assert!(!tasks.iter().any(|t| t.text == "kode"));

    // Toggle from overview persists in source note.
    let one = tasks.iter().find(|t| t.text == "satu").unwrap();
    repo.toggle_task(&note.id, one.checkbox_byte, 300).unwrap();
    let updated = repo.get_note(&note.id).unwrap().unwrap();
    assert!(updated.content.contains("- [x] satu"));
    let tasks = repo.all_tasks().unwrap();
    assert!(tasks.iter().find(|t| t.text == "satu").unwrap().checked);
    // Uncheck again via toggle.
    repo.toggle_task(&note.id, one.checkbox_byte, 350).unwrap();
    let updated = repo.get_note(&note.id).unwrap().unwrap();
    assert!(updated.content.contains("- [ ] satu"));

    repo.trash_note(&daily.id, 400).unwrap();
    let tasks = repo.all_tasks().unwrap();
    assert!(!tasks.iter().any(|t| t.note_id == daily.id));
}

#[test]
fn settings_roundtrip_defaults_and_clamping() {
    let mut repo = Repository::open_in_memory().unwrap();
    let defaults = repo.load_settings().unwrap();
    assert_eq!(defaults.theme, ThemeMode::Dark);
    assert_eq!(defaults.editor_font_size, 15.0);
    assert_eq!(defaults.sort_mode, SortMode::Updated);
    assert_eq!(defaults.daily_template, "# {{date}}\n\n");
    assert_eq!(
        defaults.render_daily_template("2026-12-17"),
        "# 2026-12-17\n\n"
    );
    assert!(defaults.update_check_enabled);
    assert_eq!(defaults.last_update_check, None);
    assert_eq!(defaults.last_notified_version, None);
    assert_eq!(defaults.language, chillnote::i18n::Language::Indonesian);

    let mut s = defaults.clone();
    s.theme = ThemeMode::Light;
    s.editor_font_size = 99.0;
    s.sort_mode = SortMode::Title;
    s.daily_template = "Hari {{date}}".to_string();
    s.pane_ratio = 0.4;
    s.window = Some(WindowGeometry {
        x: 10.0,
        y: 20.0,
        width: 900.0,
        height: 700.0,
    });
    s.last_rollover_date = Some("2026-12-17".to_string());
    s.update_check_enabled = false;
    s.last_update_check = Some(1_790_000_000);
    s.last_notified_version = Some("0.2.0".to_string());
    s.language = chillnote::i18n::Language::English;
    repo.save_settings(&s).unwrap();
    let loaded = repo.load_settings().unwrap();
    assert_eq!(loaded.theme, ThemeMode::Light);
    assert_eq!(loaded.editor_font_size, 24.0);
    assert_eq!(loaded.sort_mode, SortMode::Title);
    assert_eq!(loaded.daily_template, "Hari {{date}}");
    assert_eq!(loaded.window.unwrap().width, 900.0);
    assert_eq!(loaded.last_rollover_date.as_deref(), Some("2026-12-17"));
    assert!(!loaded.update_check_enabled);
    assert_eq!(loaded.last_update_check, Some(1_790_000_000));
    assert_eq!(loaded.last_notified_version.as_deref(), Some("0.2.0"));
    assert_eq!(loaded.language, chillnote::i18n::Language::English);
    assert_eq!(Settings::clamp_font_size(1.0), 12.0);
    assert_eq!(Settings::clamp_font_size(100.0), 24.0);
}

#[test]
fn deactivating_sticky_clears_persisted_sticky_note_id() {
    let mut repo = Repository::open_in_memory().unwrap();
    let mut s = repo.load_settings().unwrap_or_default();

    // Activate: the id must survive a save/load round-trip.
    s.sticky_note_id = Some("note-sticky".to_string());
    repo.save_settings(&s).unwrap();
    assert_eq!(
        repo.load_settings().unwrap().sticky_note_id.as_deref(),
        Some("note-sticky")
    );

    // Deactivate: the stored id must be removed, otherwise the sticky window
    // reappears on the next launch even though the user turned it off.
    s.sticky_note_id = None;
    repo.save_settings(&s).unwrap();
    assert_eq!(repo.load_settings().unwrap().sticky_note_id, None);
}

#[test]
fn json_export_import_roundtrip_with_images_and_trash_exclusion() {
    let mut src = Repository::open_in_memory().unwrap();
    let img = processed([10, 120, 200, 255], 64, 32);
    let att = src.insert_attachment(&img, 100).unwrap();
    let content = format!(
        "Catatan dengan gambar\n\n{}",
        image_token(&att.id, "foto", 200.0, 100.0)
    );
    let note = src
        .create_note(NoteKind::Note, None, "Bergambar", true, &content, 100)
        .unwrap();
    src.set_pin(&note.id, true, 110).unwrap();
    let daily = src
        .create_note(
            NoteKind::Daily,
            Some("2026-12-17"),
            "",
            false,
            "- [ ] tugas",
            120,
        )
        .unwrap();
    let trashed = src
        .create_note(NoteKind::Note, None, "Sampah", true, "dibuang", 130)
        .unwrap();
    src.trash_note(&trashed.id, 140).unwrap();

    let dir = tempdir().unwrap();
    let path = dir.path().join("export.json");
    src.export_json_to_file(&path).unwrap();

    let json: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(json["format"], "chillnote-export");
    assert_eq!(json["version"], 1);
    assert_eq!(json["notes"].as_array().unwrap().len(), 2);
    assert_eq!(json["attachments"].as_array().unwrap().len(), 1);
    assert!(!std::fs::read_to_string(&path).unwrap().contains("Sampah"));

    let mut dst = Repository::open_in_memory().unwrap();
    let summary = dst.import_json_from_file(&path, ImportMode::Merge).unwrap();
    assert_eq!(summary.notes_imported, 2);
    assert_eq!(summary.attachments_added, 1);

    let active = dst.list_all_active().unwrap();
    assert_eq!(active.len(), 2);
    let imported_note = active.iter().find(|n| n.kind == NoteKind::Note).unwrap();
    assert_ne!(imported_note.id, note.id);
    assert_eq!(imported_note.title, "Bergambar");
    assert!(imported_note.pinned);
    let imgs = parse_document(&imported_note.content).images();
    assert_eq!(imgs.len(), 1);
    assert_eq!(imgs[0].width, 200.0);
    assert_eq!(imgs[0].height, 100.0);
    // Image token was rewritten to the new attachment id, which has the bytes.
    assert_ne!(imgs[0].id, att.id);
    let new_att = dst.get_attachment(&imgs[0].id).unwrap().unwrap();
    assert_eq!(new_att.meta.mime, "image/jpeg");
    assert_eq!((new_att.meta.width, new_att.meta.height), (64, 32));
    assert_eq!(new_att.data, img.bytes);

    let imported_daily = active.iter().find(|n| n.kind == NoteKind::Daily).unwrap();
    assert_eq!(imported_daily.daily_date.as_deref(), Some("2026-12-17"));
    assert_ne!(imported_daily.id, daily.id);

    // Search works after import (FTS rebuilt).
    let hits = dst.search("gambar", 10).unwrap();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].title, "Bergambar");
}

#[test]
fn merge_import_preserves_data_combines_daily_and_dedupes_attachments() {
    let mut src = Repository::open_in_memory().unwrap();
    let img = processed([200, 10, 10, 255], 16, 16);
    let att = src.insert_attachment(&img, 100).unwrap();
    let content = format!("isi impor\n{}", image_token(&att.id, "x", 16.0, 16.0));
    let n = src
        .create_note(NoteKind::Note, None, "Sama", true, &content, 100)
        .unwrap();
    src.create_note(
        NoteKind::Daily,
        Some("2026-12-17"),
        "",
        false,
        "dari impor",
        110,
    )
    .unwrap();
    let dir = tempdir().unwrap();
    let path = dir.path().join("bundle.json");
    src.export_json_to_file(&path).unwrap();
    let raw = std::fs::read_to_string(&path).unwrap();
    assert!(raw.contains(&n.id));

    let mut dst = Repository::open_in_memory().unwrap();
    let existing = dst
        .create_note(NoteKind::Note, None, "Sama", true, "isi lama", 50)
        .unwrap();
    // Same attachment bytes already exist in dst.
    let existing_att = dst.insert_attachment(&img, 60).unwrap();
    dst.create_note(
        NoteKind::Daily,
        Some("2026-12-17"),
        "",
        false,
        "dari lokal",
        70,
    )
    .unwrap();
    // Another note with the same id as the exported note must not be overwritten.
    dst.conn
        .execute(
            "UPDATE notes SET id = ?1 WHERE id = ?2",
            [&n.id, &existing.id],
        )
        .unwrap();

    let summary = dst.import_json_from_file(&path, ImportMode::Merge).unwrap();
    assert_eq!(summary.notes_imported, 1);
    assert_eq!(summary.notes_merged, 1);
    assert_eq!(summary.attachments_reused, 1);
    assert_eq!(summary.attachments_added, 0);

    let all = dst.list_all_active().unwrap();
    let local = dst.get_note(&n.id).unwrap().unwrap();
    assert_eq!(local.content, "isi lama");
    let imported: Vec<_> = all
        .iter()
        .filter(|x| x.kind == NoteKind::Note && x.id != n.id)
        .collect();
    assert_eq!(imported.len(), 1);
    assert!(imported[0].content.starts_with("isi impor"));
    let imgs = parse_document(&imported[0].content).images();
    assert_eq!(imgs[0].id, existing_att.id);

    let daily = dst.get_active_daily("2026-12-17").unwrap().unwrap();
    assert!(daily.content.contains("dari lokal"));
    assert!(daily.content.contains("dari impor"));
    assert_eq!(dst.attachment_count().unwrap(), 1);
}

#[test]
fn replace_import_wipes_data_keeps_settings_and_validates() {
    let mut src = Repository::open_in_memory().unwrap();
    src.create_note(NoteKind::Note, None, "Ekspor", true, "konten ekspor", 100)
        .unwrap();
    let dir = tempdir().unwrap();
    let path = dir.path().join("bundle.json");
    src.export_json_to_file(&path).unwrap();

    let mut dst = Repository::open_in_memory().unwrap();
    let settings = Settings {
        theme: ThemeMode::Light,
        daily_template: "kustom".to_string(),
        ..Settings::default()
    };
    dst.save_settings(&settings).unwrap();
    dst.create_note(NoteKind::Note, None, "Lama", true, "akan hilang", 50)
        .unwrap();

    // Bad files leave data untouched.
    let bad = dir.path().join("bad.json");
    std::fs::write(&bad, "{ not json").unwrap();
    assert!(dst
        .import_json_from_file(&bad, ImportMode::Replace)
        .is_err());
    assert_eq!(dst.list_all_active().unwrap().len(), 1);

    let mut newer: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    newer["version"] = serde_json::json!(99);
    let newer_path = dir.path().join("newer.json");
    std::fs::write(&newer_path, serde_json::to_string(&newer).unwrap()).unwrap();
    assert!(dst
        .import_json_from_file(&newer_path, ImportMode::Replace)
        .is_err());
    assert_eq!(dst.list_all_active().unwrap().len(), 1);

    let bad_b64 = {
        let mut b: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        let img = processed([1, 2, 3, 255], 8, 8);
        let att = src.insert_attachment(&img, 100).unwrap();
        let _ = att;
        b["notes"][0]["content"] = serde_json::json!("x");
        b["attachments"] = serde_json::json!([{
            "id": "a1", "mime": "image/png", "width": 8, "height": 8,
            "sha256": "deadbeef", "byte_size": 3, "data_base64": "AAAA"
        }]);
        b
    };
    let bad_b64_path = dir.path().join("badb64.json");
    std::fs::write(&bad_b64_path, serde_json::to_string(&bad_b64).unwrap()).unwrap();
    assert!(dst
        .import_json_from_file(&bad_b64_path, ImportMode::Replace)
        .is_err());
    assert_eq!(dst.list_all_active().unwrap().len(), 1);

    let summary = dst
        .import_json_from_file(&path, ImportMode::Replace)
        .unwrap();
    assert_eq!(summary.notes_imported, 1);
    assert_eq!(summary.notes_merged, 0);
    let all = dst.list_all_active().unwrap();
    assert_eq!(all.len(), 1);
    assert_eq!(all[0].title, "Ekspor");
    assert_eq!(all[0].content, "konten ekspor");
    let loaded = dst.load_settings().unwrap();
    assert_eq!(loaded.theme, ThemeMode::Light);
    assert_eq!(loaded.daily_template, "kustom");
}

#[test]
fn markdown_zip_export_paths_and_links() {
    let mut repo = Repository::open_in_memory().unwrap();
    let img = processed([90, 90, 200, 255], 24, 12);
    let att = repo.insert_attachment(&img, 100).unwrap();
    let content = format!("Isi\n\n{}", image_token(&att.id, "foto", 120.0, 60.0));
    repo.create_note(NoteKind::Note, None, "Catatan/Satu", true, &content, 100)
        .unwrap();
    repo.create_note(
        NoteKind::Daily,
        Some("2026-12-17"),
        "",
        false,
        "harian",
        110,
    )
    .unwrap();

    let dir = tempdir().unwrap();
    let path = dir.path().join("export.zip");
    repo.export_markdown_zip(&path).unwrap();

    let file = std::fs::File::open(&path).unwrap();
    let mut archive = zip::ZipArchive::new(file).unwrap();
    let mut names: Vec<String> = (0..archive.len())
        .map(|i| archive.by_index(i).unwrap().name().unwrap().into_owned())
        .collect();
    names.sort();
    assert!(names.contains(&"daily/2026-12-17.md".to_string()));
    assert!(names.contains(&format!("attachments/{}.jpg", att.id)));
    assert!(names
        .iter()
        .any(|n| n.starts_with("notes/") && n.ends_with(".md")));
    let note_name = names
        .iter()
        .find(|n| n.starts_with("notes/"))
        .unwrap()
        .clone();
    let mut note_content = String::new();
    archive
        .by_name(&note_name)
        .unwrap()
        .read_to_string(&mut note_content)
        .unwrap();
    assert!(note_content.contains(&format!("![foto](attachments/{}.jpg)", att.id)));
    assert!(!note_content.contains("attachment:"));
}

#[test]
fn attachment_paste_flow_stores_and_serves_data() {
    let mut repo = Repository::open_in_memory().unwrap();
    let img = processed([1, 200, 3, 255], 32, 16);
    let att = repo.insert_attachment(&img, 500).unwrap();
    assert_eq!(att.mime, "image/jpeg");
    assert_eq!((att.width, att.height), (32, 16));
    let fetched = repo.get_attachment(&att.id).unwrap().unwrap();
    assert_eq!(fetched.data, img.bytes);
    assert_eq!(fetched.meta.byte_size, img.bytes.len() as u32);
}

#[test]
fn file_reopen_persists_notes() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("chillnote.db");
    {
        let mut repo = Repository::open(&path).unwrap();
        repo.create_note(NoteKind::Note, None, "Persisten", true, "tetap ada", 100)
            .unwrap();
    }
    let repo = Repository::open(&path).unwrap();
    let notes = repo
        .list_active_notes(NoteKind::Note, SortMode::Updated, None)
        .unwrap();
    assert_eq!(notes.len(), 1);
    assert_eq!(notes[0].title, "Persisten");
    // In-memory export helper through cursor reader still works.
    let mut buf = Vec::new();
    repo.write_json_bundle(&mut buf).unwrap();
    let mut other = Repository::open_in_memory().unwrap();
    let summary = other
        .import_json_reader(Cursor::new(buf), ImportMode::Replace)
        .unwrap();
    assert_eq!(summary.notes_imported, 1);
}

#[test]
fn archive_hides_note_from_active_views_and_preserves_it() {
    let mut repo = Repository::open_in_memory().unwrap();
    let note = repo
        .create_note(
            NoteKind::Note,
            None,
            "Arsipkan",
            true,
            "- [ ] tugas #arsip",
            100,
        )
        .unwrap();
    repo.create_note(
        NoteKind::Note,
        None,
        "Tetap aktif",
        true,
        "catatan biasa",
        101,
    )
    .unwrap();

    repo.archive_note(&note.id, 200).unwrap();
    assert_eq!(
        repo.list_archived_notes(SortMode::Updated).unwrap().len(),
        1
    );
    assert_eq!(
        repo.list_active_notes(NoteKind::Note, SortMode::Updated, None)
            .unwrap()
            .len(),
        1
    );
    assert_eq!(repo.list_all_active().unwrap().len(), 2);
    assert!(!repo
        .list_tags(NoteKind::Note)
        .unwrap()
        .contains(&"arsip".to_string()));
    assert!(repo.search("Arsipkan", 10).unwrap().is_empty());
    assert!(repo.all_tasks().unwrap().is_empty());
    assert_eq!(
        repo.get_note(&note.id).unwrap().unwrap().archived_at,
        Some(200)
    );

    // JSON export/import preserves archived state.
    let mut buf = Vec::new();
    repo.write_json_bundle(&mut buf).unwrap();
    let mut imported = Repository::open_in_memory().unwrap();
    imported
        .import_json_reader(std::io::Cursor::new(buf), ImportMode::Replace)
        .unwrap();
    assert_eq!(
        imported
            .list_archived_notes(SortMode::Updated)
            .unwrap()
            .len(),
        1
    );

    // Unarchive restores visibility.
    repo.unarchive_note(&note.id, 300).unwrap();
    assert!(repo
        .list_archived_notes(SortMode::Updated)
        .unwrap()
        .is_empty());
    assert_eq!(
        repo.list_active_notes(NoteKind::Note, SortMode::Updated, None)
            .unwrap()
            .len(),
        2
    );

    // Trashing an archived note and restoring returns it to active list.
    repo.archive_note(&note.id, 400).unwrap();
    repo.trash_note(&note.id, 401).unwrap();
    repo.restore_note(&note.id, 402).unwrap();
    assert_eq!(repo.get_note(&note.id).unwrap().unwrap().archived_at, None);
    assert!(repo
        .list_archived_notes(SortMode::Updated)
        .unwrap()
        .is_empty());
}
