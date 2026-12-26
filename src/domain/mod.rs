pub mod calendar;
pub mod markdown;

use serde::{Deserialize, Serialize};

use crate::i18n::Language;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NoteKind {
    Note,
    Daily,
}

impl NoteKind {
    pub fn as_str(self) -> &'static str {
        match self {
            NoteKind::Note => "note",
            NoteKind::Daily => "daily",
        }
    }

    pub fn parse(s: &str) -> Self {
        match s {
            "daily" => NoteKind::Daily,
            _ => NoteKind::Note,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Note {
    pub id: String,
    pub kind: NoteKind,
    pub daily_date: Option<String>,
    pub title: String,
    pub title_manual: bool,
    pub content: String,
    pub plain_text: String,
    pub pinned: bool,
    pub pinned_at: Option<i64>,
    pub created_at: i64,
    pub updated_at: i64,
    pub deleted_at: Option<i64>,
    pub archived_at: Option<i64>,
}

impl Note {
    pub fn display_title(&self) -> &str {
        if self.title.trim().is_empty() {
            "Untitled"
        } else {
            &self.title
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Attachment {
    pub id: String,
    pub sha256: String,
    pub mime: String,
    pub width: u32,
    pub height: u32,
    pub byte_size: u32,
    pub created_at: i64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AttachmentWithData {
    pub meta: Attachment,
    pub data: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TaskRef {
    pub line_index: usize,
    pub line_start: usize,
    pub checkbox_byte: usize,
    pub checked: bool,
    pub text: String,
    pub indent: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TaskEntry {
    pub note_id: String,
    pub note_title: String,
    pub kind: NoteKind,
    pub daily_date: Option<String>,
    pub line_index: usize,
    pub checkbox_byte: usize,
    pub checked: bool,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SearchHit {
    pub note_id: String,
    pub title: String,
    pub kind: NoteKind,
    pub daily_date: Option<String>,
    pub snippet: String,
    pub updated_at: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SortMode {
    Updated,
    Created,
    Title,
}

impl SortMode {
    pub fn as_str(self) -> &'static str {
        match self {
            SortMode::Updated => "updated",
            SortMode::Created => "created",
            SortMode::Title => "title",
        }
    }

    pub fn parse(s: &str) -> Self {
        match s {
            "created" => SortMode::Created,
            "title" => SortMode::Title,
            _ => SortMode::Updated,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemeMode {
    Dark,
    Light,
}

impl ThemeMode {
    pub fn as_str(self) -> &'static str {
        match self {
            ThemeMode::Dark => "dark",
            ThemeMode::Light => "light",
        }
    }

    pub fn parse(s: &str) -> Self {
        match s {
            "light" => ThemeMode::Light,
            _ => ThemeMode::Dark,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct WindowGeometry {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub theme: ThemeMode,
    pub editor_font_size: f32,
    pub sort_mode: SortMode,
    pub daily_template: String,
    pub pane_ratio: f32,
    /// Exact sidebar width in logical points, persisted across sessions.
    pub sidebar_width: Option<f32>,
    /// Whether release checks run automatically on startup.
    pub update_check_enabled: bool,
    pub language: Language,
    /// Unix timestamp of the last release check.
    pub last_update_check: Option<i64>,
    /// Latest version for which the user was already notified.
    pub last_notified_version: Option<String>,
    pub sticky_note_id: Option<String>,
    pub sticky_window: Option<WindowGeometry>,
    pub autostart_enabled: bool,
    pub window: Option<WindowGeometry>,
    pub last_rollover_date: Option<String>,
}

pub const MIN_FONT_SIZE: f32 = 12.0;
pub const MAX_FONT_SIZE: f32 = 24.0;
pub const DEFAULT_FONT_SIZE: f32 = 15.0;
pub const DEFAULT_DAILY_TEMPLATE: &str = "# {{date}}\n\n";

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: ThemeMode::Dark,
            editor_font_size: DEFAULT_FONT_SIZE,
            sort_mode: SortMode::Updated,
            daily_template: DEFAULT_DAILY_TEMPLATE.to_string(),
            pane_ratio: 0.68,
            sidebar_width: None,
            update_check_enabled: true,
            language: Language::default(),
            last_update_check: None,
            last_notified_version: None,
            sticky_note_id: None,
            sticky_window: None,
            autostart_enabled: false,
            window: None,
            last_rollover_date: None,
        }
    }
}

impl Settings {
    pub fn clamp_font_size(size: f32) -> f32 {
        size.clamp(MIN_FONT_SIZE, MAX_FONT_SIZE)
    }

    pub fn clamped_font_size(&self) -> f32 {
        Self::clamp_font_size(self.editor_font_size)
    }

    pub fn render_daily_template(&self, date: &str) -> String {
        self.daily_template.replace("{{date}}", date)
    }
}

pub fn now_unix() -> i64 {
    chrono::Utc::now().timestamp()
}
