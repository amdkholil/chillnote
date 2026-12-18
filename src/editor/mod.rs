//! Rich-text live-preview editor state and commands.

pub mod commands;
pub mod layout;
pub mod view;

use std::ops::Range;
use std::time::{Duration, Instant};

use commands::{
    handle_enter, indent_selection, remove_range, set_image_size, toggle_checkbox, toggle_mark,
    MarkKind,
};

pub use view::{
    current_selection_bytes, editor_focused, focus_editor, show_editor, EditorEvents,
    ImageTextures, EDITOR_ID,
};

#[derive(Clone, Debug)]
pub enum EditorCommand {
    ToggleMark(MarkKind),
    Enter,
    Indent {
        outdent: bool,
    },
    ToggleCheckbox {
        checkbox_byte: usize,
    },
    DeleteImage {
        range: Range<usize>,
    },
    SetImageSize {
        range: Range<usize>,
        width: f32,
        height: f32,
    },
}

#[derive(Clone, Debug)]
struct Snapshot {
    buffer: String,
    sel: (usize, usize),
}

#[derive(Clone, Debug)]
pub struct ImageDrag {
    pub attachment_id: String,
    pub corner: usize,
    pub aspect: f32,
    pub start_width: f32,
    pub start_height: f32,
    pub pushed: bool,
}

pub struct EditorState {
    pub note_id: Option<String>,
    pub buffer: String,
    pub dirty: bool,
    pub selected_image: Option<Range<usize>>,
    pub pending_cursor: Option<(usize, usize)>,
    pub active_line: usize,
    pub drag: Option<ImageDrag>,
    pub last_geometry: layout::EditorGeometry,
    pub layout_cache: Option<LayoutCache>,
    history_tip_buffer: String,
    history_tip_sel: (usize, usize),
    undo_stack: Vec<Snapshot>,
    redo_stack: Vec<Snapshot>,
    last_hist_time: Option<Instant>,
    force_break: bool,
}

pub struct LayoutCache {
    pub key: LayoutKey,
    pub galley: std::sync::Arc<egui::Galley>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LayoutKey {
    pub content_hash: u64,
    pub active_line: usize,
    pub wrap_width: u32,
    pub font_size_milli: u32,
    pub dark: bool,
}

impl Default for EditorState {
    fn default() -> Self {
        Self::new()
    }
}

impl EditorState {
    pub fn new() -> Self {
        Self {
            note_id: None,
            buffer: String::new(),
            dirty: false,
            selected_image: None,
            pending_cursor: None,
            active_line: 0,
            drag: None,
            last_geometry: layout::EditorGeometry::default(),
            layout_cache: None,
            history_tip_buffer: String::new(),
            history_tip_sel: (0, 0),
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            last_hist_time: None,
            force_break: false,
        }
    }

    pub fn load_note(&mut self, id: &str, content: &str) {
        self.note_id = Some(id.to_string());
        self.buffer = content.to_string();
        self.dirty = false;
        self.selected_image = None;
        self.pending_cursor = None;
        self.active_line = 0;
        self.drag = None;
        self.layout_cache = None;
        self.history_tip_buffer = content.to_string();
        self.history_tip_sel = (0, 0);
        self.undo_stack.clear();
        self.redo_stack.clear();
        self.last_hist_time = None;
        self.force_break = false;
        self.last_geometry = layout::EditorGeometry::default();
    }

    pub fn close(&mut self) {
        self.note_id = None;
        self.buffer.clear();
        self.dirty = false;
        self.selected_image = None;
        self.pending_cursor = None;
        self.drag = None;
        self.layout_cache = None;
        self.last_geometry = layout::EditorGeometry::default();
        self.undo_stack.clear();
        self.redo_stack.clear();
        self.history_tip_buffer.clear();
        self.history_tip_sel = (0, 0);
        self.last_hist_time = None;
        self.force_break = false;
    }

    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }

    /// Record typing performed by TextEdit, grouping keystrokes into undo steps.
    pub fn record_typing(&mut self, now: Instant, sel_bytes: (usize, usize)) {
        if self.buffer == self.history_tip_buffer {
            return;
        }
        let should_push = self.force_break
            || self
                .last_hist_time
                .map(|t| now.duration_since(t) > Duration::from_millis(800))
                .unwrap_or(true);
        if should_push {
            self.undo_stack.push(Snapshot {
                buffer: self.history_tip_buffer.clone(),
                sel: self.history_tip_sel,
            });
            self.redo_stack.clear();
            self.force_break = false;
        }
        self.history_tip_buffer = self.buffer.clone();
        self.history_tip_sel = sel_bytes;
        self.last_hist_time = Some(now);
        self.dirty = true;
    }

    pub fn push_undo_snapshot(&mut self, _sel_bytes: (usize, usize)) {
        self.undo_stack.push(Snapshot {
            buffer: self.history_tip_buffer.clone(),
            sel: self.history_tip_sel,
        });
        self.redo_stack.clear();
        self.force_break = true;
    }

    fn apply_new_state(
        &mut self,
        new_buffer: String,
        new_sel: (usize, usize),
        sel_before: (usize, usize),
        snapshot: bool,
    ) {
        if snapshot {
            self.undo_stack.push(Snapshot {
                buffer: self.buffer.clone(),
                sel: sel_before,
            });
            self.redo_stack.clear();
        }
        self.buffer = new_buffer;
        self.pending_cursor = Some(new_sel);
        self.history_tip_buffer = self.buffer.clone();
        self.history_tip_sel = new_sel;
        self.force_break = true;
        self.dirty = true;
        self.selected_image = None;
    }

    pub fn apply_command(&mut self, cmd: EditorCommand, sel_bytes: (usize, usize)) -> bool {
        let start = sel_bytes.0.min(sel_bytes.1).min(self.buffer.len());
        let end = sel_bytes.1.max(sel_bytes.0).min(self.buffer.len());
        let start = commands::clamp_to_char_boundary(&self.buffer, start);
        let end = commands::clamp_to_char_boundary(&self.buffer, end.max(start));
        let selection = start..end;

        match cmd {
            EditorCommand::ToggleMark(kind) => {
                let (new_buffer, new_sel) = toggle_mark(&self.buffer, selection, kind);
                if new_buffer == self.buffer {
                    return false;
                }
                self.apply_new_state(new_buffer, (new_sel.start, new_sel.end), sel_bytes, true);
                true
            }
            EditorCommand::Enter => {
                let (new_buffer, new_sel) = handle_enter(&self.buffer, selection);
                if new_buffer == self.buffer {
                    return false;
                }
                self.apply_new_state(new_buffer, (new_sel.start, new_sel.end), sel_bytes, true);
                true
            }
            EditorCommand::Indent { outdent } => {
                let (new_buffer, new_sel) = indent_selection(&self.buffer, selection, outdent);
                if new_buffer == self.buffer {
                    return false;
                }
                self.apply_new_state(new_buffer, (new_sel.start, new_sel.end), sel_bytes, true);
                true
            }
            EditorCommand::ToggleCheckbox { checkbox_byte } => {
                match toggle_checkbox(&self.buffer, checkbox_byte) {
                    Ok(new_buffer) => {
                        self.apply_new_state(new_buffer, sel_bytes, sel_bytes, true);
                        true
                    }
                    Err(_) => false,
                }
            }
            EditorCommand::DeleteImage { range } => {
                let (new_buffer, caret) = remove_range(&self.buffer, range);
                if new_buffer == self.buffer {
                    return false;
                }
                self.apply_new_state(new_buffer, (caret, caret), sel_bytes, true);
                true
            }
            EditorCommand::SetImageSize {
                range,
                width,
                height,
            } => {
                if let Some((new_buffer, new_range)) =
                    set_image_size(&self.buffer, range, width, height)
                {
                    self.apply_new_state(new_buffer, sel_bytes, sel_bytes, true);
                    self.selected_image = Some(new_range);
                    true
                } else {
                    false
                }
            }
        }
    }

    pub fn undo(&mut self, sel_bytes: (usize, usize)) -> bool {
        let Some(snap) = self.undo_stack.pop() else {
            return false;
        };
        self.redo_stack.push(Snapshot {
            buffer: self.buffer.clone(),
            sel: sel_bytes,
        });
        self.buffer = snap.buffer;
        self.pending_cursor = Some(snap.sel);
        self.history_tip_buffer = self.buffer.clone();
        self.history_tip_sel = snap.sel;
        self.force_break = true;
        self.dirty = true;
        self.selected_image = None;
        true
    }

    pub fn redo(&mut self, sel_bytes: (usize, usize)) -> bool {
        let Some(snap) = self.redo_stack.pop() else {
            return false;
        };
        self.undo_stack.push(Snapshot {
            buffer: self.buffer.clone(),
            sel: sel_bytes,
        });
        self.buffer = snap.buffer;
        self.pending_cursor = Some(snap.sel);
        self.history_tip_buffer = self.buffer.clone();
        self.history_tip_sel = snap.sel;
        self.force_break = true;
        self.dirty = true;
        self.selected_image = None;
        true
    }

    /// Replace the buffer with the result of an external pure command.
    pub fn apply_text_result(
        &mut self,
        new_buffer: String,
        new_sel: Range<usize>,
        sel_before: (usize, usize),
    ) -> bool {
        if new_buffer == self.buffer {
            return false;
        }
        let new_sel_tuple = (new_sel.start, new_sel.end);
        self.apply_new_state(new_buffer, new_sel_tuple, sel_before, true);
        true
    }

    /// Insert a pasted image token at `byte_index` as an undoable edit.
    pub fn insert_image_token(
        &mut self,
        byte_index: usize,
        token: &str,
        sel_before: (usize, usize),
    ) -> Range<usize> {
        let idx = commands::clamp_to_char_boundary(&self.buffer, byte_index.min(self.buffer.len()));
        self.undo_stack.push(Snapshot {
            buffer: self.buffer.clone(),
            sel: sel_before,
        });
        self.redo_stack.clear();
        let mut new_buffer = String::with_capacity(self.buffer.len() + token.len());
        new_buffer.push_str(&self.buffer[..idx]);
        new_buffer.push_str(token);
        new_buffer.push_str(&self.buffer[idx..]);
        let range = idx..idx + token.len();
        self.buffer = new_buffer;
        self.pending_cursor = Some((range.end, range.end));
        self.history_tip_buffer = self.buffer.clone();
        self.history_tip_sel = (range.end, range.end);
        self.force_break = true;
        self.dirty = true;
        self.selected_image = Some(range.clone());
        range
    }

    /// Live update of an image's display size during a drag (no extra undo steps).
    pub fn resize_image_live(
        &mut self,
        range: Range<usize>,
        width: f32,
        height: f32,
    ) -> Option<Range<usize>> {
        let (new_buffer, new_range) = set_image_size(&self.buffer, range, width, height)?;
        self.buffer = new_buffer;
        self.history_tip_buffer = self.buffer.clone();
        self.dirty = true;
        if let Some(sel) = &self.selected_image {
            if sel.start >= new_range.start && sel.end <= new_range.end.max(sel.end) {
                // Keep the selected token range valid after the text changed.
                let old_start = sel.start.min(new_range.start);
                self.selected_image = Some(old_start..new_range.end);
            }
        }
        self.selected_image = Some(new_range.clone());
        Some(new_range)
    }

    pub fn finish_drag(&mut self, sel_bytes: (usize, usize)) {
        self.drag = None;
        self.history_tip_buffer = self.buffer.clone();
        self.history_tip_sel = sel_bytes;
        self.force_break = true;
        self.dirty = true;
    }
}

/// Compute a stable hash for layout caching.
pub fn content_hash(source: &str) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    source.hash(&mut hasher);
    hasher.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typing_groups_into_one_undo_step() {
        let mut state = EditorState::new();
        state.load_note("n1", "a");
        let t0 = Instant::now();
        state.buffer = "ab".to_string();
        state.record_typing(t0, (2, 2));
        state.buffer = "abc".to_string();
        state.record_typing(t0 + Duration::from_millis(100), (3, 3));
        assert!(state.undo((3, 3)));
        assert_eq!(state.buffer, "a");
        assert!(state.redo((1, 1)));
        assert_eq!(state.buffer, "abc");
    }

    #[test]
    fn typing_after_pause_creates_new_undo_step() {
        let mut state = EditorState::new();
        state.load_note("n1", "");
        let t0 = Instant::now();
        state.buffer = "a".to_string();
        state.record_typing(t0, (1, 1));
        state.buffer = "a\nb".to_string();
        state.record_typing(t0 + Duration::from_secs(2), (3, 3));
        assert!(state.undo((3, 3)));
        assert_eq!(state.buffer, "a");
        assert!(state.undo((1, 1)));
        assert_eq!(state.buffer, "");
    }

    #[test]
    fn commands_are_undoable_and_break_typing_group() {
        let mut state = EditorState::new();
        state.load_note("n1", "halo dunia");
        let t0 = Instant::now();
        state.buffer = "halo dunia!".to_string();
        state.record_typing(t0, (11, 11));

        assert!(state.apply_command(EditorCommand::ToggleMark(MarkKind::Bold), (5, 10)));
        assert_eq!(state.buffer, "halo **dunia**!");
        assert!(state.undo((5, 17)));
        assert_eq!(state.buffer, "halo dunia!");
        assert!(state.undo((11, 11)));
        assert_eq!(state.buffer, "halo dunia");
    }

    #[test]
    fn checkbox_and_image_commands() {
        let mut state = EditorState::new();
        state.load_note("n1", "- [ ] satu");
        assert!(state.apply_command(EditorCommand::ToggleCheckbox { checkbox_byte: 3 }, (0, 0)));
        assert_eq!(state.buffer, "- [x] satu");
        assert!(state.undo((0, 0)));
        assert_eq!(state.buffer, "- [ ] satu");

        let mut state = EditorState::new();
        let src = "a ![x](attachment:id1?w=100&h=80) b";
        state.load_note("n1", src);
        assert!(state.apply_command(EditorCommand::DeleteImage { range: 2..36 }, (0, 0)));
        assert!(!state.buffer.contains("attachment"));
        assert!(state.undo((0, 0)));
        assert_eq!(state.buffer, src);
    }

    #[test]
    fn live_resize_does_not_push_extra_undo_steps() {
        let mut state = EditorState::new();
        let src = "![x](attachment:id1?w=100&h=80)";
        state.load_note("n1", src);
        state.push_undo_snapshot((0, 0));
        let r1 = state.resize_image_live(0..src.len(), 200.0, 160.0).unwrap();
        let new_src = state.buffer.clone();
        let r2 = state.resize_image_live(r1.clone(), 300.0, 240.0).unwrap();
        assert_eq!(state.buffer, "![x](attachment:id1?w=300&h=240)");
        assert_eq!(r2.start, r1.start);
        assert_eq!(r2.end, r1.end);
        assert!(state.undo((0, 0)));
        assert_eq!(state.buffer, src);
        let _ = new_src;
    }
}
