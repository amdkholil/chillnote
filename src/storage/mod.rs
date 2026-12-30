//! SQLite repository, migrations, derived indices, search, tags, links, tasks.

pub mod export;
pub mod images;
pub mod migrations;

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use rusqlite::{params, Connection, OptionalExtension};
use uuid::Uuid;

use crate::domain::calendar::parse_date_key;
use crate::domain::markdown::{
    self, derive, derive_title, normalize_link_target, take_unchecked_task_lines,
};
use crate::domain::{
    now_unix, Attachment, AttachmentWithData, Note, NoteKind, SearchHit, Settings, SortMode,
    TaskEntry, ThemeMode, WindowGeometry,
};

#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("database: {0}")]
    Sql(#[from] rusqlite::Error),
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error("json: {0}")]
    Json(#[from] serde_json::Error),
    #[error("image: {0}")]
    Image(String),
    #[error("zip: {0}")]
    Zip(String),
    #[error("{0}")]
    Other(String),
}

pub type Result<T> = std::result::Result<T, AppError>;

pub struct Repository {
    pub conn: Connection,
}

impl std::fmt::Debug for Repository {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Repository").finish_non_exhaustive()
    }
}

const NOTE_COLUMNS: &str = "id, kind, daily_date, title, title_manual, content, plain_text, pinned, pinned_at, created_at, updated_at, deleted_at, archived_at";

fn row_to_note(row: &rusqlite::Row<'_>) -> rusqlite::Result<Note> {
    let kind: String = row.get(1)?;
    Ok(Note {
        id: row.get(0)?,
        kind: NoteKind::parse(&kind),
        daily_date: row.get(2)?,
        title: row.get(3)?,
        title_manual: row.get::<_, i64>(4)? != 0,
        content: row.get(5)?,
        plain_text: row.get(6)?,
        pinned: row.get::<_, i64>(7)? != 0,
        pinned_at: row.get(8)?,
        created_at: row.get(9)?,
        updated_at: row.get(10)?,
        deleted_at: row.get(11)?,
        archived_at: row.get(12)?,
    })
}

fn open_connection(path: &Path, is_memory: bool) -> Result<Connection> {
    let conn = if is_memory {
        Connection::open_in_memory()?
    } else {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        Connection::open(path)?
    };
    conn.pragma_update(None, "foreign_keys", "ON")?;
    conn.busy_timeout(std::time::Duration::from_millis(5000))?;
    if !is_memory {
        let _ = conn.pragma_update(None, "journal_mode", "WAL");
        let _ = conn.pragma_update(None, "synchronous", "NORMAL");
    }
    Ok(conn)
}

fn write_derived(conn: &Connection, note_id: &str, derived: &markdown::Derived) -> Result<()> {
    conn.execute("DELETE FROM note_tags WHERE note_id = ?1", params![note_id])?;
    for tag in &derived.tags {
        conn.execute(
            "INSERT OR IGNORE INTO note_tags(note_id, tag) VALUES (?1, ?2)",
            params![note_id, tag],
        )?;
    }
    conn.execute(
        "DELETE FROM note_links WHERE note_id = ?1",
        params![note_id],
    )?;
    for target in &derived.links {
        conn.execute(
            "INSERT OR IGNORE INTO note_links(note_id, target) VALUES (?1, ?2)",
            params![note_id, target],
        )?;
    }
    conn.execute(
        "DELETE FROM note_attachments WHERE note_id = ?1",
        params![note_id],
    )?;
    for attachment_id in &derived.attachment_ids {
        conn.execute(
            "INSERT OR IGNORE INTO note_attachments(note_id, attachment_id)
             SELECT ?1, ?2 WHERE EXISTS (SELECT 1 FROM attachments WHERE id = ?2)",
            params![note_id, attachment_id],
        )?;
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn insert_note_full(
    conn: &Connection,
    id: &str,
    kind: NoteKind,
    daily_date: Option<&str>,
    title: &str,
    title_manual: bool,
    content: &str,
    pinned: bool,
    pinned_at: Option<i64>,
    created_at: i64,
    updated_at: i64,
    deleted_at: Option<i64>,
    archived_at: Option<i64>,
) -> Result<Note> {
    let derived = derive(content);
    let resolved_title = match kind {
        NoteKind::Daily => daily_date.unwrap_or(title).to_string(),
        NoteKind::Note => {
            if title_manual {
                title.to_string()
            } else {
                derive_title(content)
            }
        }
    };
    conn.execute(
        "INSERT INTO notes (id, kind, daily_date, title, title_manual, content, plain_text, pinned, pinned_at, created_at, updated_at, deleted_at, archived_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
        params![
            id,
            kind.as_str(),
            daily_date,
            resolved_title,
            title_manual as i64,
            content,
            derived.plain_text,
            pinned as i64,
            pinned_at,
            created_at,
            updated_at,
            deleted_at,
            archived_at
        ],
    )?;
    write_derived(conn, id, &derived)?;
    Ok(Note {
        id: id.to_string(),
        kind,
        daily_date: daily_date.map(|s| s.to_string()),
        title: resolved_title,
        title_manual,
        content: content.to_string(),
        plain_text: derived.plain_text,
        pinned,
        pinned_at,
        created_at,
        updated_at,
        deleted_at,
        archived_at,
    })
}

fn load_note(conn: &Connection, id: &str) -> Result<Option<Note>> {
    let sql = format!("SELECT {NOTE_COLUMNS} FROM notes WHERE id = ?1");
    Ok(conn.query_row(&sql, params![id], row_to_note).optional()?)
}

fn save_content_in(conn: &Connection, id: &str, content: &str, now: i64) -> Result<Note> {
    let mut note = load_note(conn, id)?
        .ok_or_else(|| AppError::Other(format!("catatan {id} tidak ditemukan")))?;
    let derived = derive(content);
    let title = match note.kind {
        NoteKind::Daily => note.daily_date.clone().unwrap_or_default(),
        NoteKind::Note => {
            if note.title_manual {
                note.title.clone()
            } else {
                derive_title(content)
            }
        }
    };
    conn.execute(
        "UPDATE notes SET title = ?1, content = ?2, plain_text = ?3, updated_at = ?4 WHERE id = ?5",
        params![title, content, derived.plain_text, now, id],
    )?;
    write_derived(conn, id, &derived)?;
    note.title = title;
    note.content = content.to_string();
    note.plain_text = derived.plain_text;
    note.updated_at = now;
    Ok(note)
}

fn get_setting_raw(conn: &Connection, key: &str) -> Result<Option<String>> {
    Ok(conn
        .query_row(
            "SELECT value FROM settings WHERE key = ?1",
            params![key],
            |row| row.get(0),
        )
        .optional()?)
}

fn set_setting_raw(conn: &Connection, key: &str, value: &str) -> Result<()> {
    conn.execute(
        "INSERT INTO settings(key, value) VALUES (?1, ?2)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        params![key, value],
    )?;
    Ok(())
}

fn clear_setting_raw(conn: &Connection, key: &str) -> Result<()> {
    conn.execute("DELETE FROM settings WHERE key = ?1", params![key])?;
    Ok(())
}

fn load_settings_from(conn: &Connection) -> Result<Settings> {
    let mut defaults = Settings::default();
    if let Some(v) = get_setting_raw(conn, "theme")? {
        defaults.theme = ThemeMode::parse(&v);
    }
    if let Some(v) = get_setting_raw(conn, "editor_font_size")? {
        if let Ok(n) = v.parse::<f32>() {
            defaults.editor_font_size = Settings::clamp_font_size(n);
        }
    }
    if let Some(v) = get_setting_raw(conn, "sort_mode")? {
        defaults.sort_mode = SortMode::parse(&v);
    }
    if let Some(v) = get_setting_raw(conn, "daily_template")? {
        defaults.daily_template = v;
    }
    if let Some(v) = get_setting_raw(conn, "pane_ratio")? {
        if let Ok(n) = v.parse::<f32>() {
            defaults.pane_ratio = n.clamp(0.3, 0.85);
        }
    }
    if let Some(v) = get_setting_raw(conn, "sidebar_width")? {
        if let Ok(n) = v.parse::<f32>() {
            defaults.sidebar_width = Some(n.clamp(240.0, 480.0));
        }
    }
    if let Some(v) = get_setting_raw(conn, "language")? {
        defaults.language = crate::i18n::Language::parse(&v);
    }
    if let Some(v) = get_setting_raw(conn, "update_check_enabled")? {
        defaults.update_check_enabled = v == "1" || v.eq_ignore_ascii_case("true");
    }
    if let Some(v) = get_setting_raw(conn, "last_update_check")? {
        defaults.last_update_check = v.parse::<i64>().ok();
    }
    defaults.last_notified_version = get_setting_raw(conn, "last_notified_version")?;
    defaults.sticky_note_id = get_setting_raw(conn, "sticky_note_id")?;
    if let Some(v) = get_setting_raw(conn, "sticky_window")? {
        defaults.sticky_window = serde_json::from_str::<WindowGeometry>(&v).ok();
    }
    if let Some(v) = get_setting_raw(conn, "autostart_enabled")? {
        defaults.autostart_enabled = v == "1" || v.eq_ignore_ascii_case("true");
    }
    if let Some(v) = get_setting_raw(conn, "window_json")? {
        if let Ok(geom) = serde_json::from_str::<WindowGeometry>(&v) {
            defaults.window = Some(geom);
        }
    }
    defaults.last_rollover_date = get_setting_raw(conn, "last_rollover_date")?;
    Ok(defaults)
}

fn snippet_for(plain: &str, title: &str, tokens: &[String]) -> String {
    let lower_plain = plain.to_lowercase();
    let mut byte_pos = None;
    for token in tokens {
        if let Some(pos) = lower_plain.find(&token.to_lowercase()) {
            byte_pos = Some(pos);
            break;
        }
    }
    let source = plain.trim();
    if source.is_empty() {
        return title.chars().take(100).collect();
    }
    let Some(pos) = byte_pos else {
        return source.chars().take(100).collect();
    };
    // Convert byte pos in lowercased text to char index in original (ASCII fast path).
    let before: String = source
        .chars()
        .scan(0usize, |byte_idx, c| {
            let start = *byte_idx;
            *byte_idx += c.len_utf8();
            Some((start, c))
        })
        .take_while(|(start, _)| *start < pos)
        .map(|(_, c)| c)
        .collect();
    let start_char = before.chars().count().saturating_sub(40);
    let mut out: String = source.chars().skip(start_char).take(110).collect();
    out = out.replace('\n', " ");
    if start_char > 0 {
        out = format!("…{out}");
    }
    if source.chars().count() > start_char + 110 {
        out.push('…');
    }
    out
}

fn normalize_fts_token(token: &str) -> String {
    token.replace('"', "\"\"")
}

impl Repository {
    pub fn open(path: &Path) -> Result<Self> {
        let mut conn = open_connection(path, false)?;
        migrations::migrate(&mut conn)?;
        Ok(Self { conn })
    }

    pub fn open_in_memory() -> Result<Self> {
        let mut conn = open_connection(Path::new(":memory:"), true)?;
        migrations::migrate(&mut conn)?;
        Ok(Self { conn })
    }

    pub fn schema_version(&self) -> Result<i64> {
        Ok(self
            .conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))?)
    }

    // ---------------------------------------------------------------- notes

    pub fn create_note(
        &mut self,
        kind: NoteKind,
        daily_date: Option<&str>,
        title: &str,
        title_manual: bool,
        content: &str,
        now: i64,
    ) -> Result<Note> {
        let id = Uuid::new_v4().to_string();
        let tx = self.conn.transaction()?;
        let note = insert_note_full(
            &tx,
            &id,
            kind,
            daily_date,
            title,
            title_manual,
            content,
            false,
            None,
            now,
            now,
            None,
            None,
        )?;
        tx.commit()?;
        Ok(note)
    }

    pub fn get_note(&self, id: &str) -> Result<Option<Note>> {
        load_note(&self.conn, id)
    }

    pub fn get_active_daily(&self, date: &str) -> Result<Option<Note>> {
        let sql = format!(
            "SELECT {NOTE_COLUMNS} FROM notes WHERE kind = 'daily' AND daily_date = ?1 AND deleted_at IS NULL LIMIT 1"
        );
        Ok(self
            .conn
            .query_row(&sql, params![date], row_to_note)
            .optional()?)
    }

    pub fn save_note_content(&mut self, id: &str, content: &str, now: i64) -> Result<Note> {
        let tx = self.conn.transaction()?;
        let note = save_content_in(&tx, id, content, now)?;
        tx.commit()?;
        Ok(note)
    }

    pub fn set_note_title(
        &mut self,
        id: &str,
        title: &str,
        title_manual: bool,
        now: i64,
    ) -> Result<()> {
        self.conn.execute(
            "UPDATE notes SET title = ?1, title_manual = ?2, updated_at = ?3 WHERE id = ?4",
            params![title, title_manual as i64, now, id],
        )?;
        Ok(())
    }

    pub fn list_active_notes(
        &self,
        kind: NoteKind,
        sort: SortMode,
        tag: Option<&str>,
    ) -> Result<Vec<Note>> {
        let sql = format!(
            "SELECT {NOTE_COLUMNS} FROM notes
             WHERE kind = ?1 AND deleted_at IS NULL AND archived_at IS NULL
               AND (?2 IS NULL OR id IN (SELECT note_id FROM note_tags WHERE tag = ?2))"
        );
        let mut stmt = self.conn.prepare(&sql)?;
        let mut notes: Vec<Note> = stmt
            .query_map(
                params![kind.as_str(), tag.map(|t| t.to_lowercase())],
                row_to_note,
            )?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        notes.sort_by(|a, b| {
            b.pinned.cmp(&a.pinned).then_with(|| {
                if a.pinned {
                    b.pinned_at.cmp(&a.pinned_at)
                } else {
                    match sort {
                        SortMode::Updated => b
                            .updated_at
                            .cmp(&a.updated_at)
                            .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase())),
                        SortMode::Created => b
                            .created_at
                            .cmp(&a.created_at)
                            .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase())),
                        SortMode::Title => a
                            .title
                            .to_lowercase()
                            .cmp(&b.title.to_lowercase())
                            .then_with(|| b.updated_at.cmp(&a.updated_at)),
                    }
                }
            })
        });
        Ok(notes)
    }

    pub fn list_all_active(&self) -> Result<Vec<Note>> {
        let sql = format!(
            "SELECT {NOTE_COLUMNS} FROM notes WHERE deleted_at IS NULL ORDER BY updated_at DESC, id ASC"
        );
        let mut stmt = self.conn.prepare(&sql)?;
        let notes = stmt
            .query_map([], row_to_note)?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(notes)
    }

    pub fn list_daily_dates_with_content(&self) -> Result<BTreeSet<String>> {
        let mut stmt = self.conn.prepare(
            "SELECT daily_date FROM notes
             WHERE kind = 'daily' AND deleted_at IS NULL AND daily_date IS NOT NULL
               AND length(trim(content)) > 0",
        )?;
        let dates = stmt
            .query_map([], |row| row.get::<_, String>(0))?
            .collect::<rusqlite::Result<BTreeSet<_>>>()?;
        Ok(dates)
    }

    pub fn set_pin(&mut self, id: &str, pinned: bool, now: i64) -> Result<()> {
        self.conn.execute(
            "UPDATE notes SET pinned = ?1, pinned_at = ?2 WHERE id = ?3",
            params![pinned as i64, if pinned { Some(now) } else { None }, id],
        )?;
        Ok(())
    }

    /// Move a regular note to the archive (reversible, distinct from trash).
    pub fn archive_note(&mut self, id: &str, now: i64) -> Result<()> {
        self.conn.execute(
            "UPDATE notes SET archived_at = ?1, pinned = 0, pinned_at = NULL
             WHERE id = ?2 AND kind = 'note' AND deleted_at IS NULL AND archived_at IS NULL",
            params![now, id],
        )?;
        Ok(())
    }

    /// Return an archived note to the active list.
    pub fn unarchive_note(&mut self, id: &str, now: i64) -> Result<()> {
        self.conn.execute(
            "UPDATE notes SET archived_at = NULL, updated_at = ?1
             WHERE id = ?2 AND kind = 'note' AND deleted_at IS NULL AND archived_at IS NOT NULL",
            params![now, id],
        )?;
        Ok(())
    }

    pub fn list_archived_notes(&self, sort: SortMode) -> Result<Vec<Note>> {
        let sql = format!(
            "SELECT {NOTE_COLUMNS} FROM notes
             WHERE kind = 'note' AND deleted_at IS NULL AND archived_at IS NOT NULL"
        );
        let mut stmt = self.conn.prepare(&sql)?;
        let mut notes: Vec<Note> = stmt
            .query_map([], row_to_note)?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        notes.sort_by(|a, b| match sort {
            SortMode::Updated => b.updated_at.cmp(&a.updated_at),
            SortMode::Created => b.created_at.cmp(&a.created_at),
            SortMode::Title => a
                .display_title()
                .to_lowercase()
                .cmp(&b.display_title().to_lowercase()),
        });
        Ok(notes)
    }

    pub fn trash_note(&mut self, id: &str, now: i64) -> Result<()> {
        self.conn.execute(
            "UPDATE notes SET deleted_at = ?1 WHERE id = ?2",
            params![now, id],
        )?;
        Ok(())
    }

    /// Restore a trashed note. If it is a daily note whose date already has an
    /// active daily note, the restored content is merged into the active note
    /// and the duplicate row is removed. Returns the id of the resulting note.
    pub fn restore_note(&mut self, id: &str, now: i64) -> Result<String> {
        let note = load_note(&self.conn, id)?
            .ok_or_else(|| AppError::Other(format!("catatan {id} tidak ditemukan")))?;
        if note.deleted_at.is_none() {
            return Ok(note.id);
        }
        let tx = self.conn.transaction()?;
        if note.kind == NoteKind::Daily {
            if let Some(date) = &note.daily_date {
                let sql = format!(
                    "SELECT {NOTE_COLUMNS} FROM notes
                     WHERE kind='daily' AND daily_date=?1 AND deleted_at IS NULL AND id <> ?2 LIMIT 1"
                );
                let active: Option<Note> = tx
                    .query_row(&sql, params![date, id], row_to_note)
                    .optional()?;
                if let Some(active) = active {
                    let combined = if active.content.trim().is_empty() {
                        note.content.clone()
                    } else if note.content.trim().is_empty() {
                        active.content.clone()
                    } else {
                        format!("{}\n\n---\n\n{}", active.content, note.content)
                    };
                    save_content_in(&tx, &active.id, &combined, now)?;
                    tx.execute("DELETE FROM notes WHERE id = ?1", params![note.id])?;
                    cleanup_orphans_in(&tx)?;
                    tx.commit()?;
                    return Ok(active.id);
                }
            }
        }
        tx.execute(
            "UPDATE notes SET deleted_at = NULL, archived_at = NULL, updated_at = ?1 WHERE id = ?2",
            params![now, note.id],
        )?;
        tx.commit()?;
        Ok(note.id)
    }

    pub fn permanent_delete(&mut self, id: &str) -> Result<()> {
        let tx = self.conn.transaction()?;
        tx.execute("DELETE FROM notes WHERE id = ?1", params![id])?;
        cleanup_orphans_in(&tx)?;
        tx.commit()?;
        Ok(())
    }

    pub fn empty_trash(&mut self) -> Result<()> {
        let tx = self.conn.transaction()?;
        tx.execute("DELETE FROM notes WHERE deleted_at IS NOT NULL", [])?;
        cleanup_orphans_in(&tx)?;
        tx.commit()?;
        Ok(())
    }

    pub fn list_trash(&self) -> Result<Vec<Note>> {
        let sql = format!(
            "SELECT {NOTE_COLUMNS} FROM notes WHERE deleted_at IS NOT NULL ORDER BY deleted_at DESC"
        );
        let mut stmt = self.conn.prepare(&sql)?;
        let notes = stmt
            .query_map([], row_to_note)?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(notes)
    }

    pub fn cleanup_orphan_attachments(&mut self) -> Result<usize> {
        cleanup_orphans_in(&self.conn)
    }

    // ---------------------------------------------------------- attachments

    pub fn insert_attachment(
        &mut self,
        processed: &images::ProcessedImage,
        now: i64,
    ) -> Result<Attachment> {
        if let Some(existing) = self.get_attachment_meta_by_sha(&processed.sha256)? {
            return Ok(existing);
        }
        let id = Uuid::new_v4().to_string();
        self.conn.execute(
            "INSERT INTO attachments(id, sha256, mime, width, height, byte_size, data, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                id,
                processed.sha256,
                processed.mime,
                processed.width,
                processed.height,
                processed.bytes.len() as i64,
                processed.bytes,
                now
            ],
        )?;
        Ok(Attachment {
            id,
            sha256: processed.sha256.clone(),
            mime: processed.mime.clone(),
            width: processed.width,
            height: processed.height,
            byte_size: processed.bytes.len() as u32,
            created_at: now,
        })
    }

    fn get_attachment_meta_by_sha(&self, sha: &str) -> Result<Option<Attachment>> {
        Ok(self
            .conn
            .query_row(
                "SELECT id, sha256, mime, width, height, byte_size, created_at FROM attachments WHERE sha256 = ?1",
                params![sha],
                |row| {
                    Ok(Attachment {
                        id: row.get(0)?,
                        sha256: row.get(1)?,
                        mime: row.get(2)?,
                        width: row.get::<_, i64>(3)? as u32,
                        height: row.get::<_, i64>(4)? as u32,
                        byte_size: row.get::<_, i64>(5)? as u32,
                        created_at: row.get(6)?,
                    })
                },
            )
            .optional()?)
    }

    pub fn get_attachment(&self, id: &str) -> Result<Option<AttachmentWithData>> {
        Ok(self
            .conn
            .query_row(
                "SELECT id, sha256, mime, width, height, byte_size, created_at, data FROM attachments WHERE id = ?1",
                params![id],
                |row| {
                    Ok(AttachmentWithData {
                        meta: Attachment {
                            id: row.get(0)?,
                            sha256: row.get(1)?,
                            mime: row.get(2)?,
                            width: row.get::<_, i64>(3)? as u32,
                            height: row.get::<_, i64>(4)? as u32,
                            byte_size: row.get::<_, i64>(5)? as u32,
                            created_at: row.get(6)?,
                        },
                        data: row.get(7)?,
                    })
                },
            )
            .optional()?)
    }

    pub fn attachment_count(&self) -> Result<i64> {
        Ok(self
            .conn
            .query_row("SELECT COUNT(*) FROM attachments", [], |r| r.get(0))?)
    }

    pub fn referenced_attachment_ids(&self, note_id: &str) -> Result<Vec<String>> {
        let mut stmt = self.conn.prepare(
            "SELECT attachment_id FROM note_attachments WHERE note_id = ?1 ORDER BY attachment_id",
        )?;
        let ids = stmt
            .query_map(params![note_id], |row| row.get(0))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(ids)
    }

    // --------------------------------------------------------------- search

    pub fn recent_notes(&self, limit: usize) -> Result<Vec<SearchHit>> {
        let sql = format!(
            "SELECT {NOTE_COLUMNS} FROM notes WHERE deleted_at IS NULL AND archived_at IS NULL ORDER BY updated_at DESC LIMIT ?1"
        );
        let mut stmt = self.conn.prepare(&sql)?;
        let notes = stmt
            .query_map(params![limit as i64], row_to_note)?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(notes
            .into_iter()
            .map(|n| {
                let title = n.display_title().to_string();
                let snippet = snippet_for(&n.plain_text, &title, &[]);
                SearchHit {
                    note_id: n.id,
                    title,
                    kind: n.kind,
                    daily_date: n.daily_date,
                    snippet,
                    updated_at: n.updated_at,
                }
            })
            .collect())
    }

    pub fn search(&self, query: &str, limit: usize) -> Result<Vec<SearchHit>> {
        let trimmed = query.trim();
        if trimmed.is_empty() {
            return self.recent_notes(limit);
        }
        let tokens: Vec<String> = trimmed
            .split(|c: char| !c.is_alphanumeric())
            .filter(|t| !t.is_empty())
            .map(|t| t.to_string())
            .collect();

        let mut hits: Vec<SearchHit> = Vec::new();
        if !tokens.is_empty() {
            let match_expr = tokens
                .iter()
                .map(|t| format!("\"{}\"*", normalize_fts_token(t)))
                .collect::<Vec<_>>()
                .join(" AND ");
            let sql = "SELECT n.id, n.kind, n.daily_date, n.title, n.plain_text, n.updated_at
                       FROM notes_fts JOIN notes n ON n.rowid = notes_fts.rowid
                       WHERE notes_fts MATCH ?1 AND n.deleted_at IS NULL AND n.archived_at IS NULL
                       ORDER BY bm25(notes_fts), n.updated_at DESC LIMIT ?2";
            if let Ok(mut stmt) = self.conn.prepare(sql) {
                if let Ok(rows) = stmt.query_map(params![match_expr, limit as i64], |row| {
                    let kind: String = row.get(1)?;
                    let title: String = row.get(3)?;
                    let plain: String = row.get(4)?;
                    Ok((
                        row.get::<_, String>(0)?,
                        NoteKind::parse(&kind),
                        row.get::<_, Option<String>>(2)?,
                        title,
                        plain,
                        row.get::<_, i64>(5)?,
                    ))
                }) {
                    for row in rows.flatten() {
                        let (id, kind, daily_date, title, plain, updated_at) = row;
                        let display_title = if title.trim().is_empty() {
                            "Untitled".to_string()
                        } else {
                            title
                        };
                        hits.push(SearchHit {
                            note_id: id,
                            title: display_title.clone(),
                            kind,
                            daily_date,
                            snippet: snippet_for(&plain, &display_title, &tokens),
                            updated_at,
                        });
                    }
                }
            }
        }
        if !hits.is_empty() {
            return Ok(hits);
        }

        // Fallback: substring LIKE scan (covers punctuation and short queries).
        let pattern = format!(
            "%{}%",
            trimmed
                .replace('\\', "\\\\")
                .replace('%', "\\%")
                .replace('_', "\\_")
        );
        let sql = format!(
            "SELECT {NOTE_COLUMNS} FROM notes
             WHERE deleted_at IS NULL AND archived_at IS NULL
               AND (title LIKE ?1 ESCAPE '\\' OR plain_text LIKE ?1 ESCAPE '\\')
             ORDER BY updated_at DESC LIMIT ?2"
        );
        let mut stmt = self.conn.prepare(&sql)?;
        let notes = stmt
            .query_map(params![pattern, limit as i64], row_to_note)?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(notes
            .into_iter()
            .map(|n| SearchHit {
                title: n.display_title().to_string(),
                snippet: snippet_for(&n.plain_text, n.display_title(), &tokens),
                updated_at: n.updated_at,
                note_id: n.id,
                kind: n.kind,
                daily_date: n.daily_date,
            })
            .collect())
    }

    // ----------------------------------------------------------- tags/links

    pub fn list_tags(&self, kind: NoteKind) -> Result<Vec<String>> {
        let mut stmt = self.conn.prepare(
            "SELECT DISTINCT nt.tag FROM note_tags nt
             JOIN notes n ON n.id = nt.note_id
             WHERE n.deleted_at IS NULL AND n.archived_at IS NULL AND n.kind = ?1
             ORDER BY nt.tag",
        )?;
        let tags = stmt
            .query_map(params![kind.as_str()], |row| row.get(0))?
            .collect::<rusqlite::Result<Vec<String>>>()?;
        Ok(tags)
    }

    pub fn find_active_by_title(&self, title: &str) -> Result<Option<Note>> {
        let sql = format!(
            "SELECT {NOTE_COLUMNS} FROM notes
             WHERE deleted_at IS NULL AND archived_at IS NULL AND lower(trim(title)) = ?1
             ORDER BY updated_at DESC LIMIT 1"
        );
        Ok(self
            .conn
            .query_row(&sql, params![normalize_link_target(title)], row_to_note)
            .optional()?)
    }

    pub fn list_backlinks(&self, note_id: &str, title: &str) -> Result<Vec<Note>> {
        let sql = format!(
            "SELECT {NOTE_COLUMNS} FROM notes n
             WHERE n.deleted_at IS NULL AND n.archived_at IS NULL AND n.id <> ?1
               AND n.id IN (SELECT note_id FROM note_links WHERE target = ?2)
             ORDER BY n.updated_at DESC"
        );
        let mut stmt = self.conn.prepare(&sql)?;
        let notes = stmt
            .query_map(params![note_id, normalize_link_target(title)], row_to_note)?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(notes)
    }

    // ---------------------------------------------------------------- tasks

    pub fn all_tasks(&self) -> Result<Vec<TaskEntry>> {
        let notes = self.list_all_active()?;
        let mut out = Vec::new();
        for note in notes {
            if note.archived_at.is_some() {
                continue;
            }
            let doc = markdown::parse_document(&note.content);
            for task in doc.tasks(&note.content) {
                out.push(TaskEntry {
                    note_id: note.id.clone(),
                    note_title: if note.kind == NoteKind::Daily {
                        note.daily_date
                            .clone()
                            .unwrap_or_else(|| note.title.clone())
                    } else {
                        note.display_title().to_string()
                    },
                    kind: note.kind,
                    daily_date: note.daily_date.clone(),
                    line_index: task.line_index,
                    checkbox_byte: task.checkbox_byte,
                    checked: task.checked,
                    text: task.text,
                });
            }
        }
        Ok(out)
    }

    pub fn toggle_task(&mut self, note_id: &str, checkbox_byte: usize, now: i64) -> Result<Note> {
        let note = load_note(&self.conn, note_id)?
            .ok_or_else(|| AppError::Other(format!("catatan {note_id} tidak ditemukan")))?;
        let mut bytes = note.content.clone().into_bytes();
        if checkbox_byte >= bytes.len() {
            return Err(AppError::Other("posisi checkbox tidak valid".to_string()));
        }
        bytes[checkbox_byte] = if bytes[checkbox_byte] == b' ' {
            b'x'
        } else {
            b' '
        };
        let content = String::from_utf8(bytes).map_err(|e| AppError::Other(e.to_string()))?;
        self.save_note_content(note_id, &content, now)
    }

    // ------------------------------------------------------------- rollover

    /// Move unfinished checklist items from the most recent earlier daily note
    /// into today's daily note, at most once per local date.
    pub fn rollover_tasks(&mut self, today: &str, now: i64) -> Result<bool> {
        if parse_date_key(today).is_none() {
            return Err(AppError::Other("format tanggal tidak valid".to_string()));
        }
        let guard = get_setting_raw(&self.conn, "last_rollover_date")?;
        if let Some(last) = guard {
            if last.as_str() >= today {
                return Ok(false);
            }
        }
        let tx = self.conn.transaction()?;
        let sql = format!(
            "SELECT {NOTE_COLUMNS} FROM notes
             WHERE kind = 'daily' AND deleted_at IS NULL AND daily_date < ?1
             ORDER BY daily_date DESC"
        );
        let earlier: Vec<Note> = {
            let mut stmt = tx.prepare(&sql)?;
            let rows = stmt
                .query_map(params![today], row_to_note)?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            rows
        };
        let mut found: Option<(Note, String, Vec<String>)> = None;
        for note in earlier {
            let (rest, moved) = take_unchecked_task_lines(&note.content);
            if !moved.is_empty() {
                found = Some((note, rest, moved));
                break;
            }
        }

        let moved_any = if let Some((source, rest, moved)) = found {
            save_content_in(&tx, &source.id, &rest, now)?;
            let moved_block = moved.join("\n");
            let template = Settings {
                daily_template: get_setting_raw(&tx, "daily_template")?
                    .unwrap_or_else(|| Settings::default().daily_template),
                ..Settings::default()
            };
            let sql_today = format!(
                "SELECT {NOTE_COLUMNS} FROM notes
                 WHERE kind = 'daily' AND daily_date = ?1 AND deleted_at IS NULL LIMIT 1"
            );
            let existing_today: Option<Note> = tx
                .query_row(&sql_today, params![today], row_to_note)
                .optional()?;
            if let Some(today_note) = existing_today {
                let mut combined = today_note.content.clone();
                if !combined.is_empty() && !combined.ends_with('\n') {
                    combined.push('\n');
                }
                if !combined.trim().is_empty() && !combined.ends_with("\n\n") {
                    combined.push('\n');
                }
                combined.push_str(&moved_block);
                combined.push('\n');
                save_content_in(&tx, &today_note.id, &combined, now)?;
            } else {
                let mut combined = template.render_daily_template(today);
                if !combined.is_empty() && !combined.ends_with('\n') {
                    combined.push('\n');
                }
                if !combined.is_empty() && !combined.ends_with("\n\n") {
                    combined.push('\n');
                }
                combined.push_str(&moved_block);
                combined.push('\n');
                let id = Uuid::new_v4().to_string();
                insert_note_full(
                    &tx,
                    &id,
                    NoteKind::Daily,
                    Some(today),
                    today,
                    false,
                    &combined,
                    false,
                    None,
                    now,
                    now,
                    None,
                    None,
                )?;
            }
            true
        } else {
            false
        };

        set_setting_raw(&tx, "last_rollover_date", today)?;
        tx.commit()?;
        Ok(moved_any)
    }

    // -------------------------------------------------------------- settings

    pub fn get_setting(&self, key: &str) -> Result<Option<String>> {
        get_setting_raw(&self.conn, key)
    }

    pub fn set_setting(&mut self, key: &str, value: &str) -> Result<()> {
        set_setting_raw(&self.conn, key, value)
    }

    pub fn load_settings(&self) -> Result<Settings> {
        load_settings_from(&self.conn)
    }

    pub fn save_settings(&mut self, settings: &Settings) -> Result<()> {
        let tx = self.conn.transaction()?;
        set_setting_raw(&tx, "theme", settings.theme.as_str())?;
        set_setting_raw(
            &tx,
            "editor_font_size",
            &Settings::clamp_font_size(settings.editor_font_size).to_string(),
        )?;
        set_setting_raw(&tx, "sort_mode", settings.sort_mode.as_str())?;
        set_setting_raw(&tx, "daily_template", &settings.daily_template)?;
        set_setting_raw(&tx, "pane_ratio", &settings.pane_ratio.to_string())?;
        if let Some(w) = settings.sidebar_width {
            set_setting_raw(&tx, "sidebar_width", &w.to_string())?;
        }
        set_setting_raw(&tx, "language", settings.language.as_str())?;
        set_setting_raw(
            &tx,
            "update_check_enabled",
            if settings.update_check_enabled {
                "1"
            } else {
                "0"
            },
        )?;
        if let Some(ts) = settings.last_update_check {
            set_setting_raw(&tx, "last_update_check", &ts.to_string())?;
        }
        if let Some(v) = &settings.last_notified_version {
            set_setting_raw(&tx, "last_notified_version", v)?;
        }
        // Sticky note id must be explicitly cleared when deactivated; otherwise
        // the stale id is reloaded on the next launch and the sticky window
        // reappears even though the user turned it off.
        match &settings.sticky_note_id {
            Some(v) => set_setting_raw(&tx, "sticky_note_id", v)?,
            None => clear_setting_raw(&tx, "sticky_note_id")?,
        }
        if let Some(w) = &settings.sticky_window {
            set_setting_raw(&tx, "sticky_window", &serde_json::to_string(w)?)?;
        }
        set_setting_raw(
            &tx,
            "autostart_enabled",
            if settings.autostart_enabled { "1" } else { "0" },
        )?;
        if let Some(geom) = &settings.window {
            set_setting_raw(&tx, "window_json", &serde_json::to_string(geom)?)?;
        }
        if let Some(date) = &settings.last_rollover_date {
            set_setting_raw(&tx, "last_rollover_date", date)?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn save_window_geometry(&mut self, geom: &WindowGeometry) -> Result<()> {
        self.set_setting("window_json", &serde_json::to_string(geom)?)
    }
}

fn cleanup_orphans_in(conn: &Connection) -> Result<usize> {
    let removed = conn.execute(
        "DELETE FROM attachments WHERE id NOT IN (SELECT attachment_id FROM note_attachments)",
        [],
    )?;
    Ok(removed)
}

/// Helper for building a map of settings keys from a connection (used by tests).
#[allow(dead_code)]
pub fn settings_snapshot(conn: &Connection) -> Result<BTreeMap<String, String>> {
    let mut stmt = conn.prepare("SELECT key, value FROM settings")?;
    let rows = stmt.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
    let mut map = BTreeMap::new();
    for row in rows {
        let (k, v): (String, String) = row?;
        map.insert(k, v);
    }
    Ok(map)
}

#[allow(dead_code)]
pub fn now() -> i64 {
    now_unix()
}
