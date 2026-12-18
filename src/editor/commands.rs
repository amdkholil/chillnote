//! Pure text-editing commands for the live-preview editor.

use std::ops::Range;

use crate::domain::markdown::{image_token, parse_document, parse_image_at, BlockKind};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MarkKind {
    Bold,
    Italic,
    Underline,
    Strike,
    Code,
}

impl MarkKind {
    pub fn delimiters(self) -> (&'static str, &'static str) {
        match self {
            MarkKind::Bold => ("**", "**"),
            MarkKind::Italic => ("*", "*"),
            MarkKind::Underline => ("<u>", "</u>"),
            MarkKind::Strike => ("~~", "~~"),
            MarkKind::Code => ("`", "`"),
        }
    }
}

pub fn char_to_byte(source: &str, char_index: usize) -> usize {
    source
        .char_indices()
        .nth(char_index)
        .map(|(idx, _)| idx)
        .unwrap_or(source.len())
}

pub fn byte_to_char(source: &str, byte_index: usize) -> usize {
    let byte_index = byte_index.min(source.len());
    source[..byte_index].chars().count()
}

pub fn clamp_to_char_boundary(source: &str, byte_index: usize) -> usize {
    let mut idx = byte_index.min(source.len());
    while idx > 0 && !source.is_char_boundary(idx) {
        idx -= 1;
    }
    idx
}

fn normalize_selection(source: &str, selection: Range<usize>) -> Range<usize> {
    let start = clamp_to_char_boundary(source, selection.start.min(selection.end));
    let end = clamp_to_char_boundary(source, selection.end.max(selection.start));
    let (start, end) = if start <= end {
        (start, end)
    } else {
        (end, start)
    };
    start..end
}

/// Toggle an inline mark around the selection (or insert an empty pair at the caret).
pub fn toggle_mark(
    source: &str,
    selection: Range<usize>,
    mark: MarkKind,
) -> (String, Range<usize>) {
    let (open, close) = mark.delimiters();
    let sel = normalize_selection(source, selection);
    let prefix = &source[..sel.start];
    let selected = &source[sel.clone()];
    let suffix = &source[sel.end..];

    if sel.is_empty() {
        let caret = sel.start;
        if prefix.ends_with(open) && suffix.starts_with(close) {
            let new_start = caret - open.len();
            let mut out = String::with_capacity(source.len());
            out.push_str(&source[..new_start]);
            out.push_str(&source[caret + close.len()..]);
            return (out, new_start..new_start);
        }
        let mut out = String::with_capacity(source.len() + open.len() + close.len());
        out.push_str(prefix);
        out.push_str(open);
        out.push_str(close);
        out.push_str(suffix);
        let caret = caret + open.len();
        return (out, caret..caret);
    }

    if prefix.ends_with(open) && suffix.starts_with(close) {
        let new_start = sel.start - open.len();
        let new_end = sel.end - open.len();
        let mut out = String::with_capacity(source.len() - open.len() - close.len());
        out.push_str(&source[..new_start]);
        out.push_str(selected);
        out.push_str(&source[sel.end + close.len()..]);
        return (out, new_start..new_end);
    }

    if selected.len() >= open.len() + close.len()
        && selected.starts_with(open)
        && selected.ends_with(close)
    {
        let inner = &selected[open.len()..selected.len() - close.len()];
        let new_start = sel.start;
        let new_end = sel.start + inner.len();
        let mut out = String::with_capacity(source.len() - open.len() - close.len());
        out.push_str(prefix);
        out.push_str(inner);
        out.push_str(suffix);
        return (out, new_start..new_end);
    }

    let new_start = sel.start + open.len();
    let new_end = new_start + selected.len();
    let mut out = String::with_capacity(source.len() + open.len() + close.len());
    out.push_str(prefix);
    out.push_str(open);
    out.push_str(selected);
    out.push_str(close);
    out.push_str(suffix);
    (out, new_start..new_end)
}

/// Toggle the checkbox marker byte at `checkbox_byte` (' ' <-> 'x').
pub fn toggle_checkbox(source: &str, checkbox_byte: usize) -> Result<String, String> {
    let mut bytes = source.as_bytes().to_vec();
    let Some(slot) = bytes.get_mut(checkbox_byte) else {
        return Err("posisi checkbox tidak valid".to_string());
    };
    match *slot {
        b' ' => *slot = b'x',
        b'x' | b'X' => *slot = b' ',
        _ => return Err("bukan checkbox".to_string()),
    }
    String::from_utf8(bytes).map_err(|e| e.to_string())
}

fn replace_range(source: &str, range: Range<usize>, replacement: &str) -> String {
    let mut out = String::with_capacity(source.len() + replacement.len());
    out.push_str(&source[..range.start]);
    out.push_str(replacement);
    out.push_str(&source[range.end..]);
    out
}

/// Handle Enter at the caret: continue lists/tasks/quotes, exit empty list items.
pub fn handle_enter(source: &str, selection: Range<usize>) -> (String, Range<usize>) {
    let sel = normalize_selection(source, selection);
    let caret = sel.start;
    let line_start = source[..caret].rfind('\n').map(|i| i + 1).unwrap_or(0);
    let doc = parse_document(source);
    let Some(line) = doc.lines.iter().find(|l| l.line_start == line_start) else {
        let out = replace_range(source, sel, "\n");
        return (out, (caret + 1)..(caret + 1));
    };

    let raw_line = &source[line.line_start..line.line_end];
    let leading_len = raw_line
        .char_indices()
        .find(|(_, c)| !c.is_whitespace())
        .map(|(i, _)| i)
        .unwrap_or(raw_line.len());
    let leading = &raw_line[..leading_len];

    match line.block {
        BlockKind::Bullet | BlockKind::Numbered | BlockKind::Task { .. } | BlockKind::Quote => {
            let content_empty = source[line.content_range.clone()].trim().is_empty();
            if content_empty {
                // Exit the list: remove the prefix from the current line.
                let prefix_start = line
                    .prefix_range
                    .as_ref()
                    .map(|r| r.start)
                    .unwrap_or(line.line_start + leading_len);
                let remove_end = line.content_range.start.max(prefix_start);
                let new_source = replace_range(source, prefix_start..remove_end, "");
                let new_caret = prefix_start.min(new_source.len());
                return (new_source, new_caret..new_caret);
            }
            let new_prefix = match line.block {
                BlockKind::Bullet => format!("{leading}- "),
                BlockKind::Task { .. } => format!("{leading}- [ ] "),
                BlockKind::Quote => format!("{leading}> "),
                BlockKind::Numbered => {
                    let digits: String = raw_line[leading_len..]
                        .chars()
                        .take_while(|c| c.is_ascii_digit())
                        .collect();
                    let n = digits.parse::<u32>().unwrap_or(0) + 1;
                    format!("{leading}{n}. ")
                }
                _ => leading.to_string(),
            };
            let insert = format!("\n{new_prefix}");
            let new_caret = sel.start + insert.len();
            let mut out = String::with_capacity(source.len() + insert.len());
            out.push_str(&source[..sel.start]);
            out.push_str(&insert);
            out.push_str(&source[sel.end..]);
            (out, new_caret..new_caret)
        }
        _ => {
            let new_caret = sel.start + 1;
            let mut out = String::with_capacity(source.len() + 1);
            out.push_str(&source[..sel.start]);
            out.push('\n');
            out.push_str(&source[sel.end..]);
            (out, new_caret..new_caret)
        }
    }
}

/// Indent (two spaces) or outdent (up to two spaces / one tab) every line touched by the selection.
pub fn indent_selection(
    source: &str,
    selection: Range<usize>,
    outdent: bool,
) -> (String, Range<usize>) {
    let sel = normalize_selection(source, selection);
    let line_starts: Vec<usize> = std::iter::once(0)
        .chain(source.match_indices('\n').map(|(i, _)| i + 1))
        .collect();

    let mut line_starts: Vec<usize> = line_starts
        .into_iter()
        .filter(|start| {
            let line_end = source[*start..]
                .find('\n')
                .map(|r| *start + r)
                .unwrap_or(source.len());
            let line_range_start = *start;
            let line_range_end = line_end;
            // A line is touched if it overlaps the selection, or for a collapsed
            // caret if the caret lies on that line.
            if sel.is_empty() {
                sel.start >= line_range_start && sel.start <= line_range_end
            } else {
                line_range_start <= sel.end.max(sel.start)
                    && line_range_end >= sel.start
                    && !(line_range_start == sel.end
                        && sel.start != sel.end
                        && line_range_start > 0
                        && line_range_end > sel.end)
            }
        })
        .collect();
    line_starts.sort_unstable();
    line_starts.dedup();

    let mut out = source.to_string();
    let mut new_start = sel.start as isize;
    let mut new_end = sel.end as isize;

    for &line_start in line_starts.iter().rev() {
        let line_end = out[line_start..]
            .find('\n')
            .map(|r| line_start + r)
            .unwrap_or(out.len());
        if out[line_start..line_end].trim().is_empty() && !sel.is_empty() {
            continue;
        }
        if outdent {
            let line = &out[line_start..line_end];
            let remove = if line.starts_with('\t') {
                1
            } else {
                line.chars().take(2).take_while(|c| *c == ' ').count()
            };
            if remove == 0 {
                continue;
            }
            out.replace_range(line_start..line_start + remove, "");
            let delta = -(remove as isize);
            if (line_start as isize) <= new_start {
                new_start += delta;
            }
            if (line_start as isize) <= new_end {
                new_end += delta;
            }
        } else {
            out.insert_str(line_start, "  ");
            let delta = 2isize;
            if (line_start as isize) <= new_start {
                new_start += delta;
            }
            if (line_start as isize) <= new_end {
                new_end += delta;
            }
        }
    }

    let start = (new_start.max(0) as usize).min(out.len());
    let end = (new_end.max(0) as usize).min(out.len());
    let start = clamp_to_char_boundary(&out, start);
    let end = clamp_to_char_boundary(&out, end.max(start));
    (out, start..end)
}

/// Remove a byte range (e.g. an image token) and return the new text + caret position.
pub fn remove_range(source: &str, range: Range<usize>) -> (String, usize) {
    let start = clamp_to_char_boundary(source, range.start.min(source.len()));
    let end = clamp_to_char_boundary(source, range.end.min(source.len()).max(start));
    let mut out = String::with_capacity(source.len() - (end - start));
    out.push_str(&source[..start]);
    out.push_str(&source[end..]);
    (out, start)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlockStyle {
    H1,
    H2,
    Bullet,
    Numbered,
    Task,
    Quote,
    Rule,
}

impl BlockStyle {
    fn prefix(self) -> &'static str {
        match self {
            BlockStyle::H1 => "# ",
            BlockStyle::H2 => "## ",
            BlockStyle::Bullet => "- ",
            BlockStyle::Numbered => "1. ",
            BlockStyle::Task => "- [ ] ",
            BlockStyle::Quote => "> ",
            BlockStyle::Rule => "",
        }
    }
}

fn is_block_prefix(prefix: &str) -> bool {
    let trimmed = prefix.trim_end();
    if trimmed.starts_with('#') && trimmed.chars().all(|c| c == '#') && !trimmed.is_empty() {
        return true;
    }
    if matches!(trimmed, "-" | "*" | "+" | ">" | "- [ ]" | "- [x]" | "- [X]") {
        return true;
    }
    let digits = trimmed.trim_end_matches('.').trim_end_matches(' ');
    if trimmed.ends_with(". ") || trimmed.ends_with('.') {
        return !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit());
    }
    false
}

/// Apply or toggle a block style on the line containing the selection.
pub fn apply_block_style(
    source: &str,
    selection: Range<usize>,
    style: BlockStyle,
) -> (String, Range<usize>) {
    let sel = normalize_selection(source, selection);
    let caret = sel.start;
    let line_start = source[..caret].rfind('\n').map(|i| i + 1).unwrap_or(0);
    let doc = parse_document(source);
    let Some(line) = doc.lines.iter().find(|l| l.line_start == line_start) else {
        return (source.to_string(), sel);
    };

    if style == BlockStyle::Rule {
        let line_end = line.line_end;
        if source[line.line_start..line.line_end].trim().is_empty() {
            let new_src = replace_range(source, line.line_start..line_end, "---");
            let new_caret = line.line_start + 3;
            return (new_src, new_caret..new_caret);
        }
        let mut insert = String::from("\n\n---\n");
        if line_end < source.len() {
            insert.push('\n');
        }
        let mut out = String::with_capacity(source.len() + insert.len());
        out.push_str(&source[..line_end]);
        out.push_str(&insert);
        out.push_str(&source[line_end..]);
        let new_caret = line_end + insert.len();
        return (out, new_caret..new_caret);
    }

    let body_start = line.line_start + line.indent;
    let content_start = match line.prefix_range.as_ref() {
        Some(p) => p.end,
        None => body_start,
    };
    let existing = &source[body_start..content_start];
    let target = style.prefix().to_string();
    let remove_existing = is_block_prefix(existing);
    let existing_is_target = remove_existing && existing == target;

    let new_prefix = if existing_is_target {
        String::new()
    } else {
        target
    };

    let mut out = String::with_capacity(source.len() + new_prefix.len());
    out.push_str(&source[..body_start]);
    out.push_str(&new_prefix);
    out.push_str(&source[content_start..]);

    let old_prefix_len = (content_start - body_start) as isize;
    let delta = new_prefix.len() as isize - old_prefix_len;
    let adjust = |pos: usize| -> usize {
        if pos <= body_start {
            pos
        } else if pos <= content_start {
            (body_start as isize + new_prefix.len() as isize).max(0) as usize
        } else {
            ((pos as isize) + delta).max(0) as usize
        }
    };
    let new_start = adjust(sel.start);
    let new_end = adjust(sel.end);
    let new_start = clamp_to_char_boundary(&out, new_start.min(out.len()));
    let new_end = clamp_to_char_boundary(&out, new_end.min(out.len()).max(new_start));
    (out, new_start..new_end)
}

/// Update the display size parameters of an image token at `range`.
pub fn set_image_size(
    source: &str,
    range: Range<usize>,
    width: f32,
    height: f32,
) -> Option<(String, Range<usize>)> {
    let start = clamp_to_char_boundary(source, range.start);
    let image = parse_image_at(source, start)?;
    if image.range.end != range.end {
        return None;
    }
    let token = image_token(&image.id, &image.alt, width, height);
    let new_end = start + token.len();
    let mut out = String::with_capacity(source.len() + token.len());
    out.push_str(&source[..start]);
    out.push_str(&token);
    out.push_str(&source[range.end..]);
    Some((out, start..new_end))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toggle_bold_wraps_and_unwraps_selection() {
        let src = "halo dunia";
        let (out, sel) = toggle_mark(src, 5..10, MarkKind::Bold);
        assert_eq!(out, "halo **dunia**");
        assert_eq!(&out[sel.clone()], "dunia");

        let (back, sel2) = toggle_mark(&out, sel, MarkKind::Bold);
        assert_eq!(back, src);
        assert_eq!(sel2, 5..10);
    }

    #[test]
    fn toggle_marks_inside_selection_and_empty() {
        let src = "**tebal**";
        let (out, sel) = toggle_mark(src, 0..src.len(), MarkKind::Bold);
        assert_eq!(out, "tebal");
        assert_eq!(sel, 0..5);

        let (out2, sel2) = toggle_mark("abc", 1..1, MarkKind::Italic);
        assert_eq!(out2, "a**bc");
        // inserted pair is `**`; with italic delimiter `*` this is `a**bc` (one before, one after)
        assert_eq!(sel2, 2..2);
        let (out3, sel3) = toggle_mark(&out2, sel2, MarkKind::Italic);
        assert_eq!(out3, "abc");
        assert_eq!(sel3, 1..1);
    }

    #[test]
    fn toggle_underline_strike_code() {
        let (out, _) = toggle_mark("kata", 0..4, MarkKind::Underline);
        assert_eq!(out, "<u>kata</u>");
        let (out, _) = toggle_mark("kata", 0..4, MarkKind::Strike);
        assert_eq!(out, "~~kata~~");
        let (out, _) = toggle_mark("kata", 0..4, MarkKind::Code);
        assert_eq!(out, "`kata`");
    }

    #[test]
    fn checkbox_toggle() {
        let src = "- [ ] tugas";
        let out = toggle_checkbox(src, 3).unwrap();
        assert_eq!(out, "- [x] tugas");
        let back = toggle_checkbox(&out, 3).unwrap();
        assert_eq!(back, src);
        assert!(toggle_checkbox(src, 0).is_err());
    }

    #[test]
    fn enter_continues_lists() {
        let src = "- satu";
        let (out, caret) = handle_enter(src, 6..6);
        assert_eq!(out, "- satu\n- ");
        assert_eq!(caret, 9..9);

        let src = "1. satu";
        let (out, _) = handle_enter(src, 7..7);
        assert_eq!(out, "1. satu\n2. ");

        let src = "- [ ] tugas";
        let (out, _) = handle_enter(src, 11..11);
        assert_eq!(out, "- [ ] tugas\n- [ ] ");

        let src = "> kutipan";
        let (out, _) = handle_enter(src, 9..9);
        assert_eq!(out, "> kutipan\n> ");
    }

    #[test]
    fn enter_on_empty_list_exits_list() {
        let src = "- [ ] ";
        let (out, caret) = handle_enter(src, 6..6);
        assert_eq!(out, "");
        assert_eq!(caret, 0..0);

        let src = "teks\n- ";
        let (out, _) = handle_enter(src, 8..8);
        assert_eq!(out, "teks\n");
    }

    #[test]
    fn enter_in_paragraph_and_code_inserts_newline() {
        let src = "halo";
        let (out, caret) = handle_enter(src, 4..4);
        assert_eq!(out, "halo\n");
        assert_eq!(caret, 5..5);

        let src = "```\nkode\n```";
        let (out, _) = handle_enter(src, 8..8);
        assert_eq!(out, "```\nkode\n\n```");
    }

    #[test]
    fn indent_and_outdent_lines() {
        let src = "a\nb";
        let (out, sel) = indent_selection(src, 0..3, false);
        assert_eq!(out, "  a\n  b");
        assert_eq!(sel, 2..7);

        let (back, sel2) = indent_selection(&out, 2..7, true);
        assert_eq!(back, "a\nb");
        assert_eq!(sel2, 0..3);
    }

    #[test]
    fn indent_tab_line_outdent() {
        let src = "\ta\n  b\nc";
        let (out, _) = indent_selection(src, 0..src.len(), true);
        assert_eq!(out, "a\nb\nc");
    }

    #[test]
    fn remove_and_resize_image_token() {
        let src = "awal ![x](attachment:id1?w=100&h=80) akhir";
        let doc = parse_document(src);
        let img = doc.images().remove(0);
        let (resized, new_range) = set_image_size(src, img.range.clone(), 320.0, 256.0).unwrap();
        assert_eq!(resized, "awal ![x](attachment:id1?w=320&h=256) akhir");
        let parsed = parse_image_at(&resized, new_range.start).unwrap();
        assert_eq!((parsed.width, parsed.height), (320.0, 256.0));
        let (removed, caret) = remove_range(&resized, new_range);
        assert_eq!(removed, "awal  akhir");
        assert_eq!(caret, 5);
    }

    #[test]
    fn block_style_toggles_and_replaces() {
        let src = "judul";
        let (out, _) = apply_block_style(src, 0..0, BlockStyle::H1);
        assert_eq!(out, "# judul");
        let (out2, _) = apply_block_style(&out, 2..2, BlockStyle::H1);
        assert_eq!(out2, "judul");
        let (out3, _) = apply_block_style(&out, 2..2, BlockStyle::H2);
        assert_eq!(out3, "## judul");
        let (out4, _) = apply_block_style("\t- item", 3..3, BlockStyle::Task);
        assert_eq!(out4, "\t- [ ] item");
        let (out5, _) = apply_block_style(&out4, 9..9, BlockStyle::Bullet);
        assert_eq!(out5, "\t- item");
    }

    #[test]
    fn block_rule_inserts_hr() {
        let (out, _) = apply_block_style("teks", 0..0, BlockStyle::Rule);
        assert!(out.contains("---"));
        let (out, _) = apply_block_style("", 0..0, BlockStyle::Rule);
        assert_eq!(out, "---");
    }

    #[test]
    fn char_byte_conversion_unicode() {
        let s = "é😀a";
        assert_eq!(char_to_byte(s, 0), 0);
        assert_eq!(char_to_byte(s, 1), 2);
        assert_eq!(char_to_byte(s, 2), 6);
        assert_eq!(byte_to_char(s, 6), 2);
        assert_eq!(char_to_byte(s, 99), s.len());
        assert_eq!(clamp_to_char_boundary(s, 3), 2);
    }
}
