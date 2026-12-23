//! Versioned JSON export/import and Markdown ZIP export.

use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::{Read, Write};
use std::path::Path;

use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::images::sha256_hex;
use super::{
    derive_title, insert_note_full, save_content_in, AppError, Repository, Result, NOTE_COLUMNS,
};
use crate::domain::calendar::parse_date_key;
use crate::domain::markdown::parse_document;
use crate::domain::{AttachmentWithData, NoteKind};

pub const BUNDLE_FORMAT: &str = "chillnote-export";
pub const BUNDLE_VERSION: u32 = 1;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Bundle {
    pub format: String,
    pub version: u32,
    pub exported_at: String,
    pub notes: Vec<BundleNote>,
    pub attachments: Vec<BundleAttachment>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BundleNote {
    pub id: String,
    pub kind: String,
    pub daily_date: Option<String>,
    pub title: String,
    #[serde(default)]
    pub title_manual: bool,
    pub content: String,
    #[serde(default)]
    pub pinned: bool,
    pub pinned_at: Option<i64>,
    pub created_at: i64,
    pub updated_at: i64,
    #[serde(default)]
    pub archived_at: Option<i64>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BundleAttachment {
    pub id: String,
    pub mime: String,
    pub width: u32,
    pub height: u32,
    pub sha256: String,
    pub byte_size: u32,
    pub data_base64: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImportMode {
    Merge,
    Replace,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ImportSummary {
    pub notes_imported: usize,
    pub notes_merged: usize,
    pub attachments_reused: usize,
    pub attachments_added: usize,
}

#[derive(Debug)]
struct ValidatedAttachment {
    meta: BundleAttachmentMeta,
    data: Vec<u8>,
}

#[derive(Debug, Clone)]
struct BundleAttachmentMeta {
    id: String,
    mime: String,
    width: u32,
    height: u32,
    sha256: String,
}

#[derive(Debug)]
struct ValidatedBundle {
    notes: Vec<BundleNote>,
    attachments: Vec<ValidatedAttachment>,
}

fn write_json_string<W: Write>(w: &mut W, s: &str) -> Result<()> {
    let encoded = serde_json::to_string(s)?;
    w.write_all(encoded.as_bytes())?;
    Ok(())
}

fn active_attachment_rows(conn: &rusqlite::Connection) -> Result<Vec<AttachmentWithData>> {
    let mut stmt = conn.prepare(
        "SELECT DISTINCT a.id, a.sha256, a.mime, a.width, a.height, a.byte_size, a.created_at, a.data
         FROM attachments a
         JOIN note_attachments na ON na.attachment_id = a.id
         JOIN notes n ON n.id = na.note_id
         WHERE n.deleted_at IS NULL
         ORDER BY a.id",
    )?;
    let rows = stmt
        .query_map([], |row| {
            Ok(AttachmentWithData {
                meta: crate::domain::Attachment {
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
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows)
}

impl Repository {
    /// Stream a versioned JSON bundle with base64 attachments of all active notes.
    pub fn write_json_bundle<W: Write>(&self, w: &mut W) -> Result<()> {
        let notes = self.list_all_active()?;
        let attachments = active_attachment_rows(&self.conn)?;

        w.write_all(b"{\"format\":")?;
        write_json_string(w, BUNDLE_FORMAT)?;
        write!(w, ",\"version\":{BUNDLE_VERSION},\"exported_at\":")?;
        let exported_at = chrono::Utc::now().to_rfc3339();
        write_json_string(w, &exported_at)?;
        w.write_all(b",\"notes\":[")?;

        for (i, note) in notes.iter().enumerate() {
            if i > 0 {
                w.write_all(b",")?;
            }
            let bundle_note = BundleNote {
                id: note.id.clone(),
                kind: note.kind.as_str().to_string(),
                daily_date: note.daily_date.clone(),
                title: note.title.clone(),
                title_manual: note.title_manual,
                content: note.content.clone(),
                pinned: note.pinned,
                pinned_at: note.pinned_at,
                created_at: note.created_at,
                updated_at: note.updated_at,
                archived_at: note.archived_at,
            };
            serde_json::to_writer(&mut *w, &bundle_note)?;
        }

        w.write_all(b"],\"attachments\":[")?;
        for (i, attachment) in attachments.iter().enumerate() {
            if i > 0 {
                w.write_all(b",")?;
            }
            w.write_all(b"{\"id\":")?;
            write_json_string(w, &attachment.meta.id)?;
            w.write_all(b",\"mime\":")?;
            write_json_string(w, &attachment.meta.mime)?;
            write!(
                w,
                ",\"width\":{},\"height\":{},\"sha256\":",
                attachment.meta.width, attachment.meta.height
            )?;
            write_json_string(w, &attachment.meta.sha256)?;
            write!(
                w,
                ",\"byte_size\":{},\"data_base64\":\"",
                attachment.meta.byte_size
            )?;
            // Encode in multiples of 3 bytes so chunked base64 concatenates correctly.
            for chunk in attachment.data.chunks(3 * 4096) {
                w.write_all(STANDARD.encode(chunk).as_bytes())?;
            }
            w.write_all(b"\"}")?;
        }
        w.write_all(b"]}")?;
        Ok(())
    }

    pub fn export_json_to_file(&self, path: &Path) -> Result<()> {
        let file = File::create(path)?;
        let mut writer = std::io::BufWriter::new(file);
        self.write_json_bundle(&mut writer)?;
        writer.flush()?;
        Ok(())
    }

    pub fn export_markdown_zip(&self, path: &Path) -> Result<()> {
        let file = File::create(path)?;
        let mut zip = zip::ZipWriter::new(file);
        let options: zip::write::SimpleFileOptions = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);

        let notes = self.list_all_active()?;
        let attachments = active_attachment_rows(&self.conn)?;
        let mut att_names: HashMap<String, String> = HashMap::new();
        for attachment in &attachments {
            let ext = match attachment.meta.mime.as_str() {
                "image/png" => "png",
                "image/jpeg" => "jpg",
                _ => "bin",
            };
            att_names.insert(
                attachment.meta.id.clone(),
                format!("{}.{}", attachment.meta.id, ext),
            );
        }

        let mut used: HashSet<String> = HashSet::new();
        for note in &notes {
            let base = if note.kind == NoteKind::Daily {
                format!(
                    "daily/{}.md",
                    note.daily_date.clone().unwrap_or_else(|| note.id.clone())
                )
            } else {
                let sanitized = sanitize_filename(note.display_title());
                format!("notes/{sanitized}")
            };
            let mut name = ensure_unique(&base, &mut used);
            if !name.ends_with(".md") {
                name.push_str(".md");
            }
            let content = rewrite_image_links(&note.content, &att_names);
            zip.start_file(name, options)
                .map_err(|e| AppError::Zip(e.to_string()))?;
            zip.write_all(content.as_bytes())?;
        }

        for attachment in &attachments {
            if let Some(name) = att_names.get(&attachment.meta.id) {
                zip.start_file(format!("attachments/{name}"), options)
                    .map_err(|e| AppError::Zip(e.to_string()))?;
                zip.write_all(&attachment.data)?;
            }
        }

        zip.finish().map_err(|e| AppError::Zip(e.to_string()))?;
        Ok(())
    }

    pub fn import_json_from_file(
        &mut self,
        path: &Path,
        mode: ImportMode,
    ) -> Result<ImportSummary> {
        let file = File::open(path)?;
        self.import_json_reader(file, mode)
    }

    pub fn import_json_reader<R: Read>(
        &mut self,
        reader: R,
        mode: ImportMode,
    ) -> Result<ImportSummary> {
        let bundle: Bundle = serde_json::from_reader(reader)?;
        let validated = validate_bundle(bundle)?;
        self.apply_import(validated, mode, crate::domain::now_unix())
    }

    fn apply_import(
        &mut self,
        bundle: ValidatedBundle,
        mode: ImportMode,
        now: i64,
    ) -> Result<ImportSummary> {
        let tx = self.conn.transaction()?;
        if mode == ImportMode::Replace {
            tx.execute("DELETE FROM notes", [])?;
            tx.execute("DELETE FROM attachments", [])?;
        }

        let mut summary = ImportSummary::default();
        let mut id_map: HashMap<String, String> = HashMap::new();
        for attachment in &bundle.attachments {
            let existing: Option<String> = tx
                .query_row(
                    "SELECT id FROM attachments WHERE sha256 = ?1",
                    params![attachment.meta.sha256],
                    |row| row.get(0),
                )
                .optional()?;
            if let Some(existing_id) = existing {
                id_map.insert(attachment.meta.id.clone(), existing_id);
                summary.attachments_reused += 1;
            } else {
                let new_id = Uuid::new_v4().to_string();
                tx.execute(
                    "INSERT INTO attachments(id, sha256, mime, width, height, byte_size, data, created_at)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                    params![
                        new_id,
                        attachment.meta.sha256,
                        attachment.meta.mime,
                        attachment.meta.width,
                        attachment.meta.height,
                        attachment.data.len() as i64,
                        attachment.data,
                        now
                    ],
                )?;
                id_map.insert(attachment.meta.id.clone(), new_id);
                summary.attachments_added += 1;
            }
        }

        for note in &bundle.notes {
            let content = rewrite_attachment_ids(&note.content, &id_map);
            let kind = NoteKind::parse(&note.kind);
            if mode == ImportMode::Merge && kind == NoteKind::Daily {
                if let Some(date) = &note.daily_date {
                    let sql = format!(
                        "SELECT {NOTE_COLUMNS} FROM notes
                         WHERE kind='daily' AND daily_date=?1 AND deleted_at IS NULL LIMIT 1"
                    );
                    let existing = tx
                        .query_row(&sql, params![date], super::row_to_note)
                        .optional()?;
                    if let Some(existing_note) = existing {
                        let combined = if existing_note.content.trim().is_empty() {
                            content.clone()
                        } else if content.trim().is_empty() {
                            existing_note.content.clone()
                        } else {
                            format!("{}\n\n---\n\n{}", existing_note.content, content)
                        };
                        save_content_in(&tx, &existing_note.id, &combined, now)?;
                        summary.notes_merged += 1;
                        continue;
                    }
                }
            }

            let new_id = Uuid::new_v4().to_string();
            let (title, title_manual, daily_date) = match kind {
                NoteKind::Daily => (
                    note.daily_date.clone().unwrap_or_default(),
                    false,
                    note.daily_date.clone(),
                ),
                NoteKind::Note => {
                    let has_title = !note.title.trim().is_empty();
                    let title = if has_title {
                        note.title.clone()
                    } else {
                        derive_title(&content)
                    };
                    (title, has_title || note.title_manual, None)
                }
            };
            insert_note_full(
                &tx,
                &new_id,
                kind,
                daily_date.as_deref(),
                &title,
                title_manual,
                &content,
                note.pinned,
                note.pinned_at,
                note.created_at,
                note.updated_at,
                None,
                note.archived_at,
            )?;
            summary.notes_imported += 1;
        }

        tx.execute("INSERT INTO notes_fts(notes_fts) VALUES('rebuild')", [])?;
        tx.commit()?;
        Ok(summary)
    }
}

fn validate_bundle(bundle: Bundle) -> Result<ValidatedBundle> {
    if bundle.format != BUNDLE_FORMAT {
        return Err(AppError::Other(
            "file bukan bundle export ChillNote yang valid".to_string(),
        ));
    }
    if bundle.version != BUNDLE_VERSION {
        return Err(AppError::Other(format!(
            "versi bundle {} tidak didukung (didukung: {})",
            bundle.version, BUNDLE_VERSION
        )));
    }
    for note in &bundle.notes {
        match note.kind.as_str() {
            "note" => {}
            "daily" => {
                let date = note.daily_date.as_deref().unwrap_or("");
                if parse_date_key(date).is_none() {
                    return Err(AppError::Other(format!(
                        "tanggal daily note tidak valid: {date}"
                    )));
                }
            }
            other => {
                return Err(AppError::Other(format!(
                    "jenis catatan tidak dikenal: {other}"
                )))
            }
        }
    }

    let mut seen_ids: HashSet<String> = HashSet::new();
    let mut attachments = Vec::with_capacity(bundle.attachments.len());
    for attachment in &bundle.attachments {
        if !seen_ids.insert(attachment.id.clone()) {
            return Err(AppError::Other(format!(
                "id attachment ganda: {}",
                attachment.id
            )));
        }
        let data = STANDARD
            .decode(attachment.data_base64.as_bytes())
            .map_err(|e| AppError::Other(format!("data base64 rusak: {e}")))?;
        let actual_sha = sha256_hex(&data);
        if !attachment.sha256.is_empty() && attachment.sha256 != actual_sha {
            return Err(AppError::Other(format!(
                "checksum attachment {} tidak cocok",
                attachment.id
            )));
        }
        if attachment.byte_size != data.len() as u32 {
            return Err(AppError::Other(format!(
                "ukuran attachment {} tidak cocok",
                attachment.id
            )));
        }
        if attachment.width == 0 || attachment.height == 0 || !attachment.mime.starts_with("image/")
        {
            return Err(AppError::Other(format!(
                "metadata attachment {} tidak valid",
                attachment.id
            )));
        }
        attachments.push(ValidatedAttachment {
            meta: BundleAttachmentMeta {
                id: attachment.id.clone(),
                mime: attachment.mime.clone(),
                width: attachment.width,
                height: attachment.height,
                sha256: attachment.sha256.clone(),
            },
            data,
        });
    }

    Ok(ValidatedBundle {
        notes: bundle.notes,
        attachments,
    })
}

fn rewrite_attachment_ids(content: &str, map: &HashMap<String, String>) -> String {
    let mut out = content.to_string();
    let mut old_ids: Vec<&String> = map.keys().collect();
    old_ids.sort_by_key(|id| std::cmp::Reverse(id.len()));
    for old in old_ids {
        if let Some(new) = map.get(old) {
            out = out.replace(&format!("attachment:{old}"), &format!("attachment:{new}"));
        }
    }
    out
}

fn rewrite_image_links(content: &str, att_names: &HashMap<String, String>) -> String {
    let doc = parse_document(content);
    let images = doc.images();
    if images.is_empty() {
        return content.to_string();
    }
    let mut out = String::new();
    let mut cursor = 0usize;
    for image in images {
        if image.range.start < cursor {
            continue;
        }
        out.push_str(&content[cursor..image.range.start]);
        let replacement = match att_names.get(&image.id) {
            Some(name) => format!("![{}](attachments/{})", image.alt, name),
            None => content[image.range.clone()].to_string(),
        };
        out.push_str(&replacement);
        cursor = image.range.end;
    }
    out.push_str(&content[cursor..]);
    out
}

pub fn sanitize_filename(title: &str) -> String {
    let mut out = String::new();
    for ch in title.trim().chars() {
        if ch.is_control() || matches!(ch, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') {
            out.push('_');
        } else {
            out.push(ch);
        }
    }
    let trimmed = out
        .trim_matches(|c: char| c == '.' || c.is_whitespace())
        .to_string();
    if trimmed.is_empty() {
        "Untitled".to_string()
    } else {
        let limited: String = trimmed.chars().take(80).collect();
        limited
    }
}

fn ensure_unique(base: &str, used: &mut HashSet<String>) -> String {
    let lower = base.to_lowercase();
    if used.insert(lower) {
        return base.to_string();
    }
    let (stem, ext) = match base.rsplit_once('.') {
        Some((stem, ext)) if !stem.is_empty() => (stem, format!(".{ext}")),
        _ => (base, String::new()),
    };
    let mut n = 2;
    loop {
        let candidate = format!("{stem}-{n}{ext}");
        if used.insert(candidate.to_lowercase()) {
            return candidate;
        }
        n += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitize_and_unique_names() {
        assert_eq!(
            sanitize_filename("Belanja/ bulanan: hari?"),
            "Belanja_ bulanan_ hari_"
        );
        assert_eq!(sanitize_filename("   "), "Untitled");
        let mut used = HashSet::new();
        assert_eq!(ensure_unique("notes/A.md", &mut used), "notes/A.md");
        assert_eq!(ensure_unique("notes/A.md", &mut used), "notes/A-2.md");
        assert_eq!(ensure_unique("notes/A.md", &mut used), "notes/A-3.md");
    }

    #[test]
    fn rewrite_image_links_uses_relative_paths() {
        let content = "Teks ![foto](attachment:abc?w=100&h=80) akhir";
        let mut map = HashMap::new();
        map.insert("abc".to_string(), "abc.jpg".to_string());
        assert_eq!(
            rewrite_image_links(content, &map),
            "Teks ![foto](attachments/abc.jpg) akhir"
        );
    }

    #[test]
    fn rejects_bad_bundles() {
        let base = Bundle {
            format: BUNDLE_FORMAT.to_string(),
            version: BUNDLE_VERSION,
            exported_at: "2026-12-17T00:00:00Z".to_string(),
            notes: vec![],
            attachments: vec![],
        };
        assert!(validate_bundle(base.clone()).is_ok());
        let mut bad_format = base.clone();
        bad_format.format = "other".to_string();
        assert!(validate_bundle(bad_format).is_err());

        let mut newer = base;
        newer.version = 99;
        let err = validate_bundle(newer).unwrap_err().to_string();
        assert!(err.contains("versi bundle"));
    }
}
