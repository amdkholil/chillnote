//! Live-preview layout: build an egui LayoutJob with styled runs and compute
//! overlay geometry (checkboxes, inline images, rules, quote bars).

use std::ops::Range;

use egui::epaint::text::{LayoutJob, LayoutSection};
use egui::text::{ByteIndex, CCursor};
use egui::{pos2, vec2, Color32, FontFamily, FontId, Galley, Pos2, Rect, Stroke, TextFormat};

use super::commands::{byte_to_char, char_to_byte};
use crate::domain::markdown::{parse_document, BlockKind, ParsedDocument, RunKind};
use crate::theme::{format_mark, Palette};

#[derive(Clone, Debug)]
pub struct CheckboxGeom {
    pub rect: Rect,
    pub checkbox_byte: usize,
    pub checked: bool,
    /// Center of the actual text glyphs, used to verify alignment.
    pub text_center_y: f32,
}

#[derive(Clone, Debug)]
pub struct ImageGeom {
    pub rect: Rect,
    pub range: Range<usize>,
    pub attachment_id: String,
    pub alt: String,
    pub width: f32,
    pub height: f32,
}

#[derive(Clone, Debug, Default)]
pub struct EditorGeometry {
    pub checkboxes: Vec<CheckboxGeom>,
    pub images: Vec<ImageGeom>,
    pub rules: Vec<Rect>,
    pub quotes: Vec<Rect>,
}

fn hidden_format() -> TextFormat {
    TextFormat {
        font_id: FontId::new(1.0, FontFamily::Proportional),
        color: Color32::TRANSPARENT,
        ..Default::default()
    }
}

fn base_format(font_size: f32, palette: &Palette, block: &BlockKind) -> TextFormat {
    match block {
        BlockKind::Heading(level) => {
            let scale = match level {
                1 => 1.7,
                2 => 1.42,
                3 => 1.2,
                _ => 1.08,
            };
            TextFormat {
                font_id: FontId::new(font_size * scale, FontFamily::Proportional),
                color: palette.text_strong,
                line_height: Some(font_size * scale * 1.45),
                ..Default::default()
            }
        }
        BlockKind::Code | BlockKind::CodeFence => TextFormat {
            font_id: FontId::new(font_size * 0.92, FontFamily::Monospace),
            color: palette.code_text,
            background: palette.code_bg,
            ..Default::default()
        },
        BlockKind::Quote => TextFormat {
            font_id: FontId::new(font_size, FontFamily::Proportional),
            color: palette.text_muted,
            italics: true,
            ..Default::default()
        },
        _ => TextFormat::simple(
            FontId::new(font_size, FontFamily::Proportional),
            palette.text,
        ),
    }
}

/// Build a LayoutJob whose `.text` equals `source` exactly.
pub fn build_layout_job(
    source: &str,
    doc: &ParsedDocument,
    active_line: usize,
    font_size: f32,
    palette: &Palette,
    wrap_width: f32,
) -> LayoutJob {
    let mut job = LayoutJob::default();
    job.wrap.max_width = wrap_width;
    job.break_on_newline = true;
    let mut cursor = 0usize;

    for (li, line) in doc.lines.iter().enumerate() {
        let active = li == active_line;
        let base = base_format(font_size, palette, &line.block);

        // Cover any bytes before the first run.
        if line.line_start > cursor {
            job.append(
                &source[cursor..line.line_start],
                0.0,
                TextFormat::simple(
                    FontId::new(font_size, FontFamily::Proportional),
                    palette.text,
                ),
            );
            cursor = line.line_start;
        }

        let is_task = matches!(line.block, BlockKind::Task { .. });
        let task_checked = matches!(line.block, BlockKind::Task { checked: true });
        let prefix_range = line.prefix_range.clone();

        for run in &line.runs {
            if run.range.start > cursor {
                append_section(&mut job, source, cursor..run.range.start, base.clone());
            }
            let run_start = run.range.start.max(cursor);
            let run_end = run.range.end.max(run_start);
            if run_end > run_start {
                let text = &source[run_start..run_end];
                let n_chars = text.chars().count().max(1) as f32;

                let fmt = match &run.kind {
                    RunKind::Image { width, height, .. } => {
                        let mut f = hidden_format();
                        f.line_height = Some(*height);
                        f.extra_letter_spacing = (*width / n_chars - 0.4).max(0.0);
                        f
                    }
                    RunKind::Marker => {
                        let in_prefix = prefix_range
                            .as_ref()
                            .map(|p| run.range.start < p.end && run.range.end > p.start)
                            .unwrap_or(false);
                        let in_task_prefix = is_task && in_prefix;
                        if in_task_prefix {
                            // Hide the task prefix and reserve 26px for the checkbox slot.
                            let mut f = hidden_format();
                            let extra = (26.0 / n_chars - 0.35).max(0.0);
                            f.extra_letter_spacing = extra;
                            f.line_height = Some(font_size * 1.65);
                            f
                        } else if active
                            || (in_prefix
                                && matches!(line.block, BlockKind::Numbered | BlockKind::Bullet))
                        {
                            // List numbers/bullets stay visible on inactive lines
                            // so the sequence reads naturally without moving the caret.
                            let mut f = TextFormat {
                                font_id: FontId::new(font_size * 0.9, FontFamily::Proportional),
                                color: palette.marker,
                                ..Default::default()
                            };
                            if matches!(line.block, BlockKind::CodeFence) {
                                f.font_id = FontId::new(font_size * 0.92, FontFamily::Monospace);
                                f.background = palette.code_bg;
                            }
                            f
                        } else if matches!(line.block, BlockKind::CodeFence) {
                            let mut f = hidden_format();
                            f.line_height = Some(2.0);
                            f
                        } else if matches!(line.block, BlockKind::HorizontalRule) {
                            let mut f = hidden_format();
                            f.line_height = Some(font_size * 1.2);
                            f
                        } else {
                            let mut f = hidden_format();
                            let slot = match line.block {
                                BlockKind::Bullet => 16.0,
                                BlockKind::Numbered => 22.0,
                                BlockKind::Quote => 12.0,
                                _ => 0.0,
                            };
                            if slot > 0.0 {
                                f.extra_letter_spacing = (slot / n_chars - 0.35).max(0.0);
                                f.line_height = Some(font_size * 1.6);
                            }
                            f
                        }
                    }
                    _ => {
                        let mut f = base.clone();
                        f = format_mark(
                            palette,
                            f,
                            run.marks,
                            matches!(run.kind, RunKind::Link(_)),
                        );
                        if task_checked {
                            // Completed checklist items read as "done" at a glance.
                            f.strikethrough = Stroke::new(1.2, palette.text_muted);
                            f.color = palette.text_muted;
                        }
                        match &run.kind {
                            RunKind::WikiLink(_) => {
                                f.color = palette.accent;
                                f.underline = Stroke::new(1.2, palette.accent);
                            }
                            RunKind::Tag(_) => {
                                f.color = palette.gold;
                                f.background = palette.gold_soft;
                                f.background_corner_radius = egui::CornerRadius::same(4);
                                f.background_margin = egui::Margin::symmetric(3, 1);
                            }
                            RunKind::Code => {
                                f.font_id = FontId::new(f.font_id.size, FontFamily::Monospace);
                                f.color = palette.code_text;
                                f.background = palette.code_bg;
                                f.background_corner_radius = egui::CornerRadius::same(3);
                                f.background_margin = egui::Margin::symmetric(3, 1);
                            }
                            _ => {}
                        }
                        f
                    }
                };
                append_section(&mut job, source, run_start..run_end, fmt);
            }
            cursor = run_end;
        }

        if cursor < line.line_end {
            append_section(&mut job, source, cursor..line.line_end, base.clone());
            cursor = line.line_end;
        }

        if line.line_end < source.len() && source.as_bytes()[line.line_end] == b'\n' {
            let newline_fmt = match &line.block {
                BlockKind::CodeFence if !active => {
                    let mut f = hidden_format();
                    f.line_height = Some(2.0);
                    f
                }
                _ => TextFormat {
                    font_id: FontId::new(font_size, FontFamily::Proportional),
                    color: palette.text,
                    ..Default::default()
                },
            };
            append_section(
                &mut job,
                source,
                line.line_end..line.line_end + 1,
                newline_fmt,
            );
            cursor = line.line_end + 1;
        }
    }

    if cursor < source.len() {
        append_section(
            &mut job,
            source,
            cursor..source.len(),
            TextFormat::simple(
                FontId::new(font_size, FontFamily::Proportional),
                palette.text,
            ),
        );
    }

    if job.text.is_empty() {
        // Keep a valid empty section so fonts can lay out an empty buffer.
        job.text = String::new();
        job.sections.push(LayoutSection::new(
            ByteIndex(0)..ByteIndex(0),
            TextFormat::simple(
                FontId::new(font_size, FontFamily::Proportional),
                palette.text,
            ),
        ));
    }
    job
}

fn append_section(job: &mut LayoutJob, source: &str, range: Range<usize>, format: TextFormat) {
    if range.is_empty() {
        return;
    }
    // LayoutJob::append takes &str and leading_space = 0.
    let start = job.text.len();
    job.text.push_str(&source[range]);
    let end = job.text.len();
    if let Some(last) = job.sections.last_mut() {
        if last.format == format {
            last.byte_range.end = ByteIndex(end);
            return;
        }
    }
    job.sections
        .push(LayoutSection::new(ByteIndex(start)..ByteIndex(end), format));
}

/// Vertical center of the actual glyph at `char_idx`, in screen coordinates.
///
/// `Galley::pos_from_cursor` returns a row rect whose height comes from the
/// tallest section in the row. For task lines the hidden prefix is taller than
/// the text, so the row center sits above the visible glyphs. Walking glyphs
/// gives us the real text center.
fn glyph_center_y(galley: &Galley, galley_pos: Pos2, char_idx: usize, fallback: f32) -> f32 {
    let mut idx = 0usize;
    for row in &galley.rows {
        for glyph in &row.row.glyphs {
            if idx == char_idx {
                let baseline = row.pos.y + glyph.pos.y;
                return galley_pos.y + baseline - glyph.font_ascent + glyph.font_height / 2.0;
            }
            idx += 1;
        }
    }
    fallback
}

pub fn collect_geometry(
    galley: &Galley,
    galley_pos: Pos2,
    doc: &ParsedDocument,
    source: &str,
    active_line: usize,
    editor_width: f32,
) -> EditorGeometry {
    let mut geo = EditorGeometry::default();
    let cursor_rect = |char_idx: usize| -> Rect {
        galley
            .pos_from_cursor(CCursor::new(char_idx))
            .translate(galley_pos.to_vec2())
    };

    for (li, line) in doc.lines.iter().enumerate() {
        let active = li == active_line;
        if let BlockKind::Task { checked } = line.block {
            if let (Some(cb), Some(prefix)) = (&line.checkbox_range, &line.prefix_range) {
                let c0 = byte_to_char(source, prefix.start);
                let c1 = byte_to_char(source, line.content_range.start.max(cb.end));
                let r0 = cursor_rect(c0);
                // The hidden task prefix uses a taller line_height than the
                // text, so its cursor rect would shift the checkbox upward.
                // Align purely to the text cursor instead.
                let r1 = cursor_rect(c1);
                let row_h = r1.height().max(16.0);
                let size = 14.0_f32.min(row_h - 2.0).max(12.0);
                // Position the checkbox near the left edge of the prefix slot.
                let left = r0.min.x + 3.0;
                let text_y = glyph_center_y(galley, galley_pos, c1, r1.center().y);
                let center = pos2(left + size / 2.0, text_y);
                geo.checkboxes.push(CheckboxGeom {
                    rect: Rect::from_center_size(center, vec2(size, size)),
                    checkbox_byte: cb.start + 1,
                    checked,
                    text_center_y: text_y,
                });
            }
        }

        for run in &line.runs {
            if let RunKind::Image {
                id,
                width,
                height,
                alt,
            } = &run.kind
            {
                let c0 = byte_to_char(source, run.range.start);
                let r0 = cursor_rect(c0);
                // The glyph slot reserves width and line_height = height.
                let row_h = r0.height().max(*height);
                let rect = Rect::from_min_size(r0.min, vec2(*width, row_h.min(*height).max(1.0)));
                geo.images.push(ImageGeom {
                    rect,
                    range: run.range.clone(),
                    attachment_id: id.clone(),
                    alt: alt.clone(),
                    width: *width,
                    height: *height,
                });
            }
        }

        if matches!(line.block, BlockKind::HorizontalRule) && !active {
            let c = byte_to_char(source, line.line_start);
            let r = cursor_rect(c);
            let _ = char_to_byte(source, c);
            geo.rules.push(Rect::from_min_size(
                pos2(galley_pos.x, r.center().y - 0.75),
                vec2(editor_width.max(32.0), 1.5),
            ));
        }
        if matches!(line.block, BlockKind::Quote) && !active {
            let c = byte_to_char(source, line.line_start);
            let r = cursor_rect(c);
            let _ = char_to_byte(source, c);
            geo.quotes.push(Rect::from_min_size(
                pos2(galley_pos.x - 2.0, r.min.y + 1.0),
                vec2(3.0, (r.height() - 2.0).max(4.0)),
            ));
        }
    }
    geo
}

/// Marks active at the caret or across the current byte selection.
pub fn marks_at_selection(source: &str, selection: Range<usize>) -> crate::domain::markdown::Marks {
    let doc = parse_document(source);
    let start = selection.start.min(selection.end).min(source.len());
    let end = selection.end.max(selection.start).min(source.len());
    let mut marks = crate::domain::markdown::Marks::default();

    for line in &doc.lines {
        if line.line_end < start || line.line_start > end {
            continue;
        }
        for run in &line.runs {
            let hit = if start == end {
                (run.range.start <= start && start < run.range.end)
                    || (run.range.end == start
                        && start > run.range.start
                        && !line.runs.iter().any(|r| r.range.start == start))
            } else {
                run.range.start < end && run.range.end > start
            };
            if hit {
                marks.bold |= run.marks.bold;
                marks.italic |= run.marks.italic;
                marks.underline |= run.marks.underline;
                marks.strikethrough |= run.marks.strikethrough;
                marks.code |= run.marks.code;
            }
        }
    }
    marks
}

/// Convert a byte selection to char range clamped to the buffer.
pub fn byte_selection_to_chars(source: &str, sel: &Range<usize>) -> (usize, usize) {
    let start = byte_to_char(source, sel.start.min(sel.end));
    let end = byte_to_char(source, sel.end.max(sel.start));
    (start, end)
}

/// Convert a char selection to byte range clamped to the buffer.
pub fn char_selection_to_bytes(source: &str, start: usize, end: usize) -> Range<usize> {
    let (a, b) = if start <= end {
        (start, end)
    } else {
        (end, start)
    };
    let a = char_to_byte(source, a);
    let b = char_to_byte(source, b).max(a);
    a..b
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::markdown::parse_document;
    use crate::domain::ThemeMode;
    use crate::theme::palette;

    #[test]
    fn layout_job_text_matches_source_and_has_contiguous_sections() {
        let src = "# Judul\n\n**tebal** *miring*\n\n- [ ] tugas\n\n![foto](attachment:id1?w=120&h=60) akhir\n\n> kutipan\n\n---\n\n```rust\nfn x() {}\n```\n";
        let doc = parse_document(src);
        let p = palette(ThemeMode::Dark);
        let job = build_layout_job(src, &doc, 2, 15.0, &p, 600.0);
        assert_eq!(job.text, src);
        let mut cursor = 0usize;
        for section in &job.sections {
            assert_eq!(
                section.byte_range.start.0, cursor,
                "gap/overlap before {:?}",
                section.byte_range
            );
            assert!(section.byte_range.end.0 >= section.byte_range.start.0);
            cursor = section.byte_range.end.0;
        }
        assert_eq!(cursor, src.len());
    }

    #[test]
    fn inactive_markers_are_hidden_and_active_markers_visible() {
        let src = "**tebal**";
        let doc = parse_document(src);
        let p = palette(ThemeMode::Dark);
        let inactive = build_layout_job(src, &doc, 1, 15.0, &p, 600.0);
        let active = build_layout_job(src, &doc, 0, 15.0, &p, 600.0);
        // Inactive: first marker section is hidden (tiny transparent font).
        let first_inactive = &inactive.sections[0].format;
        assert_eq!(first_inactive.color, Color32::TRANSPARENT);
        assert!(first_inactive.font_id.size <= 1.0);
        // Active: marker section is visible with the muted marker color.
        let first_active = &active.sections[0].format;
        assert_eq!(first_active.color, p.marker);
    }

    #[test]
    fn numbered_and_bullet_prefixes_stay_visible_on_inactive_lines() {
        let src = "1. pertama\n2. kedua\n3. ketiga\n\n**tebal**";
        let doc = parse_document(src);
        let p = palette(ThemeMode::Dark);
        // Caret on line 2: lines 1 and 3 are inactive.
        let job = build_layout_job(src, &doc, 1, 15.0, &p, 600.0);
        for prefix in ["1. ", "2. ", "3. "] {
            let start = src.find(prefix).unwrap();
            let section = job
                .sections
                .iter()
                .find(|s| s.byte_range.start.0 == start)
                .expect("marker section should exist");
            assert_eq!(
                section.format.color, p.marker,
                "prefix {prefix:?} should be visible even when inactive"
            );
            assert!(section.format.font_id.size > 1.0);
        }
        // Inline markers on other inactive lines remain hidden.
        let bold_start = src.find("**").unwrap();
        let bold_section = job
            .sections
            .iter()
            .find(|s| s.byte_range.start.0 == bold_start)
            .unwrap();
        assert_eq!(bold_section.format.color, Color32::TRANSPARENT);
    }

    #[test]
    fn active_marks_follow_caret_and_selection() {
        let src = "biasa **tebal** dan *miring* `kode`";
        let bold_pos = src.find("tebal").unwrap() + 1;
        let m = marks_at_selection(src, bold_pos..bold_pos);
        assert!(m.bold && !m.italic);
        let italic_pos = src.find("miring").unwrap() + 1;
        let m = marks_at_selection(src, italic_pos..italic_pos);
        assert!(m.italic && !m.bold);
        let code_pos = src.find("kode").unwrap() + 1;
        let m = marks_at_selection(src, code_pos..code_pos);
        assert!(m.code);
        let plain_pos = src.find("biasa").unwrap() + 1;
        let m = marks_at_selection(src, plain_pos..plain_pos);
        assert!(!m.bold && !m.italic && !m.code);
        let sel_start = src.find("tebal").unwrap();
        let sel_end = src.find("miring").unwrap() + 2;
        let m = marks_at_selection(src, sel_start..sel_end);
        assert!(m.bold && m.italic);
    }
}
