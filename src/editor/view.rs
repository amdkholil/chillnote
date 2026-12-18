//! egui rendering of the live-preview editor with overlay interactions.

use std::collections::HashMap;
use std::ops::Range;
use std::sync::Arc;

use egui::text::{CCursor, CCursorRange};
use egui::widgets::text_edit::TextEditState;
use egui::{
    pos2, vec2, Color32, Context, FontFamily, FontId, Key, Modifiers, Rect, ScrollArea, Sense,
    Stroke, StrokeKind, TextEdit, TextureHandle, TextureOptions, Ui,
};

use super::commands::char_to_byte;
use super::layout::{
    build_layout_job, byte_selection_to_chars, char_selection_to_bytes, collect_geometry,
    CheckboxGeom, ImageGeom,
};
use super::{content_hash, EditorCommand, EditorState, ImageDrag, LayoutCache, LayoutKey};
use crate::domain::markdown::{parse_document, parse_image_at, ParsedDocument, RunKind};
use crate::storage::Repository;
use crate::theme::Palette;

pub const EDITOR_ID: &str = "chillnote-editor";

#[derive(Default)]
pub struct ImageTextures {
    handles: HashMap<String, TextureHandle>,
}

impl ImageTextures {
    pub fn ensure_loaded(&mut self, ctx: &Context, repo: &Repository, id: &str) -> bool {
        if self.handles.contains_key(id) {
            return true;
        }
        let Ok(Some(attachment)) = repo.get_attachment(id) else {
            return false;
        };
        let Ok(img) = image::load_from_memory(&attachment.data) else {
            return false;
        };
        let rgba = img.to_rgba8();
        let [w, h] = [rgba.width() as usize, rgba.height() as usize];
        let color = egui::ColorImage::from_rgba_unmultiplied([w, h], rgba.as_raw());
        let handle = ctx.load_texture(
            format!("chillnote-attachment-{id}"),
            color,
            TextureOptions::LINEAR,
        );
        self.handles.insert(id.to_string(), handle);
        true
    }

    pub fn invalidate(&mut self, id: &str) {
        self.handles.remove(id);
    }
}

#[derive(Default, Debug)]
pub struct EditorEvents {
    pub open_url: Option<String>,
    pub open_wiki: Option<String>,
    pub open_tag: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ClickTarget {
    Url(String),
    Wiki(String),
    Tag(String),
}

/// Resolve a click at byte offset `byte` to a link, wiki-link, or tag target.
pub fn click_target_at(source: &str, byte: usize) -> Option<ClickTarget> {
    let doc = parse_document(source);
    let line = doc
        .lines
        .iter()
        .find(|l| byte >= l.line_start && byte <= l.line_end)?;
    if let Some(link) = line
        .links
        .iter()
        .find(|l| byte >= l.range.start && byte <= l.range.end)
    {
        return Some(ClickTarget::Url(link.url.clone()));
    }
    for run in &line.runs {
        match &run.kind {
            RunKind::WikiLink(target) if byte >= run.range.start && byte <= run.range.end => {
                return Some(ClickTarget::Wiki(target.clone()));
            }
            RunKind::Tag(tag) if byte >= run.range.start && byte <= run.range.end => {
                return Some(ClickTarget::Tag(tag.clone()));
            }
            _ => {}
        }
    }
    None
}

pub fn current_selection_bytes(ctx: &Context, state: &EditorState) -> (usize, usize) {
    let Some(te) = TextEditState::load(ctx, egui::Id::unique(EDITOR_ID)) else {
        return (0, 0);
    };
    let Some(range) = te.cursor.char_range() else {
        return (0, 0);
    };
    let chars = range.as_sorted_char_range();
    let bytes = char_selection_to_bytes(&state.buffer, chars.start.0, chars.end.0);
    (bytes.start, bytes.end)
}

pub fn editor_focused(ctx: &Context) -> bool {
    ctx.memory(|m| m.has_focus(egui::Id::unique(EDITOR_ID)))
}

pub fn focus_editor(ctx: &Context) {
    ctx.memory_mut(|m| m.request_focus(egui::Id::unique(EDITOR_ID)));
}

fn line_index_at(doc: &crate::domain::markdown::ParsedDocument, byte: usize) -> usize {
    for (i, line) in doc.lines.iter().enumerate() {
        if byte >= line.line_start && byte <= line.line_end {
            return i;
        }
    }
    doc.lines.len().saturating_sub(1)
}

fn set_text_edit_cursor(ctx: &Context, byte_sel: (usize, usize), source: &str) {
    let chars = byte_selection_to_chars(source, &(byte_sel.0..byte_sel.1));
    let mut te = TextEditState::load(ctx, egui::Id::unique(EDITOR_ID)).unwrap_or_default();
    te.cursor.set_char_range(Some(CCursorRange::two(
        CCursor::new(chars.0),
        CCursor::new(chars.1),
    )));
    te.store(ctx, egui::Id::unique(EDITOR_ID));
}

/// Handle keyboard shortcuts before TextEdit sees them. Returns true if an edit happened.
/// Find an image token whose edge touches the caret. `before` means the caret
/// is immediately to the right of the token (Backspace); otherwise Delete.
fn image_token_at_caret(doc: &ParsedDocument, caret: usize, before: bool) -> Option<Range<usize>> {
    for line in &doc.lines {
        for run in &line.runs {
            if !matches!(run.kind, RunKind::Image { .. }) {
                continue;
            }
            if (before && run.range.end == caret) || (!before && run.range.start == caret) {
                return Some(run.range.clone());
            }
        }
    }
    None
}

fn handle_shortcuts(ui: &mut Ui, state: &mut EditorState) -> bool {
    let ctx = ui.ctx().clone();
    let sel = current_selection_bytes(&ctx, state);

    let redo = ui.input_mut(|i| {
        i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z)
            || i.consume_key(Modifiers::COMMAND, Key::Y)
    });
    if redo {
        if state.redo(sel) {
            return true;
        }
        return false;
    }
    if ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Z)) {
        if state.undo(sel) {
            return true;
        }
        return false;
    }

    // Formatting shortcuts.
    let mark_shortcut = if ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::B)) {
        Some(super::commands::MarkKind::Bold)
    } else if ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::I)) {
        Some(super::commands::MarkKind::Italic)
    } else if ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::U)) {
        Some(super::commands::MarkKind::Underline)
    } else if ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::E)) {
        Some(super::commands::MarkKind::Code)
    } else if ui.input_mut(|i| i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::X)) {
        Some(super::commands::MarkKind::Strike)
    } else {
        None
    };
    if let Some(kind) = mark_shortcut {
        state.apply_command(EditorCommand::ToggleMark(kind), sel);
        return true;
    }

    // Delete images atomically: either the explicitly selected image, or the
    // token directly adjacent to the caret. Without this, Backspace after an
    // image would eat a single character and leave a broken markdown fragment.
    let wants_delete = ui.input(|i| {
        i.modifiers.is_none() && (i.key_pressed(Key::Backspace) || i.key_pressed(Key::Delete))
    });
    if wants_delete {
        let range = state.selected_image.clone().or_else(|| {
            if sel.0 != sel.1 {
                return None;
            }
            let caret = sel.0.min(sel.1);
            let backspace = ui.input(|i| i.key_pressed(Key::Backspace));
            let doc = parse_document(&state.buffer);
            image_token_at_caret(&doc, caret, backspace)
        });
        if let Some(range) = range {
            ui.input_mut(|i| {
                if i.key_pressed(Key::Backspace) {
                    i.consume_key(Modifiers::NONE, Key::Backspace);
                } else {
                    i.consume_key(Modifiers::NONE, Key::Delete);
                }
            });
            state.apply_command(EditorCommand::DeleteImage { range }, sel);
            return true;
        }
    }

    // Enter: list continuation / newline.
    if ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter)) {
        state.apply_command(EditorCommand::Enter, sel);
        return true;
    }

    if ui.input_mut(|i| i.consume_key(Modifiers::SHIFT, Key::Tab)) {
        state.apply_command(EditorCommand::Indent { outdent: true }, sel);
        return true;
    }
    if ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Tab)) {
        state.apply_command(EditorCommand::Indent { outdent: false }, sel);
        return true;
    }

    false
}

fn paint_checkbox(painter: &egui::Painter, palette: &Palette, cb: &CheckboxGeom, hovered: bool) {
    let r = cb.rect;
    let (fill, stroke, check_color) = if cb.checked {
        (
            palette.accent,
            Stroke::new(1.0, palette.accent),
            if palette.dark {
                palette.bg
            } else {
                Color32::WHITE
            },
        )
    } else {
        (
            if hovered {
                palette.accent_soft
            } else {
                palette.code_bg
            },
            Stroke::new(
                if hovered { 1.6 } else { 1.3 },
                if hovered {
                    palette.accent
                } else {
                    palette.text_muted
                },
            ),
            palette.accent,
        )
    };
    painter.rect(
        r,
        egui::CornerRadius::same(4),
        fill,
        stroke,
        StrokeKind::Inside,
    );
    if cb.checked {
        let pts = [
            pos2(r.left() + r.width() * 0.20, r.top() + r.height() * 0.52),
            pos2(r.left() + r.width() * 0.42, r.top() + r.height() * 0.74),
            pos2(r.left() + r.width() * 0.80, r.top() + r.height() * 0.28),
        ];
        painter.add(egui::Shape::line(
            pts.to_vec(),
            Stroke::new(2.2, check_color),
        ));
    }
}

fn handle_rects(rect: Rect) -> [Rect; 4] {
    let s = 9.0;
    let half = s / 2.0;
    let pts = [
        rect.left_top(),
        rect.right_top(),
        rect.left_bottom(),
        rect.right_bottom(),
    ];
    pts.map(|p| Rect::from_center_size(p, vec2(s, s)).expand(half * 0.4))
}

#[allow(clippy::too_many_arguments)]
fn paint_image_overlay(
    ui: &mut Ui,
    painter: &egui::Painter,
    palette: &Palette,
    img: &ImageGeom,
    selected: bool,
    textures: &mut ImageTextures,
    repo: &Repository,
    sel_bytes: (usize, usize),
    state: &mut EditorState,
    overlay_clicked: &mut bool,
    events: &mut EditorEvents,
) {
    let _ = &events;
    let _ = sel_bytes;
    let _ = state;
    let _ = overlay_clicked;
    if textures.ensure_loaded(ui.ctx(), repo, &img.attachment_id) {
        if let Some(tex) = textures.handles.get(&img.attachment_id) {
            painter.image(
                tex.id(),
                img.rect,
                Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                Color32::WHITE,
            );
        }
    } else {
        painter.rect(
            img.rect,
            egui::CornerRadius::same(8),
            palette.code_bg,
            Stroke::new(1.0, palette.border),
            StrokeKind::Inside,
        );
        painter.text(
            img.rect.center(),
            egui::Align2::CENTER_CENTER,
            "Gambar tidak tersedia",
            FontId::new(12.0, FontFamily::Proportional),
            palette.text_muted,
        );
    }
    if selected {
        painter.rect_stroke(
            img.rect.expand(1.5),
            egui::CornerRadius::same(4),
            Stroke::new(2.0, palette.accent),
            StrokeKind::Outside,
        );
        for hr in handle_rects(img.rect) {
            painter.rect(
                hr,
                egui::CornerRadius::same(3),
                palette.card,
                Stroke::new(1.8, palette.accent),
                StrokeKind::Inside,
            );
        }
    }
}

/// Render the editor widget in the current `Ui` (typically inside a ScrollArea).
pub fn show_editor(
    ui: &mut Ui,
    state: &mut EditorState,
    palette: &Palette,
    font_size: f32,
    textures: &mut ImageTextures,
    repo: &Repository,
) -> EditorEvents {
    let ctx = ui.ctx().clone();
    let editor_id = egui::Id::unique(EDITOR_ID);
    let mut events = EditorEvents::default();

    let has_focus = ctx.memory(|m| m.has_focus(editor_id));
    if has_focus {
        handle_shortcuts(ui, state);
    }

    // Apply a pending cursor (after a command or undo/redo).
    if let Some(pending) = state.pending_cursor.take() {
        set_text_edit_cursor(&ctx, pending, &state.buffer);
    }
    let sel_before_show = current_selection_bytes(&ctx, state);

    // Determine active line from the current cursor.
    let active_byte = {
        let te = TextEditState::load(&ctx, editor_id);
        te.and_then(|s| s.cursor.char_range())
            .map(|r| {
                let chars = r.as_sorted_char_range();
                char_to_byte(&state.buffer, chars.start.0)
            })
            .unwrap_or(0)
    };
    let mut layout_source = state.buffer.clone();
    let mut doc = parse_document(&layout_source);
    let active_line = line_index_at(&doc, active_byte.min(layout_source.len()));
    state.active_line = active_line;

    let mut cache = state.layout_cache.take();
    let scroll_id = egui::Id::unique(("editor-scroll", state.note_id.clone()));

    let mut new_sel_bytes = current_selection_bytes(&ctx, state);
    let mut click_pos: Option<egui::Pos2> = None;
    let mut overlay_clicked = false;

    ScrollArea::vertical()
        .id_salt(scroll_id)
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let editor_width = ui.available_width();
            let output = {
                let mut layouter =
                    |ui: &Ui, buf: &dyn egui::TextBuffer, wrap_width: f32| -> Arc<egui::Galley> {
                        let text = buf.as_str();
                        let key = LayoutKey {
                            content_hash: content_hash(text),
                            active_line,
                            wrap_width: wrap_width.round().max(0.0) as u32,
                            font_size_milli: (font_size * 1000.0).round() as u32,
                            dark: palette.dark,
                        };
                        if let Some(cached) = &cache {
                            if cached.key == key {
                                return cached.galley.clone();
                            }
                        }
                        // `text` is the live buffer supplied by TextEdit and may already
                        // include this frame's keystroke (e.g. Backspace), while `doc`
                        // was parsed before it. Re-parse to keep byte ranges in bounds.
                        let current_doc = parse_document(text);
                        let job = build_layout_job(
                            text,
                            &current_doc,
                            active_line,
                            font_size,
                            palette,
                            wrap_width,
                        );
                        let galley = ui.ctx().fonts_mut(|f| f.layout_job(job));
                        cache = Some(LayoutCache {
                            key,
                            galley: galley.clone(),
                        });
                        galley
                    };
                TextEdit::multiline(&mut state.buffer)
                    .id(editor_id)
                    .frame(egui::Frame::NONE)
                    .desired_width(f32::INFINITY)
                    .desired_rows(22)
                    .lock_focus(true)
                    .font(FontId::new(font_size, FontFamily::Proportional))
                    .text_color(palette.text)
                    .margin(egui::Margin::symmetric(2, 4))
                    .layouter(&mut layouter)
                    .show(ui)
            };

            // TextEdit may have edited the buffer during `show`. Refresh the
            // parsed document so geometry is built against the final text.
            if state.buffer != layout_source {
                layout_source = state.buffer.clone();
                doc = parse_document(&layout_source);
            }

            let galley = output.galley.clone();
            let response = output.response.response.clone();
            let cursor_range = output.cursor_range;
            if let Some(range) = cursor_range {
                let chars = range.as_sorted_char_range();
                let bytes = char_selection_to_bytes(&state.buffer, chars.start.0, chars.end.0);
                new_sel_bytes = (bytes.start, bytes.end);
            }

            let geo = collect_geometry(
                &galley,
                output.galley_pos,
                &doc,
                &layout_source,
                active_line,
                editor_width,
            );
            state.last_geometry = geo.clone();

            let clip = output.text_clip_rect.intersect(ui.clip_rect());
            let painter = ui.painter().with_clip_rect(clip);

            // Non-interactive decorations.
            for rule in &geo.rules {
                painter.rect_filled(*rule, 0.0, palette.border);
            }
            for quote in &geo.quotes {
                painter.rect_filled(*quote, egui::CornerRadius::same(2), palette.accent);
            }

            // Checkboxes: resolve interaction first so hover can be reflected.
            for cb in &geo.checkboxes {
                let resp = ui.interact(
                    cb.rect.expand(3.0),
                    ui.scope_id()
                        .with(("checkbox", cb.checkbox_byte, cb.rect.min.y as i32)),
                    Sense::click(),
                );
                paint_checkbox(&painter, palette, cb, resp.hovered());
                if resp.hovered() {
                    ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                if resp.clicked() {
                    state.apply_command(
                        EditorCommand::ToggleCheckbox {
                            checkbox_byte: cb.checkbox_byte,
                        },
                        new_sel_bytes,
                    );
                    overlay_clicked = true;
                }
            }

            // Images: interactions for selection and resize handles.
            let selected_range = state.selected_image.clone();
            for img in &geo.images {
                let is_selected = selected_range
                    .as_ref()
                    .map(|r| r.start >= img.range.start && r.start <= img.range.end)
                    .unwrap_or(false);
                let img_id =
                    ui.scope_id()
                        .with(("image", img.attachment_id.clone(), img.range.start));
                let img_resp = ui.interact(img.rect, img_id, Sense::click_and_drag());
                if img_resp.clicked() || img_resp.drag_started() {
                    state.selected_image = Some(img.range.clone());
                    overlay_clicked = true;
                }

                paint_image_overlay(
                    ui,
                    &painter,
                    palette,
                    img,
                    is_selected,
                    textures,
                    repo,
                    new_sel_bytes,
                    state,
                    &mut overlay_clicked,
                    &mut events,
                );

                if is_selected {
                    let current_range = state
                        .selected_image
                        .clone()
                        .unwrap_or_else(|| img.range.clone());
                    let handles = handle_rects(img.rect);
                    for (corner, hr) in handles.iter().enumerate() {
                        let h_id = ui.scope_id().with((
                            "image-handle",
                            img.attachment_id.clone(),
                            corner,
                            img.range.start,
                        ));
                        let h_resp = ui.interact(*hr, h_id, Sense::drag());
                        if h_resp.drag_started() {
                            state.push_undo_snapshot(new_sel_bytes);
                            state.drag = Some(ImageDrag {
                                attachment_id: img.attachment_id.clone(),
                                corner,
                                aspect: (img.width / img.height.max(1.0)).max(0.01),
                                start_width: img.width,
                                start_height: img.height,
                                pushed: true,
                            });
                        }
                        if h_resp.dragged() {
                            if state.drag.is_none() {
                                state.push_undo_snapshot(new_sel_bytes);
                                state.drag = Some(ImageDrag {
                                    attachment_id: img.attachment_id.clone(),
                                    corner,
                                    aspect: (img.width / img.height.max(1.0)).max(0.01),
                                    start_width: img.width,
                                    start_height: img.height,
                                    pushed: true,
                                });
                            }
                            let delta = h_resp.drag_delta();
                            let (sx, sy) = match corner {
                                0 => (-1.0, -1.0),
                                1 => (1.0, -1.0),
                                2 => (-1.0, 1.0),
                                _ => (1.0, 1.0),
                            };
                            let shift = ui.input(|i| i.modifiers.shift);
                            let parse_range = state
                                .selected_image
                                .clone()
                                .unwrap_or_else(|| current_range.clone());
                            if let Some(token) = parse_image_at(&state.buffer, parse_range.start) {
                                let aspect = token.width / token.height.max(1.0);
                                let max_w = editor_width.max(64.0);
                                let mut new_w = (token.width + delta.x * sx).clamp(32.0, max_w);
                                let mut new_h;
                                if shift {
                                    new_h = (token.height + delta.y * sy).clamp(32.0, max_w);
                                } else {
                                    new_h = new_w / aspect;
                                    if new_h < 32.0 {
                                        new_h = 32.0;
                                        new_w = (new_h * aspect).clamp(32.0, max_w);
                                    }
                                    if new_h > max_w {
                                        new_h = max_w;
                                        new_w = (new_h * aspect).clamp(32.0, max_w);
                                    }
                                }
                                new_w = new_w.round();
                                new_h = new_h.round();
                                if (new_w - token.width).abs() >= 1.0
                                    || (new_h - token.height).abs() >= 1.0
                                {
                                    if let Some(updated_range) =
                                        state.resize_image_live(parse_range.clone(), new_w, new_h)
                                    {
                                        state.selected_image = Some(updated_range);
                                        overlay_clicked = true;
                                    }
                                }
                            }
                        }
                        if h_resp.drag_stopped() {
                            state.finish_drag(new_sel_bytes);
                            overlay_clicked = true;
                        }
                    }

                    // Visible delete affordance at the top-center of the image.
                    let del_rect = Rect::from_center_size(
                        pos2(img.rect.center().x, img.rect.top() + 11.0),
                        vec2(20.0, 20.0),
                    );
                    let del_id = ui.scope_id().with((
                        "image-delete",
                        img.attachment_id.clone(),
                        img.range.start,
                    ));
                    let del_resp = ui.interact(del_rect, del_id, Sense::click());
                    ui.painter().rect_filled(
                        del_rect,
                        egui::CornerRadius::same(10),
                        Color32::from_black_alpha(190),
                    );
                    ui.painter().text(
                        del_rect.center(),
                        egui::Align2::CENTER_CENTER,
                        "×",
                        FontId::new(16.0, FontFamily::Proportional),
                        if del_resp.hovered() {
                            Color32::from_rgb(255, 160, 160)
                        } else {
                            Color32::WHITE
                        },
                    );
                    if del_resp.clicked() {
                        state.apply_command(
                            EditorCommand::DeleteImage {
                                range: current_range.clone(),
                            },
                            new_sel_bytes,
                        );
                        state.selected_image = None;
                        overlay_clicked = true;
                        break;
                    }
                }
            }

            if response.clicked() && !overlay_clicked {
                state.selected_image = None;
                click_pos = response.interact_pointer_pos();
            }
            let _ = cursor_range;
        });

    // Clicking a checkbox/image overlay takes the pointer from the TextEdit,
    // which drops its focus. Restore focus so keyboard actions (especially
    // Delete/Backspace for a selected image) keep working.
    if overlay_clicked {
        focus_editor(&ctx);
    }

    state.layout_cache = cache;

    // Record typed changes for undo grouping.
    state.record_typing(std::time::Instant::now(), new_sel_bytes);

    // Detect clicks on links, wiki links, and tags from the updated caret position.
    if click_pos.is_some() {
        let byte = {
            let te = TextEditState::load(&ctx, editor_id);
            te.and_then(|s| s.cursor.char_range())
                .map(|r| {
                    let chars = r.as_sorted_char_range();
                    char_to_byte(&state.buffer, chars.start.0)
                })
                .unwrap_or(0)
        };
        if let Some(target) = click_target_at(&state.buffer, byte) {
            match target {
                ClickTarget::Url(url) => events.open_url = Some(url),
                ClickTarget::Wiki(w) => events.open_wiki = Some(w),
                ClickTarget::Tag(t) => events.open_tag = Some(t),
            }
            // Opening a link must not move the editing caret into the link text.
            set_text_edit_cursor(&ctx, sel_before_show, &state.buffer);
            state.pending_cursor = Some(sel_before_show);
        }
    }

    // Keep last geometry in sync for next-frame hit tests.
    events
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn click_target_resolves_links_wikilinks_and_tags() {
        let src = "Lihat [situs](https://example.com) dan [[Catatan]] serta #penting";
        let link_byte = src.find("situs").unwrap() + 1;
        assert_eq!(
            click_target_at(src, link_byte),
            Some(ClickTarget::Url("https://example.com".to_string()))
        );
        let wiki_byte = src.find("Catatan").unwrap() + 2;
        assert_eq!(
            click_target_at(src, wiki_byte),
            Some(ClickTarget::Wiki("Catatan".to_string()))
        );
        let tag_byte = src.find("#penting").unwrap() + 2;
        assert_eq!(
            click_target_at(src, tag_byte),
            Some(ClickTarget::Tag("penting".to_string()))
        );
        let plain_byte = src.find("Lihat").unwrap();
        assert_eq!(click_target_at(src, plain_byte), None);
    }
}
