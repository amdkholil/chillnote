//! Application state, navigation actions, autosave, workers and window handling.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant};

use chrono::NaiveDate;
use eframe::App;
use egui::{Context, Key, Modifiers, Pos2, Vec2};

use crate::domain::calendar::{date_key, parse_date_key, today_local};
use crate::domain::markdown::image_token;
use crate::domain::{
    now_unix, Note, NoteKind, SearchHit, Settings, SortMode, TaskEntry, ThemeMode, WindowGeometry,
};
use crate::editor::{EditorState, ImageTextures};
use crate::i18n::{Language, Strings};
use crate::icons::Icons;
use crate::storage::export::{ImportMode, ImportSummary};
use crate::storage::images::{self, ProcessedImage};
use crate::storage::Repository;
use crate::theme::{apply_theme, palette, Palette};
use crate::updater::{self, UpdateStatus};
use crate::views;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppMode {
    Notes,
    Daily,
    Tasks,
    Trash,
    Settings,
}

#[derive(Clone, Debug)]
pub enum ConfirmAction {
    PermanentDelete(String),
    EmptyTrash,
    ReplaceImport(PathBuf),
    CreateWikiNote(String),
}

#[derive(Clone, Debug)]
pub struct Toast {
    pub text: String,
    pub error: bool,
    pub at: Instant,
}

pub struct ImageJobResult {
    pub note_id: Option<String>,
    pub byte_index: usize,
    pub result: Result<ProcessedImage, String>,
}

pub struct JobFinished {
    pub message: String,
    pub error: bool,
    pub reload_all: bool,
}

pub struct AppState {
    pub repo: Repository,
    pub db_path: Option<PathBuf>,
    pub settings: Settings,
    pub palette: Palette,
    pub lang: Language,
    pub s: Strings,
    pub icons: Icons,
    pub mode: AppMode,
    pub editor: EditorState,
    pub textures: ImageTextures,
    pub focus_editor_pending: bool,
    pub sticky_buffer: String,
    pub sticky_dirty: bool,
    pub sticky_close_pending: bool,
    pub last_sticky_save: Instant,

    // Notes view
    pub notes: Vec<Note>,
    pub notes_view_archived: bool,
    pub archived_count: usize,
    pub selected_note_id: Option<String>,
    pub title_edit: String,
    pub tags: Vec<String>,
    pub tag_filter: Option<String>,
    pub backlinks: Vec<Note>,
    pub show_backlinks: bool,

    // Daily view
    pub cal_year: i32,
    pub cal_month: u32,
    pub selected_date: NaiveDate,
    pub marked_dates: BTreeSet<String>,
    pub draft_date: Option<String>,

    // Search
    pub search_open: bool,
    pub search_query: String,
    pub search_results: Vec<SearchHit>,
    pub search_selected: usize,
    pub search_focus_pending: bool,
    pub last_search_query: String,

    // Tasks
    pub tasks: Vec<TaskEntry>,
    pub show_completed_tasks: bool,

    // Trash
    pub trash: Vec<Note>,
    pub confirm: Option<ConfirmAction>,

    // Release updates
    pub update_status: UpdateStatus,
    pub update_tx: Sender<UpdateStatus>,
    pub update_rx: Receiver<UpdateStatus>,
    pub update_in_flight: bool,
    pub update_badge_visible: bool,

    // Settings / jobs / toasts
    pub toasts: Vec<Toast>,
    pub pending_job: Option<Receiver<JobFinished>>,
    pub job_progress: Option<String>,
    pub image_tx: Sender<ImageJobResult>,
    pub image_rx: Receiver<ImageJobResult>,
    pub pending_image_jobs: usize,
    pub last_dirty_buffer: String,
    pub last_edit_instant: Instant,
    pub window_clamped: bool,
    pub window_geometry_dirty: bool,
    pub last_window_save: Instant,
    /// Exact sidebar width in logical points (drives the panel every frame).
    pub sidebar_width: f32,
}

pub fn default_db_path() -> PathBuf {
    if let Ok(path) = std::env::var("CHILLNOTE_DB") {
        if !path.trim().is_empty() {
            return PathBuf::from(path);
        }
    }
    if let Some(dirs) = directories::ProjectDirs::from("dev", "ChillNote", "ChillNote") {
        dirs.data_dir().join("chillnote.db")
    } else {
        PathBuf::from("chillnote.db")
    }
}

/// Clamp a window geometry so its top-left is inside the monitor and its size fits.
pub fn clamp_window_to_monitor(geom: WindowGeometry, monitor: Vec2) -> WindowGeometry {
    let monitor_w = monitor.x.max(320.0);
    let monitor_h = monitor.y.max(240.0);
    let min_visible = 80.0_f32;
    let width = geom.width.clamp(480.0, monitor_w);
    let height = geom.height.clamp(360.0, monitor_h);
    let max_x = (monitor_w - min_visible).max(0.0);
    let max_y = (monitor_h - min_visible).max(0.0);
    let x = geom.x.clamp(0.0, max_x);
    let y = geom.y.clamp(0.0, max_y);
    WindowGeometry {
        x,
        y,
        width,
        height,
    }
}

impl AppState {
    pub fn new(repo: Repository, db_path: Option<PathBuf>) -> Self {
        let settings = repo.load_settings().unwrap_or_default();
        let initial_sidebar_width = settings
            .sidebar_width
            .unwrap_or_else(|| ((1.0 - settings.pane_ratio) * 1180.0).clamp(240.0, 480.0))
            .clamp(240.0, 480.0);
        let today = today_local();
        let (image_tx, image_rx) = mpsc::channel();
        let (update_tx, update_rx) = mpsc::channel();
        let mut app = Self {
            repo,
            db_path,
            palette: palette(settings.theme),
            lang: settings.language,
            s: Strings::for_language(settings.language),
            icons: Icons::default(),
            settings,
            mode: AppMode::Notes,
            editor: EditorState::new(),
            textures: ImageTextures::default(),
            focus_editor_pending: false,
            sticky_buffer: String::new(),
            sticky_dirty: false,
            sticky_close_pending: false,
            last_sticky_save: Instant::now(),
            notes: Vec::new(),
            notes_view_archived: false,
            archived_count: 0,
            selected_note_id: None,
            title_edit: String::new(),
            tags: Vec::new(),
            tag_filter: None,
            backlinks: Vec::new(),
            show_backlinks: false,
            cal_year: today.format("%Y").to_string().parse().unwrap_or(2026),
            cal_month: today.format("%m").to_string().parse().unwrap_or(1),
            selected_date: today,
            marked_dates: BTreeSet::new(),
            draft_date: None,
            search_open: false,
            search_query: String::new(),
            search_results: Vec::new(),
            search_selected: 0,
            search_focus_pending: false,
            last_search_query: String::new(),
            tasks: Vec::new(),
            show_completed_tasks: false,
            trash: Vec::new(),
            confirm: None,
            update_status: UpdateStatus::Idle,
            update_tx,
            update_rx,
            update_in_flight: false,
            update_badge_visible: false,
            toasts: Vec::new(),
            pending_job: None,
            job_progress: None,
            image_tx,
            image_rx,
            pending_image_jobs: 0,
            last_dirty_buffer: String::new(),
            last_edit_instant: Instant::now(),
            window_clamped: false,
            window_geometry_dirty: false,
            last_window_save: Instant::now(),
            sidebar_width: initial_sidebar_width,
        };
        app.reload_notes();
        if let Some(first) = app.notes.first().cloned() {
            app.selected_note_id = Some(first.id.clone());
            app.load_note_into_editor(&first);
        }
        app.reload_marks();
        app
    }

    pub fn set_sticky_note(&mut self, id: Option<&str>) {
        if id == self.settings.sticky_note_id.as_deref() {
            return;
        }
        self.save_sticky_now();
        self.settings.sticky_note_id = id.map(|s| s.to_string());
        self.sticky_dirty = false;
        if let Some(id) = id {
            self.sticky_buffer = self
                .repo
                .get_note(id)
                .ok()
                .flatten()
                .map(|n| n.content)
                .unwrap_or_default();
            // Autostart entry is written by the native lifecycle (start / on_exit).
            self.settings.autostart_enabled = true;
        } else {
            self.sticky_buffer.clear();
        }
        self.save_settings_now();
    }

    pub fn toggle_sticky_note(&mut self, id: &str) {
        if self.settings.sticky_note_id.as_deref() == Some(id) {
            self.set_sticky_note(None);
            self.toast(self.s.toast_sticky_off, false);
        } else {
            self.set_sticky_note(Some(id));
            self.toast(self.s.toast_sticky_on, false);
        }
    }

    pub fn set_autostart(&mut self, enabled: bool) {
        self.settings.autostart_enabled = enabled;
        self.save_settings_now();
        let result = if enabled {
            crate::autostart::enable()
        } else {
            crate::autostart::disable()
        };
        if let Err(e) = result {
            self.toast(
                self.s.toast_autostart_fail.replace("{e}", &e.to_string()),
                true,
            );
        }
    }

    pub fn save_sticky_now(&mut self) {
        if !self.sticky_dirty {
            return;
        }
        self.sticky_dirty = false;
        if let Some(id) = self.settings.sticky_note_id.clone() {
            if let Err(e) = self
                .repo
                .save_note_content(&id, &self.sticky_buffer, now_unix())
            {
                self.toast(self.s.toast_save_fail.replace("{e}", &e.to_string()), true);
            }
        }
    }

    fn show_sticky_viewport(&mut self, ctx: &Context) {
        let Some(sticky_id) = self.settings.sticky_note_id.clone() else {
            return;
        };
        if self
            .repo
            .get_note(&sticky_id)
            .ok()
            .flatten()
            .map(|n| n.deleted_at.is_some())
            .unwrap_or(true)
        {
            self.set_sticky_note(None);
            return;
        }
        let geom = self.settings.sticky_window;
        let size = geom
            .as_ref()
            .map(|w| [w.width.max(220.0), w.height.max(160.0)])
            .unwrap_or([300.0, 220.0]);
        let mut builder = egui::ViewportBuilder::default()
            .with_title("ChillNote Sticky")
            .with_decorations(false)
            .with_always_on_top()
            .with_resizable(true)
            .with_inner_size(size)
            .with_min_inner_size([200.0, 140.0])
            .with_icon(std::sync::Arc::new(crate::brand::window_icon()));
        if let Some(w) = &geom {
            builder = builder.with_position([w.x, w.y]);
        }
        let id = egui::ViewportId::from_hash_of("chillnote-sticky");
        ctx.show_viewport_immediate(id, builder, |ui, _class| {
            crate::views::sticky_view(ui, self);
        });
        if self.sticky_close_pending {
            self.sticky_close_pending = false;
            self.set_sticky_note(None);
            ctx.send_viewport_cmd_to(egui::ViewportId::ROOT, egui::ViewportCommand::Visible(true));
        }
    }

    /// Called once by the native entry point, after the window is created.
    /// Kept separate from `new()` so headless tests never make network calls.
    pub fn start(&mut self) {
        if let Some(id) = self.settings.sticky_note_id.clone() {
            match self.repo.get_note(&id) {
                Ok(Some(note)) if note.deleted_at.is_none() => {
                    self.sticky_buffer = note.content;
                }
                _ => self.settings.sticky_note_id = None,
            }
        }
        if self.settings.autostart_enabled {
            if let Err(e) = crate::autostart::enable() {
                self.toast(
                    self.s.toast_autostart_fail.replace("{e}", &e.to_string()),
                    true,
                );
            }
        }
        if self.settings.update_check_enabled {
            self.check_for_updates();
        }
    }

    pub fn check_for_updates(&mut self) {
        if self.update_in_flight {
            return;
        }
        self.update_in_flight = true;
        self.update_status = UpdateStatus::Checking;

        let tx = self.update_tx.clone();
        let current = env!("CARGO_PKG_VERSION").to_string();
        std::thread::spawn(move || {
            let config = ureq::Agent::config_builder()
                .timeout_global(Some(Duration::from_secs(8)))
                .build();
            let agent = ureq::Agent::new_with_config(config);
            let status = match agent
                .get(updater::RELEASES_URL)
                .header("User-Agent", "chillnote-update-check")
                .call()
            {
                Ok(mut response) => match response.body_mut().read_to_string() {
                    Ok(body) => updater::parse_release_response(&body, &current),
                    Err(_) => UpdateStatus::Failed,
                },
                Err(_) => UpdateStatus::Failed,
            };
            let _ = tx.send(status);
        });
    }

    pub fn set_language(&mut self, language: Language) {
        self.lang = language;
        self.s = Strings::for_language(language);
        self.settings.language = language;
        self.save_settings_now();
    }

    pub fn set_update_check_enabled(&mut self, enabled: bool) {
        self.settings.update_check_enabled = enabled;
        self.save_settings_now();
    }

    pub fn dismiss_update_badge(&mut self) {
        self.update_badge_visible = false;
        if let UpdateStatus::Available { version, .. } = &self.update_status {
            self.settings.last_notified_version = Some(version.clone());
            self.save_settings_now();
        }
    }

    pub fn busy(&self) -> bool {
        self.pending_job.is_some()
    }

    pub fn toast(&mut self, text: impl Into<String>, error: bool) {
        self.toasts.push(Toast {
            text: text.into(),
            error,
            at: Instant::now(),
        });
        if self.toasts.len() > 6 {
            self.toasts.remove(0);
        }
    }

    pub fn save_settings_now(&mut self) {
        if let Err(e) = self.repo.save_settings(&self.settings) {
            self.toast(
                self.s.toast_settings_fail.replace("{e}", &e.to_string()),
                true,
            );
        }
    }

    pub fn apply_theme(&mut self, ctx: &Context) {
        apply_theme(ctx, self.settings.theme);
        self.palette = palette(self.settings.theme);
    }

    // ------------------------------------------------------------ reloads

    pub fn reload_notes(&mut self) {
        self.tags = self.repo.list_tags(NoteKind::Note).unwrap_or_default();
        if let Some(tag) = &self.tag_filter {
            if !self.tags.contains(tag) {
                self.tag_filter = None;
            }
        }
        self.archived_count = self
            .repo
            .list_archived_notes(self.settings.sort_mode)
            .map(|v| v.len())
            .unwrap_or(0);
        self.notes = if self.notes_view_archived {
            self.repo
                .list_archived_notes(self.settings.sort_mode)
                .unwrap_or_default()
        } else {
            self.repo
                .list_active_notes(
                    NoteKind::Note,
                    self.settings.sort_mode,
                    self.tag_filter.as_deref(),
                )
                .unwrap_or_default()
        };
        if let Some(id) = &self.selected_note_id {
            if !self.notes.iter().any(|n| &n.id == id) {
                // Keep selected only if the editor still shows it; otherwise clear.
                if self.editor.note_id.as_deref() != Some(id.as_str()) {
                    self.selected_note_id = None;
                }
            }
        }
    }

    pub fn reload_marks(&mut self) {
        self.marked_dates = self
            .repo
            .list_daily_dates_with_content()
            .unwrap_or_default();
    }

    pub fn reload_tasks(&mut self) {
        self.tasks = self.repo.all_tasks().unwrap_or_default();
    }

    pub fn reload_trash(&mut self) {
        self.trash = self.repo.list_trash().unwrap_or_default();
    }

    pub fn reload_backlinks(&mut self) {
        if let Some(id) = &self.editor.note_id {
            if let Some(note) = self.repo.get_note(id).ok().flatten() {
                self.backlinks = self
                    .repo
                    .list_backlinks(&note.id, note.display_title())
                    .unwrap_or_default();
                return;
            }
        }
        self.backlinks.clear();
    }

    // -------------------------------------------------------------- editor

    fn load_note_into_editor(&mut self, note: &Note) {
        self.editor.load_note(&note.id, &note.content);
        self.draft_date = None;
        self.title_edit = note.title.clone();
        self.last_dirty_buffer = note.content.clone();
        self.last_edit_instant = Instant::now();
        self.show_backlinks = false;
        self.backlinks = self
            .repo
            .list_backlinks(&note.id, note.display_title())
            .unwrap_or_default();
        self.focus_editor_pending = true;
    }

    pub fn set_notes_view_archived(&mut self, archived: bool) {
        if self.busy() || self.notes_view_archived == archived {
            return;
        }
        self.flush_current_note();
        self.notes_view_archived = archived;
        self.reload_notes();
        let note = self
            .selected_note_id
            .as_ref()
            .and_then(|id| self.notes.iter().find(|n| &n.id == id).cloned())
            .or_else(|| self.notes.first().cloned());
        if let Some(note) = note {
            self.selected_note_id = Some(note.id.clone());
            self.load_note_into_editor(&note);
        } else {
            self.selected_note_id = None;
            self.editor.close();
        }
    }

    pub fn archive_note_by_id(&mut self, id: &str) {
        if self.busy() {
            return;
        }
        if self.editor.note_id.as_deref() == Some(id) {
            self.flush_current_note();
        }
        let now = now_unix();
        match self.repo.archive_note(id, now) {
            Ok(()) => {
                self.reload_notes();
                if self.selected_note_id.as_deref() == Some(id) {
                    let next = self.notes.first().cloned();
                    if let Some(note) = next {
                        self.load_note_into_editor(&note);
                        self.selected_note_id = Some(note.id.clone());
                    } else {
                        self.selected_note_id = None;
                        self.editor.close();
                    }
                }
                self.toast(self.s.toast_archived, false);
            }
            Err(e) => self.toast(
                self.s.toast_archive_fail.replace("{e}", &e.to_string()),
                true,
            ),
        }
    }

    pub fn unarchive_note_by_id(&mut self, id: &str) {
        if self.busy() {
            return;
        }
        let now = now_unix();
        match self.repo.unarchive_note(id, now) {
            Ok(()) => {
                self.reload_notes();
                if self.selected_note_id.as_deref() == Some(id) {
                    let next = self.notes.first().cloned();
                    if let Some(note) = next {
                        self.load_note_into_editor(&note);
                        self.selected_note_id = Some(note.id.clone());
                    } else {
                        self.selected_note_id = None;
                        self.editor.close();
                    }
                }
                self.toast(self.s.toast_unarchived, false);
            }
            Err(e) => self.toast(
                self.s.toast_archive_fail.replace("{e}", &e.to_string()),
                true,
            ),
        }
    }

    pub fn select_note(&mut self, id: &str) {
        if self.busy() {
            return;
        }
        self.flush_current_note();
        if let Ok(Some(note)) = self.repo.get_note(id) {
            self.selected_note_id = Some(note.id.clone());
            self.load_note_into_editor(&note);
        }
    }

    pub fn new_note(&mut self) {
        if self.busy() {
            return;
        }
        if self.mode != AppMode::Notes {
            self.switch_mode(AppMode::Notes);
        }
        if self.notes_view_archived {
            self.notes_view_archived = false;
            self.reload_notes();
        }
        self.flush_current_note();
        let now = now_unix();
        match self
            .repo
            .create_note(NoteKind::Note, None, "", false, "", now)
        {
            Ok(note) => {
                self.selected_note_id = Some(note.id.clone());
                self.reload_notes();
                self.load_note_into_editor(&note);
                self.title_edit.clear();
                self.toast(self.s.toast_note_created, false);
            }
            Err(e) => self.toast(
                self.s.toast_create_fail.replace("{e}", &e.to_string()),
                true,
            ),
        }
    }

    /// Persist the open editor buffer if it has unsaved changes.
    pub fn flush_current_note(&mut self) {
        if !self.editor.dirty {
            return;
        }
        let now = now_unix();
        if let Some(id) = self.editor.note_id.clone() {
            match self.repo.save_note_content(&id, &self.editor.buffer, now) {
                Ok(saved) => {
                    self.editor.dirty = false;
                    self.last_dirty_buffer = self.editor.buffer.clone();
                    self.tags = self.repo.list_tags(NoteKind::Note).unwrap_or_default();
                    if !saved.title_manual {
                        self.title_edit = saved.title.clone();
                    }
                    self.reload_notes();
                    if self.mode == AppMode::Daily {
                        self.reload_marks();
                    }
                    self.reload_backlinks();
                    if self.mode == AppMode::Tasks {
                        self.reload_tasks();
                    }
                }
                Err(e) => {
                    self.toast(self.s.toast_save_fail.replace("{e}", &e.to_string()), true);
                }
            }
        } else if let Some(date) = self.draft_date.clone() {
            let template = self.settings.render_daily_template(&date);
            if self.editor.buffer != template {
                match self.repo.create_note(
                    NoteKind::Daily,
                    Some(&date),
                    "",
                    false,
                    &self.editor.buffer,
                    now,
                ) {
                    Ok(note) => {
                        self.editor.note_id = Some(note.id.clone());
                        self.editor.dirty = false;
                        self.draft_date = None;
                        self.last_dirty_buffer = self.editor.buffer.clone();
                        self.title_edit = date;
                        self.reload_marks();
                        self.reload_backlinks();
                    }
                    Err(e) => self.toast(
                        self.s.toast_daily_save_fail.replace("{e}", &e.to_string()),
                        true,
                    ),
                }
            } else {
                self.editor.dirty = false;
            }
        }
    }

    pub fn delete_selected_note(&mut self) {
        let Some(id) = self
            .selected_note_id
            .clone()
            .or_else(|| self.editor.note_id.clone())
        else {
            return;
        };
        if self.editor.note_id.as_deref() == Some(id.as_str()) {
            self.flush_current_note();
        }
        let now = now_unix();
        if let Err(e) = self.repo.trash_note(&id, now) {
            self.toast(self.s.toast_trash_fail.replace("{e}", &e.to_string()), true);
            return;
        }
        self.selected_note_id = None;
        self.editor.close();
        self.draft_date = None;
        self.reload_notes();
        self.reload_backlinks();
        if self.mode == AppMode::Daily {
            self.reload_marks();
        }
        if !self.notes.is_empty() {
            let first = self.notes[0].clone();
            self.selected_note_id = Some(first.id.clone());
            self.load_note_into_editor(&first);
        }
        self.toast(self.s.note_moved_to_trash, false);
    }

    pub fn delete_daily_note(&mut self) {
        let Some(id) = self.editor.note_id.clone() else {
            return;
        };
        self.flush_current_note();
        let now = now_unix();
        if let Err(e) = self.repo.trash_note(&id, now) {
            self.toast(self.s.toast_trash_fail.replace("{e}", &e.to_string()), true);
            return;
        }
        self.editor.close();
        self.draft_date = None;
        self.reload_marks();
        // Reopen the date (will be an empty draft).
        self.open_date(self.selected_date, false);
        self.toast(self.s.toast_daily_trashed, false);
    }

    pub fn toggle_pin(&mut self, id: &str) {
        let Some(note) = self.repo.get_note(id).ok().flatten() else {
            return;
        };
        let now = now_unix();
        if let Err(e) = self.repo.set_pin(id, !note.pinned, now) {
            self.toast(self.s.toast_pin_fail.replace("{e}", &e.to_string()), true);
            return;
        }
        self.reload_notes();
    }

    pub fn set_title_from_field(&mut self, new_title: String) {
        self.title_edit = new_title.clone();
        let Some(id) = self.editor.note_id.clone() else {
            return;
        };
        // Daily notes always use their date as title.
        if self.mode == AppMode::Daily {
            return;
        }
        let now = now_unix();
        if let Err(e) = self.repo.set_note_title(&id, &new_title, true, now) {
            self.toast(self.s.toast_title_fail.replace("{e}", &e.to_string()), true);
        } else {
            self.reload_notes();
        }
    }

    // --------------------------------------------------------------- modes

    pub fn switch_mode(&mut self, mode: AppMode) {
        if self.busy() {
            return;
        }
        if self.mode == mode {
            return;
        }
        self.flush_current_note();
        if mode != AppMode::Notes && self.notes_view_archived {
            self.notes_view_archived = false;
            self.reload_notes();
        }
        self.mode = mode;
        match mode {
            AppMode::Notes => {
                self.reload_notes();
                let note = self
                    .selected_note_id
                    .as_ref()
                    .and_then(|id| self.notes.iter().find(|n| &n.id == id).cloned())
                    .or_else(|| self.notes.first().cloned());
                if let Some(note) = note {
                    self.selected_note_id = Some(note.id.clone());
                    self.load_note_into_editor(&note);
                } else {
                    self.editor.close();
                    self.selected_note_id = None;
                }
            }
            AppMode::Daily => {
                self.reload_marks();
                let date = self.selected_date;
                self.open_date(date, true);
            }
            AppMode::Tasks => self.reload_tasks(),
            AppMode::Trash => self.reload_trash(),
            AppMode::Settings => {}
        }
    }

    pub fn open_date(&mut self, date: NaiveDate, flush: bool) {
        if self.busy() {
            return;
        }
        if flush {
            self.flush_current_note();
        }
        self.selected_date = date;
        self.cal_year = date
            .format("%Y")
            .to_string()
            .parse()
            .unwrap_or(self.cal_year);
        self.cal_month = date
            .format("%m")
            .to_string()
            .parse()
            .unwrap_or(self.cal_month);
        let key = date_key(date);
        let today = date_key(today_local());
        if key == today {
            match self.repo.rollover_tasks(&today, now_unix()) {
                Ok(true) => {
                    self.reload_marks();
                    self.toast(self.s.toast_rollover, false);
                }
                Ok(false) => {}
                Err(e) => self.toast(
                    self.s.toast_rollover_fail.replace("{e}", &e.to_string()),
                    true,
                ),
            }
        }
        match self.repo.get_active_daily(&key) {
            Ok(Some(note)) => {
                self.load_note_into_editor(&note);
            }
            Ok(None) => {
                let template = self.settings.render_daily_template(&key);
                self.editor.load_note("", &template);
                self.editor.note_id = None;
                self.draft_date = Some(key.clone());
                self.title_edit = key;
                self.last_dirty_buffer = template;
                self.show_backlinks = false;
                self.backlinks.clear();
                self.focus_editor_pending = true;
            }
            Err(e) => self.toast(
                self.s.toast_daily_open_fail.replace("{e}", &e.to_string()),
                true,
            ),
        }
    }

    // ------------------------------------------------------------- search

    pub fn open_search(&mut self) {
        self.search_open = true;
        self.search_query.clear();
        self.last_search_query.clear();
        self.search_focus_pending = true;
        self.search_selected = 0;
        self.update_search_results();
    }

    pub fn close_search(&mut self) {
        self.search_open = false;
    }

    pub fn update_search_results(&mut self) {
        if self.search_query != self.last_search_query {
            self.last_search_query = self.search_query.clone();
            self.search_results = self.repo.search(&self.search_query, 30).unwrap_or_default();
            self.search_selected = 0;
        }
    }

    pub fn open_search_result(&mut self, index: usize) {
        let Some(hit) = self.search_results.get(index).cloned() else {
            return;
        };
        self.search_open = false;
        self.flush_current_note();
        self.open_note_hit(&hit);
    }

    fn open_note_hit(&mut self, hit: &SearchHit) {
        match hit.kind {
            NoteKind::Note => {
                if self.mode != AppMode::Notes {
                    self.mode = AppMode::Notes;
                    self.reload_notes();
                }
                self.select_note(&hit.note_id);
            }
            NoteKind::Daily => {
                let date = hit
                    .daily_date
                    .as_deref()
                    .and_then(parse_date_key)
                    .unwrap_or_else(today_local);
                self.mode = AppMode::Daily;
                self.reload_marks();
                self.open_date(date, false);
            }
        }
    }

    // -------------------------------------------------------------- tags

    pub fn set_tag_filter(&mut self, tag: Option<String>) {
        self.flush_current_note();
        self.tag_filter = tag;
        if self.mode != AppMode::Notes {
            self.switch_mode(AppMode::Notes);
        }
        self.reload_notes();
    }

    // ------------------------------------------------------------- tasks

    pub fn open_note_by_id(&mut self, note_id: &str) {
        self.flush_current_note();
        let Ok(Some(note)) = self.repo.get_note(note_id) else {
            return;
        };
        if note.kind == NoteKind::Daily {
            let date = note
                .daily_date
                .as_deref()
                .and_then(parse_date_key)
                .unwrap_or_else(today_local);
            self.mode = AppMode::Daily;
            self.reload_marks();
            self.open_date(date, false);
        } else {
            self.mode = AppMode::Notes;
            self.reload_notes();
            self.select_note(&note.id);
        }
    }

    pub fn open_task_source(&mut self, task: &TaskEntry) {
        self.flush_current_note();
        match task.kind {
            NoteKind::Note => {
                self.mode = AppMode::Notes;
                self.reload_notes();
                self.select_note(&task.note_id);
            }
            NoteKind::Daily => {
                let date = task
                    .daily_date
                    .as_deref()
                    .and_then(parse_date_key)
                    .unwrap_or_else(today_local);
                self.mode = AppMode::Daily;
                self.reload_marks();
                self.open_date(date, false);
            }
        }
    }

    pub fn toggle_task_entry(&mut self, task: &TaskEntry) {
        self.flush_current_note();
        if let Err(e) = self
            .repo
            .toggle_task(&task.note_id, task.checkbox_byte, now_unix())
        {
            self.toast(self.s.toast_task_fail.replace("{e}", &e.to_string()), true);
            return;
        }
        self.reload_tasks();
        if self.editor.note_id.as_deref() == Some(task.note_id.as_str()) {
            if let Ok(Some(note)) = self.repo.get_note(&task.note_id) {
                let was_dirty = self.editor.dirty;
                self.load_note_into_editor(&note);
                self.editor.dirty = was_dirty;
            }
        }
        if self.mode == AppMode::Daily {
            self.reload_marks();
        }
    }

    // ------------------------------------------------------------- trash

    pub fn restore_from_trash(&mut self, id: &str) {
        match self.repo.restore_note(id, now_unix()) {
            Ok(_) => {
                self.reload_trash();
                self.reload_notes();
                self.reload_marks();
                self.toast(self.s.toast_restored, false);
            }
            Err(e) => self.toast(
                self.s.toast_restore_fail.replace("{e}", &e.to_string()),
                true,
            ),
        }
    }

    pub fn confirm_permanent_delete(&mut self, id: &str) {
        match self.repo.permanent_delete(id) {
            Ok(_) => {
                self.reload_trash();
                self.toast(self.s.toast_delete_permanent, false);
            }
            Err(e) => self.toast(
                self.s.toast_delete_fail.replace("{e}", &e.to_string()),
                true,
            ),
        }
    }

    pub fn confirm_empty_trash(&mut self) {
        match self.repo.empty_trash() {
            Ok(_) => {
                self.reload_trash();
                self.toast(self.s.toast_trash_emptied, false);
            }
            Err(e) => self.toast(
                self.s.toast_empty_trash_fail.replace("{e}", &e.to_string()),
                true,
            ),
        }
    }

    // ------------------------------------------------------ links / wiki

    pub fn open_url(&mut self, url: &str) {
        let Some((program, args)) = link_command(url) else {
            self.toast(self.s.toast_link_unsupported, true);
            return;
        };
        let result = std::process::Command::new(program).args(&args).spawn();
        if result.is_err() {
            self.toast(self.s.toast_link_open_fail.replace("{url}", url), true);
        }
    }

    pub fn open_wiki_target(&mut self, target: &str) {
        self.flush_current_note();
        match self.repo.find_active_by_title(target) {
            Ok(Some(note)) => {
                if note.kind == NoteKind::Daily {
                    let date = note
                        .daily_date
                        .as_deref()
                        .and_then(parse_date_key)
                        .unwrap_or_else(today_local);
                    self.mode = AppMode::Daily;
                    self.reload_marks();
                    self.open_date(date, false);
                } else {
                    self.mode = AppMode::Notes;
                    self.reload_notes();
                    self.select_note(&note.id);
                }
            }
            Ok(None) => {
                self.confirm = Some(ConfirmAction::CreateWikiNote(target.trim().to_string()));
            }
            Err(e) => self.toast(
                self.s.toast_link_search_fail.replace("{e}", &e.to_string()),
                true,
            ),
        }
    }

    pub fn create_wiki_note(&mut self, title: &str) {
        self.flush_current_note();
        let now = now_unix();
        match self
            .repo
            .create_note(NoteKind::Note, None, title, true, "", now)
        {
            Ok(note) => {
                self.mode = AppMode::Notes;
                self.reload_notes();
                self.selected_note_id = Some(note.id.clone());
                self.load_note_into_editor(&note);
                self.title_edit = title.to_string();
                self.toast(self.s.toast_wiki_created.replace("{title}", title), false);
            }
            Err(e) => self.toast(
                self.s.toast_create_fail.replace("{e}", &e.to_string()),
                true,
            ),
        }
    }

    // ------------------------------------------------------------ settings

    pub fn set_theme(&mut self, theme: ThemeMode, ctx: &Context) {
        if self.settings.theme != theme {
            self.settings.theme = theme;
            self.apply_theme(ctx);
            self.save_settings_now();
        }
    }

    pub fn set_font_size(&mut self, size: f32) {
        let clamped = Settings::clamp_font_size(size);
        if (self.settings.editor_font_size - clamped).abs() > 0.01 {
            self.settings.editor_font_size = clamped;
            self.save_settings_now();
        }
    }

    pub fn set_daily_template(&mut self, template: String) {
        self.settings.daily_template = template;
        self.save_settings_now();
    }

    pub fn set_sort_mode(&mut self, sort: SortMode) {
        self.settings.sort_mode = sort;
        self.save_settings_now();
        self.reload_notes();
    }

    pub fn set_sidebar_width(&mut self, width: f32, content_width: f32) {
        let width = width.clamp(240.0, 480.0);
        self.sidebar_width = width;
        self.settings.sidebar_width = Some(width);
        if content_width > 0.0 {
            self.settings.pane_ratio = (1.0 - width / content_width).clamp(0.3, 0.85);
        }
    }

    // ------------------------------------------------------ jobs/workers

    pub fn start_export_json(&mut self, path: PathBuf) {
        let s = self.s;
        self.start_job(
            move |db_path| {
                let repo = open_repo_at(db_path, s.db_path_unavailable)?;
                repo.export_json_to_file(&path).map_err(|e| e.to_string())?;
                Ok(s.job_export_json_done
                    .replace("{}", &path.display().to_string()))
            },
            s.job_exporting_json,
        );
    }

    pub fn start_export_markdown(&mut self, path: PathBuf) {
        let s = self.s;
        self.start_job(
            move |db_path| {
                let repo = open_repo_at(db_path, s.db_path_unavailable)?;
                repo.export_markdown_zip(&path).map_err(|e| e.to_string())?;
                Ok(s.job_export_markdown_done
                    .replace("{}", &path.display().to_string()))
            },
            s.job_exporting_markdown,
        );
    }

    pub fn start_import(&mut self, path: PathBuf, mode: ImportMode) {
        let s = self.s;
        self.flush_current_note();
        self.editor.close();
        self.draft_date = None;
        let label = if mode == ImportMode::Replace {
            s.job_replace_label
        } else {
            s.job_merge_label
        };
        self.start_job(
            move |db_path| {
                let mut repo = open_repo_at(db_path, s.db_path_unavailable)?;
                let summary: ImportSummary = repo
                    .import_json_from_file(&path, mode)
                    .map_err(|e| e.to_string())?;
                Ok(s.job_import_done_fmt
                    .replace("{}", &summary.notes_imported.to_string())
                    .replace("{}", &summary.notes_merged.to_string())
                    .replace("{}", &summary.attachments_added.to_string())
                    .replace("{}", &summary.attachments_reused.to_string()))
            },
            label,
        );
    }

    fn start_job<F>(&mut self, job: F, progress: &str)
    where
        F: FnOnce(Option<&Path>) -> Result<String, String> + Send + 'static,
    {
        if self.busy() {
            return;
        }
        let result = if let Some(db_path) = &self.db_path {
            let (tx, rx) = mpsc::channel();
            let db = db_path.clone();
            std::thread::spawn(move || {
                let outcome = match job(Some(&db)) {
                    Ok(message) => JobFinished {
                        message,
                        error: false,
                        reload_all: true,
                    },
                    Err(e) => JobFinished {
                        message: e,
                        error: true,
                        reload_all: false,
                    },
                };
                let _ = tx.send(outcome);
            });
            self.pending_job = Some(rx);
            self.job_progress = Some(progress.to_string());
            return;
        } else {
            job(None)
        };
        match result {
            Ok(message) => {
                self.toast(message, false);
                self.reload_after_job();
            }
            Err(e) => self.toast(e, true),
        }
    }

    fn reload_after_job(&mut self) {
        // Invalidate cached textures since attachments may have changed.
        self.textures = ImageTextures::default();
        self.editor.close();
        self.draft_date = None;
        self.reload_notes();
        self.reload_marks();
        self.reload_tasks();
        self.reload_trash();
        if self.mode == AppMode::Notes {
            if let Some(first) = self.notes.first().cloned() {
                self.selected_note_id = Some(first.id.clone());
                self.load_note_into_editor(&first);
            } else {
                self.selected_note_id = None;
            }
        } else if self.mode == AppMode::Daily {
            let date = self.selected_date;
            self.open_date(date, false);
        }
    }

    pub fn poll_jobs(&mut self) {
        if let Some(rx) = &self.pending_job {
            match rx.try_recv() {
                Ok(outcome) => {
                    self.pending_job = None;
                    self.job_progress = None;
                    self.toast(outcome.message, outcome.error);
                    if outcome.reload_all {
                        self.reload_after_job();
                    }
                }
                Err(mpsc::TryRecvError::Empty) => {}
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.pending_job = None;
                    self.job_progress = None;
                }
            }
        }

        while let Ok(result) = self.image_rx.try_recv() {
            self.pending_image_jobs = self.pending_image_jobs.saturating_sub(1);
            match result.result {
                Ok(processed) => {
                    if result.note_id != self.editor.note_id
                        || self.mode == AppMode::Tasks
                        || self.mode == AppMode::Trash
                    {
                        continue;
                    }
                    match self.repo.insert_attachment(&processed, now_unix()) {
                        Ok(attachment) => {
                            let width = (processed.width as f32).min(512.0);
                            let height = processed.height as f32;
                            let token = image_token(&attachment.id, "gambar", width, height);
                            let sel = (result.byte_index, result.byte_index);
                            let range =
                                self.editor
                                    .insert_image_token(result.byte_index, &token, sel);
                            self.editor.selected_image = Some(range);
                        }
                        Err(e) => {
                            self.toast(self.s.toast_save_fail.replace("{e}", &e.to_string()), true)
                        }
                    }
                }
                Err(e) => self.toast(
                    self.s
                        .toast_image_process_fail
                        .replace("{e}", &e.to_string()),
                    true,
                ),
            }
        }

        while let Ok(status) = self.update_rx.try_recv() {
            self.update_in_flight = false;
            self.settings.last_update_check = Some(now_unix());
            let mut badge = false;
            if let UpdateStatus::Available { version, .. } = &status {
                if self.settings.last_notified_version.as_deref() != Some(version.as_str()) {
                    badge = true;
                    self.settings.last_notified_version = Some(version.clone());
                }
            }
            self.update_status = status;
            self.update_badge_visible = badge;
            self.save_settings_now();
        }
    }

    /// Spawn an image-processing job and insert its token when it finishes.
    fn enqueue_image_job<F>(&mut self, byte_index: usize, process: F)
    where
        F: FnOnce() -> Result<ProcessedImage, String> + Send + 'static,
    {
        let note_id = self.editor.note_id.clone();
        let tx = self.image_tx.clone();
        self.pending_image_jobs += 1;
        std::thread::spawn(move || {
            let result = process();
            let _ = tx.send(ImageJobResult {
                note_id,
                byte_index,
                result,
            });
        });
        self.toast(self.s.toast_image_processing, false);
    }

    /// Try to read an image from the clipboard and enqueue it.
    ///
    /// `explicit` is true for the toolbar button: always report failures.
    /// For `Ctrl+V` we stay quiet when the clipboard holds plain text, so the
    /// editor can paste it normally instead.
    fn try_paste_clipboard_image(&mut self, ctx: &Context, explicit: bool) -> bool {
        if self.busy() {
            return false;
        }
        if self.editor.note_id.is_none() && self.draft_date.is_none() {
            if explicit {
                self.toast(self.s.toast_open_note_first, true);
            }
            return false;
        }

        let mut clipboard = match arboard::Clipboard::new() {
            Ok(cb) => cb,
            Err(e) => {
                if explicit {
                    self.toast(
                        self.s.toast_clipboard_fail.replace("{e}", &e.to_string()),
                        true,
                    );
                }
                return false;
            }
        };

        let image = match clipboard.get_image() {
            Ok(img) => img,
            Err(e) => {
                if explicit {
                    self.toast(
                        self.s
                            .toast_clipboard_no_image
                            .replace("{e}", &e.to_string()),
                        true,
                    );
                } else if clipboard.get_text().is_err() {
                    self.toast(self.s.toast_clipboard_empty, true);
                }
                return false;
            }
        };

        let bytes = image.bytes.into_owned();
        let width = image.width as u32;
        let height = image.height as u32;
        let sel = crate::editor::view::current_selection_bytes(ctx, &self.editor);
        self.enqueue_image_job(sel.0, move || images::process_rgba(&bytes, width, height));
        true
    }

    /// Check clipboard for an image without consuming the Ctrl+V event unless one exists.
    pub fn maybe_handle_image_paste(&mut self, ctx: &Context) {
        if !crate::editor::editor_focused(ctx) {
            return;
        }
        let wants_paste =
            ctx.input(|i| i.key_pressed(Key::V) && i.modifiers.command && !i.modifiers.alt);
        if !wants_paste {
            return;
        }
        if self.try_paste_clipboard_image(ctx, false) {
            ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::V));
        }
    }

    /// Toolbar fallback for image paste (works even without Ctrl+V focus).
    pub fn paste_image_from_clipboard(&mut self, ctx: &Context) {
        self.try_paste_clipboard_image(ctx, true);
    }

    /// Import image files dropped onto the window into the open note.
    pub fn handle_dropped_files(&mut self, ctx: &Context) {
        let files: Vec<_> = ctx.input(|i| i.raw.dropped_files.clone());
        if files.is_empty() {
            return;
        }
        if !matches!(self.mode, AppMode::Notes | AppMode::Daily) {
            return;
        }
        if self.editor.note_id.is_none() && self.draft_date.is_none() {
            self.toast(self.s.toast_open_note_first, true);
            return;
        }

        for file in files {
            let path = file.path().to_path_buf();
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| "gambar".to_string());
            let supported = path
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| {
                    matches!(
                        e.to_ascii_lowercase().as_str(),
                        "png" | "jpg" | "jpeg" | "webp" | "gif" | "bmp"
                    )
                })
                .unwrap_or(false);
            if !supported {
                self.toast(self.s.toast_unsupported_file.replace("{name}", &name), true);
                continue;
            }
            let bytes = match std::fs::read(&path) {
                Ok(b) => b,
                Err(e) => {
                    self.toast(
                        self.s
                            .toast_read_file_fail
                            .replace("{name}", &name)
                            .replace("{e}", &e.to_string()),
                        true,
                    );
                    continue;
                }
            };
            let sel = crate::editor::view::current_selection_bytes(ctx, &self.editor);
            self.enqueue_image_job(sel.0, move || images::process_bytes(&bytes));
        }
    }

    // ------------------------------------------------------- global input

    pub fn handle_global_shortcuts(&mut self, ctx: &Context) {
        if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::K)) {
            if self.search_open {
                self.close_search();
            } else {
                self.open_search();
            }
            return;
        }
        if self.search_open || self.confirm.is_some() {
            return;
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::N)) {
            self.new_note();
            return;
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::S)) {
            self.flush_current_note();
            self.toast(self.s.toast_saved, false);
            return;
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Num1)) {
            self.switch_mode(AppMode::Notes);
            return;
        }
        if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Num2)) {
            self.switch_mode(AppMode::Daily);
        }
    }

    pub fn handle_confirm_action(&mut self, _ctx: &Context, action: ConfirmAction) {
        self.perform_confirm_action(action);
    }

    pub fn perform_confirm_action(&mut self, action: ConfirmAction) {
        self.confirm = None;
        match action {
            ConfirmAction::PermanentDelete(id) => self.confirm_permanent_delete(&id),
            ConfirmAction::EmptyTrash => self.confirm_empty_trash(),
            ConfirmAction::ReplaceImport(path) => {
                self.start_import(path, ImportMode::Replace);
            }
            ConfirmAction::CreateWikiNote(title) => self.create_wiki_note(&title),
        }
    }

    // ---------------------------------------------------------- window

    fn clamp_window_if_needed(&mut self, ctx: &Context) {
        if self.window_clamped {
            return;
        }
        self.window_clamped = true;
        let Some(stored) = self.settings.window else {
            return;
        };
        let info = ctx.input(|i| i.viewport().clone());
        let monitor = info.monitor_size.unwrap_or(Vec2::new(1280.0, 800.0));
        let clamped = clamp_window_to_monitor(stored, monitor);
        let was_offscreen = (clamped.x - stored.x).abs() > 1.0
            || (clamped.y - stored.y).abs() > 1.0
            || (clamped.width - stored.width).abs() > 1.0
            || (clamped.height - stored.height).abs() > 1.0;
        if was_offscreen {
            if info.inner_rect.is_some() {
                ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(Pos2::new(
                    clamped.x, clamped.y,
                )));
                ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(Vec2::new(
                    clamped.width,
                    clamped.height,
                )));
            }
            self.settings.window = Some(clamped);
        }
    }

    fn track_window_geometry(&mut self, ctx: &Context) {
        let info = ctx.input(|i| i.viewport().clone());
        if let Some(rect) = info.inner_rect {
            let geom = WindowGeometry {
                x: rect.min.x,
                y: rect.min.y,
                width: rect.width(),
                height: rect.height(),
            };
            let changed = match self.settings.window {
                Some(old) => {
                    (old.x - geom.x).abs() > 1.0
                        || (old.y - geom.y).abs() > 1.0
                        || (old.width - geom.width).abs() > 1.0
                        || (old.height - geom.height).abs() > 1.0
                }
                None => true,
            };
            if changed && !info.maximized.unwrap_or(false) && !info.fullscreen.unwrap_or(false) {
                self.settings.window = Some(geom);
                self.window_geometry_dirty = true;
            }
        }
        if self.window_geometry_dirty
            && self.last_window_save.elapsed() > Duration::from_millis(800)
        {
            if let Some(geom) = self.settings.window {
                let _ = self.repo.save_window_geometry(&geom);
            }
            self.window_geometry_dirty = false;
            self.last_window_save = Instant::now();
        }
    }

    fn persist_before_close(&mut self, ctx: &Context) {
        self.flush_current_note();
        let info = ctx.input(|i| i.viewport().clone());
        if let Some(rect) = info.inner_rect {
            if !info.maximized.unwrap_or(false) && !info.fullscreen.unwrap_or(false) {
                self.settings.window = Some(WindowGeometry {
                    x: rect.min.x,
                    y: rect.min.y,
                    width: rect.width(),
                    height: rect.height(),
                });
            }
        }
        self.save_settings_now();
    }

    pub fn autosave_tick(&mut self, ctx: &Context) {
        if self.busy() {
            return;
        }
        if self.editor.dirty {
            if self.editor.buffer != self.last_dirty_buffer {
                self.last_dirty_buffer = self.editor.buffer.clone();
                self.last_edit_instant = Instant::now();
            } else if self.last_edit_instant.elapsed() >= Duration::from_millis(500) {
                self.flush_current_note();
            }
            ctx.request_repaint_after(Duration::from_millis(120));
        }
    }
}

/// Build the OS command used to open an external URL. Only web and mail links are allowed.
pub fn link_command(url: &str) -> Option<(&'static str, Vec<String>)> {
    let trimmed = url.trim();
    if !(trimmed.starts_with("http://")
        || trimmed.starts_with("https://")
        || trimmed.starts_with("mailto:"))
    {
        return None;
    }
    if cfg!(target_os = "windows") {
        Some((
            "cmd",
            vec![
                "/C".to_string(),
                "start".to_string(),
                String::new(),
                trimmed.to_string(),
            ],
        ))
    } else if cfg!(target_os = "macos") {
        Some(("open", vec![trimmed.to_string()]))
    } else {
        Some(("xdg-open", vec![trimmed.to_string()]))
    }
}

fn open_repo_at(db_path: Option<&Path>, unavailable: &str) -> Result<Repository, String> {
    match db_path {
        Some(path) => Repository::open(path).map_err(|e| e.to_string()),
        None => Err(unavailable.to_string()),
    }
}

impl App for AppState {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.render(ui);
    }

    fn on_exit(&mut self) {
        self.flush_current_note();
        self.save_sticky_now();
        let _ = crate::autostart::sync(self.settings.autostart_enabled);
        let _ = self.repo.save_settings(&self.settings);
    }
}

impl AppState {
    /// Show a left sidebar whose width is fully controlled by `self.sidebar_width`.
    ///
    /// The panel itself is non-resizable (`.exact_size`); resizing is handled by
    /// our own drag handle at the panel's right edge. This avoids egui's
    /// `PanelState` margin feedback loop that caused the divider to creep or
    /// snap back, and makes the width deterministic across frames/sessions.
    fn show_sidebar_panel(
        &mut self,
        ui: &mut egui::Ui,
        id_salt: &str,
        content: fn(&mut egui::Ui, &mut Self),
    ) {
        let ctx = ui.ctx().clone();
        let left = ui.available_rect_before_wrap().left();
        let width = self.sidebar_width;
        let p = self.palette;

        let response = egui::Panel::left(id_salt)
            .resizable(false)
            .exact_size(width)
            .frame(
                egui::Frame::NONE
                    .fill(p.panel)
                    .stroke(egui::Stroke::new(1.0, p.border))
                    .inner_margin(egui::Margin::symmetric(14, 12)),
            )
            .show(ui, |ui| content(ui, self));

        // Thin draggable strip just inside the panel's right edge (fully inside
        // the panel so the CentralPanel can't steal the pointer).
        let outer = response.response.rect;
        let handle_rect = egui::Rect::from_min_size(
            egui::pos2(outer.right() - 6.0, outer.top()),
            egui::vec2(6.0, outer.height()),
        );
        let handle_id = ui.scope_id().with((id_salt, "sidebar-resize"));
        let handle = ui.interact(handle_rect, handle_id, egui::Sense::drag());

        // Visual affordance: a divider line that brightens on hover/drag.
        let line_color = if handle.hovered() || handle.dragged() {
            p.accent
        } else {
            p.border
        };
        ui.painter().vline(
            outer.right() - 1.0,
            egui::Rangef::new(outer.top(), outer.bottom()),
            egui::Stroke::new(1.5, line_color),
        );

        if handle.hovered() || handle.dragged() {
            ctx.set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
        }

        if handle.dragged() {
            if let Some(pos) = handle.interact_pointer_pos() {
                let content_width = ctx.content_rect().width().max(1.0);
                self.set_sidebar_width(pos.x - left, content_width);
            }
        }
    }

    /// Render the whole application into the root `Ui` (also used by UI tests).
    pub fn render(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        self.poll_jobs();
        self.handle_global_shortcuts(&ctx);
        self.clamp_window_if_needed(&ctx);
        self.track_window_geometry(&ctx);

        if ctx.input(|i| i.viewport().close_requested()) {
            if self.settings.sticky_note_id.is_some() {
                // Keep the sticky note alive when the main window is closed.
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
                self.flush_current_note();
                self.save_settings_now();
            } else {
                self.persist_before_close(&ctx);
            }
        }

        self.maybe_handle_image_paste(&ctx);
        self.handle_dropped_files(&ctx);

        // Views.
        egui::Panel::top("top_bar")
            .resizable(false)
            .exact_size(42.0)
            .frame(
                egui::Frame::NONE
                    .fill(self.palette.panel)
                    .stroke(egui::Stroke::new(1.0, self.palette.border))
                    .inner_margin(egui::Margin::symmetric(12, 5)),
            )
            .show(ui, |ui| views::top_bar(ui, self));

        if self.mode == AppMode::Notes {
            self.show_sidebar_panel(ui, "notes_sidebar", views::notes_sidebar);
        } else if self.mode == AppMode::Daily {
            self.show_sidebar_panel(ui, "daily_sidebar", views::daily_sidebar);
        }

        egui::CentralPanel::default()
            .frame(
                egui::Frame::NONE
                    .fill(self.palette.bg)
                    .inner_margin(egui::Margin::symmetric(20, 16)),
            )
            .show(ui, |ui| match self.mode {
                AppMode::Notes | AppMode::Daily => views::editor_pane(ui, self),
                AppMode::Tasks => views::tasks_view(ui, self),
                AppMode::Trash => views::trash_view(ui, self),
                AppMode::Settings => views::settings_view(ui, self),
            });

        views::overlays(&ctx, self);
        views::toasts(&ctx, self);

        if self.focus_editor_pending && !self.search_open {
            self.focus_editor_pending = false;
            crate::editor::focus_editor(&ctx);
        }

        self.autosave_tick(&ctx);
        self.show_sticky_viewport(&ctx);
    }
}

#[cfg(test)]
mod tests {
    use super::link_command;

    #[test]
    fn link_command_accepts_only_safe_schemes() {
        let (program, args) = link_command("https://example.com/a").unwrap();
        assert!(!program.is_empty());
        assert!(args.iter().any(|a| a == "https://example.com/a"));
        assert!(link_command("mailto:user@example.com").is_some());
        assert!(link_command("javascript:alert(1)").is_none());
        assert!(link_command("file:///etc/passwd").is_none());
        assert!(link_command("not a url").is_none());
    }
}
