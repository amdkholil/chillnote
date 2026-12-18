//! Markdown live-preview parse model with source byte ranges.
//!
//! The canonical note content is Markdown text. This module parses it into
//! line-oriented blocks and styled inline runs where every element keeps its
//! byte range in the original source. That lets the editor style the text,
//! hide syntax markers on inactive lines, and map clicks back to edits.

use std::collections::BTreeSet;
use std::ops::Range;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Marks {
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strikethrough: bool,
    pub code: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum RunKind {
    Text,
    Marker,
    Code,
    Link(String),
    WikiLink(String),
    Tag(String),
    Image {
        id: String,
        width: f32,
        height: f32,
        alt: String,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Run {
    pub range: Range<usize>,
    pub marks: Marks,
    pub kind: RunKind,
}

impl Run {
    pub fn text<'a>(&self, source: &'a str) -> &'a str {
        &source[self.range.clone()]
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BlockKind {
    Paragraph,
    Heading(u8),
    Bullet,
    Numbered,
    Task { checked: bool },
    Quote,
    CodeFence,
    Code,
    HorizontalRule,
    Blank,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ParsedImage {
    pub range: Range<usize>,
    pub alt: String,
    pub id: String,
    pub width: f32,
    pub height: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ParsedLink {
    pub range: Range<usize>,
    pub text: String,
    pub url: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ParsedLine {
    pub line_start: usize,
    pub line_end: usize,
    pub block: BlockKind,
    pub indent: usize,
    pub prefix_range: Option<Range<usize>>,
    pub checkbox_range: Option<Range<usize>>,
    pub content_range: Range<usize>,
    pub runs: Vec<Run>,
    pub links: Vec<ParsedLink>,
}

impl ParsedLine {
    pub fn is_blank(&self) -> bool {
        matches!(self.block, BlockKind::Blank)
    }
}

#[derive(Clone, Debug, Default)]
pub struct ParsedDocument {
    pub lines: Vec<ParsedLine>,
}

impl ParsedDocument {
    pub fn line_at(&self, byte_index: usize) -> Option<usize> {
        self.lines.iter().position(|l| {
            byte_index >= l.line_start && byte_index <= l.line_end
                || (byte_index > l.line_end
                    && self
                        .lines
                        .last()
                        .map(|last| byte_index <= last.line_end + 1)
                        .unwrap_or(false))
        })
    }

    pub fn images(&self) -> Vec<ParsedImage> {
        let mut out = Vec::new();
        for line in &self.lines {
            for run in &line.runs {
                if let RunKind::Image {
                    id,
                    width,
                    height,
                    alt,
                } = &run.kind
                {
                    out.push(ParsedImage {
                        range: run.range.clone(),
                        alt: alt.clone(),
                        id: id.clone(),
                        width: *width,
                        height: *height,
                    });
                }
            }
        }
        out
    }

    pub fn tags(&self) -> BTreeSet<String> {
        let mut out = BTreeSet::new();
        for line in &self.lines {
            for run in &line.runs {
                if let RunKind::Tag(tag) = &run.kind {
                    out.insert(tag.clone());
                }
            }
        }
        out
    }

    pub fn links(&self) -> BTreeSet<String> {
        let mut out = BTreeSet::new();
        for line in &self.lines {
            for run in &line.runs {
                if let RunKind::WikiLink(target) = &run.kind {
                    let normalized = normalize_link_target(target);
                    if !normalized.is_empty() {
                        out.insert(normalized);
                    }
                }
            }
        }
        out
    }

    pub fn plain_text(&self, source: &str) -> String {
        let mut lines = Vec::with_capacity(self.lines.len());
        for line in &self.lines {
            let mut text = String::new();
            for run in &line.runs {
                match &run.kind {
                    RunKind::Marker | RunKind::Image { .. } => {}
                    RunKind::Text | RunKind::Code | RunKind::Link(_) | RunKind::Tag(_) => {
                        text.push_str(run.text(source));
                    }
                    RunKind::WikiLink(_) => text.push_str(run.text(source)),
                }
            }
            lines.push(text.trim_end().to_string());
        }
        lines.join("\n")
    }

    pub fn tasks(&self, source: &str) -> Vec<crate::domain::TaskRef> {
        let mut out = Vec::new();
        for (line_index, line) in self.lines.iter().enumerate() {
            if let BlockKind::Task { checked } = line.block {
                if let Some(cb) = &line.checkbox_range {
                    let text = source[line.content_range.clone()].trim().to_string();
                    out.push(crate::domain::TaskRef {
                        line_index,
                        line_start: line.line_start,
                        checkbox_byte: cb.start + 1,
                        checked,
                        text,
                        indent: line.indent,
                    });
                }
            }
        }
        out
    }
}

pub fn normalize_link_target(target: &str) -> String {
    target.trim().to_lowercase()
}

/// Parse an image token starting exactly at `source[start..]`.
pub fn parse_image_at(source: &str, start: usize) -> Option<ParsedImage> {
    let rest = source.get(start..)?;
    if !rest.starts_with("![") {
        return None;
    }
    let close_bracket = rest[2..].find(']')? + 2;
    if !rest[close_bracket + 1..].starts_with('(') {
        return None;
    }
    let dest_start = close_bracket + 2;
    let close_paren = rest[dest_start..].find(')')? + dest_start;
    let alt = rest[2..close_bracket].to_string();
    let dest = &rest[dest_start..close_paren];
    let dest = dest.strip_prefix("attachment:")?;
    let (id, query) = match dest.split_once('?') {
        Some((id, q)) => (id, q),
        None => (dest, ""),
    };
    if id.is_empty() {
        return None;
    }
    let mut width = 320.0_f32;
    let mut height = 240.0_f32;
    for pair in query.split('&') {
        if let Some((k, v)) = pair.split_once('=') {
            match k {
                "w" => width = v.parse().unwrap_or(width),
                "h" => height = v.parse().unwrap_or(height),
                _ => {}
            }
        }
    }
    Some(ParsedImage {
        range: start..start + close_paren + 1,
        alt,
        id: id.to_string(),
        width,
        height,
    })
}

pub fn image_token(id: &str, alt: &str, width: f32, height: f32) -> String {
    format!(
        "![{}](attachment:{}?w={}&h={})",
        alt,
        id,
        width.round().max(1.0) as u32,
        height.round().max(1.0) as u32
    )
}

struct InlineExtras {
    links: Vec<ParsedLink>,
}

fn push_run(out: &mut Vec<Run>, range: Range<usize>, marks: Marks, kind: RunKind) {
    if range.is_empty() {
        return;
    }
    if let Some(last) = out.last_mut() {
        if last.kind == kind && last.marks == marks && last.range.end == range.start {
            last.range.end = range.end;
            return;
        }
    }
    out.push(Run { range, marks, kind });
}

fn is_tag_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '-'
}

fn starts_tag(source: &str, i: usize, start: usize) -> Option<(usize, String)> {
    let rest = source.get(i..)?;
    if !rest.starts_with('#') {
        return None;
    }
    let prev_ok = if i == start {
        true
    } else {
        source[..i]
            .chars()
            .next_back()
            .map(|c| c.is_whitespace() || matches!(c, '(' | '[' | ',' | ';' | ':'))
            .unwrap_or(true)
    };
    if !prev_ok {
        return None;
    }
    let mut end = i + 1;
    for (off, ch) in rest[1..].char_indices() {
        if is_tag_char(ch) {
            end = i + 1 + off + ch.len_utf8();
        } else {
            break;
        }
    }
    if end == i + 1 {
        return None;
    }
    let tag = source[i + 1..end].to_lowercase();
    if tag.chars().all(|c| c == '-' || c == '_') {
        return None;
    }
    Some((end, tag))
}

fn parse_inline(
    source: &str,
    start: usize,
    end: usize,
    marks: Marks,
    out: &mut Vec<Run>,
    extras: &mut InlineExtras,
) {
    let mut i = start;
    let mut plain_start = start;

    macro_rules! flush_plain {
        ($upto:expr) => {{
            if plain_start < $upto {
                push_run(out, plain_start..$upto, marks, RunKind::Text);
            }
        }};
    }

    while i < end {
        let rest = &source[i..end];

        if rest.starts_with("![") {
            if let Some(img) = parse_image_at(source, i) {
                if img.range.end <= end {
                    flush_plain!(i);
                    let token_end = img.range.end;
                    out.push(Run {
                        range: i..token_end,
                        marks,
                        kind: RunKind::Image {
                            id: img.id,
                            width: img.width,
                            height: img.height,
                            alt: img.alt,
                        },
                    });
                    i = token_end;
                    plain_start = i;
                    continue;
                }
            }
        }

        if let Some(after_open) = rest.strip_prefix("[[") {
            if let Some(rel) = after_open.find("]]") {
                let inner_start = i + 2;
                let inner_end = inner_start + rel;
                let token_end = inner_end + 2;
                let target = source[inner_start..inner_end].trim().to_string();
                if !target.is_empty() {
                    flush_plain!(i);
                    push_run(out, i..i + 2, marks, RunKind::Marker);
                    push_run(
                        out,
                        inner_start..inner_end,
                        marks,
                        RunKind::WikiLink(target),
                    );
                    push_run(out, inner_end..token_end, marks, RunKind::Marker);
                    i = token_end;
                    plain_start = i;
                    continue;
                }
            }
        }

        if rest.starts_with('[') && !rest.starts_with("[[") {
            if let Some(rel) = rest[1..].find("](") {
                let text_start = i + 1;
                let text_end = text_start + rel;
                let after = text_end + 2;
                if let Some(prel) = source[after..end].find(')') {
                    let url = source[after..after + prel].to_string();
                    let token_end = after + prel + 1;
                    let text = source[text_start..text_end].to_string();
                    flush_plain!(i);
                    push_run(out, i..text_start, marks, RunKind::Marker);
                    push_run(out, text_start..text_end, marks, RunKind::Link(url.clone()));
                    push_run(out, text_end..token_end, marks, RunKind::Marker);
                    extras.links.push(ParsedLink {
                        range: i..token_end,
                        text,
                        url,
                    });
                    i = token_end;
                    plain_start = i;
                    continue;
                }
            }
        }

        if let Some(after_open) = rest.strip_prefix("<u>") {
            if let Some(rel) = after_open.find("</u>") {
                let inner_start = i + 3;
                let inner_end = inner_start + rel;
                let token_end = inner_end + 4;
                flush_plain!(i);
                push_run(out, i..inner_start, marks, RunKind::Marker);
                let mut inner_marks = marks;
                inner_marks.underline = true;
                parse_inline(source, inner_start, inner_end, inner_marks, out, extras);
                push_run(out, inner_end..token_end, marks, RunKind::Marker);
                i = token_end;
                plain_start = i;
                continue;
            }
        }

        if let Some(after_open) = rest.strip_prefix("**") {
            if let Some(rel) = after_open.find("**") {
                let inner_start = i + 2;
                let inner_end = inner_start + rel;
                if inner_end > inner_start {
                    let token_end = inner_end + 2;
                    flush_plain!(i);
                    push_run(out, i..inner_start, marks, RunKind::Marker);
                    let mut inner_marks = marks;
                    inner_marks.bold = true;
                    parse_inline(source, inner_start, inner_end, inner_marks, out, extras);
                    push_run(out, inner_end..token_end, marks, RunKind::Marker);
                    i = token_end;
                    plain_start = i;
                    continue;
                }
            }
        }

        if let Some(after_open) = rest.strip_prefix("~~") {
            if let Some(rel) = after_open.find("~~") {
                let inner_start = i + 2;
                let inner_end = inner_start + rel;
                if inner_end > inner_start {
                    let token_end = inner_end + 2;
                    flush_plain!(i);
                    push_run(out, i..inner_start, marks, RunKind::Marker);
                    let mut inner_marks = marks;
                    inner_marks.strikethrough = true;
                    parse_inline(source, inner_start, inner_end, inner_marks, out, extras);
                    push_run(out, inner_end..token_end, marks, RunKind::Marker);
                    i = token_end;
                    plain_start = i;
                    continue;
                }
            }
        }

        if let Some(after_open) = rest.strip_prefix('`') {
            if let Some(rel) = after_open.find('`') {
                let inner_start = i + 1;
                let inner_end = inner_start + rel;
                if inner_end > inner_start {
                    let token_end = inner_end + 1;
                    flush_plain!(i);
                    push_run(out, i..inner_start, marks, RunKind::Marker);
                    let mut inner_marks = marks;
                    inner_marks.code = true;
                    push_run(out, inner_start..inner_end, inner_marks, RunKind::Code);
                    push_run(out, inner_end..token_end, marks, RunKind::Marker);
                    i = token_end;
                    plain_start = i;
                    continue;
                }
            }
        }

        if rest.starts_with('*') && !rest.starts_with("**") {
            if let Some(rel) = rest[1..].find('*') {
                let inner_start = i + 1;
                let inner_end = inner_start + rel;
                if inner_end > inner_start && !source[inner_start..inner_end].starts_with('*') {
                    let token_end = inner_end + 1;
                    flush_plain!(i);
                    push_run(out, i..inner_start, marks, RunKind::Marker);
                    let mut inner_marks = marks;
                    inner_marks.italic = true;
                    parse_inline(source, inner_start, inner_end, inner_marks, out, extras);
                    push_run(out, inner_end..token_end, marks, RunKind::Marker);
                    i = token_end;
                    plain_start = i;
                    continue;
                }
            }
        }

        if let Some(after_open) = rest.strip_prefix('_') {
            let prev_ok = i == start
                || source[..i]
                    .chars()
                    .next_back()
                    .map(|c| !c.is_alphanumeric())
                    .unwrap_or(true);
            if prev_ok {
                if let Some(rel) = after_open.find('_') {
                    let inner_start = i + 1;
                    let inner_end = inner_start + rel;
                    if inner_end > inner_start {
                        let token_end = inner_end + 1;
                        flush_plain!(i);
                        push_run(out, i..inner_start, marks, RunKind::Marker);
                        let mut inner_marks = marks;
                        inner_marks.italic = true;
                        parse_inline(source, inner_start, inner_end, inner_marks, out, extras);
                        push_run(out, inner_end..token_end, marks, RunKind::Marker);
                        i = token_end;
                        plain_start = i;
                        continue;
                    }
                }
            }
        }

        if rest.starts_with('#') {
            if let Some((tag_end, tag)) = starts_tag(source, i, start) {
                flush_plain!(i);
                push_run(out, i..tag_end, marks, RunKind::Tag(tag));
                i = tag_end;
                plain_start = i;
                continue;
            }
        }

        let ch = rest.chars().next().unwrap();
        i += ch.len_utf8();
    }
    flush_plain!(end);
}

fn parse_prefix(source: &str, line_start: usize, line_end: usize) -> ParsedLine {
    let line = &source[line_start..line_end];
    let leading_len = line
        .char_indices()
        .find(|(_, c)| !c.is_whitespace())
        .map(|(idx, _)| idx)
        .unwrap_or(line.len());
    let indent = leading_len;
    let body_start = line_start + leading_len;
    let body = &source[body_start..line_end];

    let make_line = |block: BlockKind,
                     prefix_end: usize,
                     checkbox: Option<Range<usize>>,
                     content_start: usize,
                     extras: Option<&mut InlineExtras>|
     -> ParsedLine {
        let mut runs = Vec::new();
        if leading_len > 0 {
            push_run(
                &mut runs,
                line_start..body_start,
                Marks::default(),
                RunKind::Text,
            );
        }
        let prefix_range = if prefix_end > body_start {
            Some(body_start..prefix_end)
        } else {
            None
        };
        if let Some(cb) = &checkbox {
            push_run(
                &mut runs,
                body_start..cb.start,
                Marks::default(),
                RunKind::Marker,
            );
            push_run(&mut runs, cb.clone(), Marks::default(), RunKind::Marker);
            push_run(
                &mut runs,
                cb.end..content_start,
                Marks::default(),
                RunKind::Marker,
            );
        } else if prefix_end > body_start {
            push_run(
                &mut runs,
                body_start..prefix_end,
                Marks::default(),
                RunKind::Marker,
            );
        }
        let mut links = Vec::new();
        let mut local_extras = InlineExtras { links: Vec::new() };
        let extras_ref = extras.unwrap_or(&mut local_extras);
        if content_start < line_end {
            let mut marks = Marks::default();
            if matches!(block, BlockKind::Code) {
                marks.code = true;
            }
            parse_inline(
                source,
                content_start,
                line_end,
                marks,
                &mut runs,
                extras_ref,
            );
        }
        links.append(&mut extras_ref.links);
        ParsedLine {
            line_start,
            line_end,
            block,
            indent,
            prefix_range,
            checkbox_range: checkbox,
            content_range: content_start..line_end,
            runs,
            links,
        }
    };

    if line.trim().is_empty() {
        let mut runs = Vec::new();
        if line_end > line_start {
            push_run(
                &mut runs,
                line_start..line_end,
                Marks::default(),
                RunKind::Text,
            );
        }
        return ParsedLine {
            line_start,
            line_end,
            block: BlockKind::Blank,
            indent,
            prefix_range: None,
            checkbox_range: None,
            content_range: line_start..line_start,
            runs,
            links: Vec::new(),
        };
    }

    // Horizontal rule: at least three of -, *, _ with optional spaces.
    let compact: String = body.chars().filter(|c| !c.is_whitespace()).collect();
    if compact.len() >= 3
        && (compact.chars().all(|c| c == '-')
            || compact.chars().all(|c| c == '*')
            || compact.chars().all(|c| c == '_'))
    {
        return make_line(BlockKind::HorizontalRule, line_end, None, line_end, None);
    }

    // Heading
    let hashes = body.chars().take_while(|c| *c == '#').count();
    if (1..=6).contains(&hashes) {
        let after_hashes = body_start + hashes;
        let after_char = source[after_hashes..line_end].chars().next();
        if after_char == Some(' ') || after_char == Some('\t') || after_hashes == line_end {
            let content_start = if after_hashes < line_end {
                after_hashes
                    + source[after_hashes..line_end]
                        .chars()
                        .next()
                        .unwrap()
                        .len_utf8()
            } else {
                after_hashes
            };
            return make_line(
                BlockKind::Heading(hashes as u8),
                content_start,
                None,
                content_start,
                None,
            );
        }
    }

    // Task list item: marker then [ ] / [x] then space
    for marker in ["- ", "* ", "+ "] {
        if body.strip_prefix(marker).is_some() {
            let marker_len = marker.len();
            let after_marker = body_start + marker_len;
            let is_task = source[after_marker..line_end].starts_with("[ ]")
                || source[after_marker..line_end].starts_with("[x]")
                || source[after_marker..line_end].starts_with("[X]");
            if is_task {
                let checked = !source[after_marker + 1..after_marker + 2].starts_with(' ');
                let checkbox = after_marker..after_marker + 3;
                let after_checkbox = after_marker + 3;
                let content_start = if source[after_checkbox..line_end].starts_with(' ') {
                    after_checkbox + 1
                } else {
                    after_checkbox
                };
                let mut line_out = make_line(
                    BlockKind::Task { checked },
                    content_start,
                    Some(checkbox),
                    content_start,
                    None,
                );
                line_out.prefix_range = Some(body_start..content_start);
                return line_out;
            }
            return make_line(BlockKind::Bullet, after_marker, None, after_marker, None);
        }
    }

    // Numbered list item
    let digits = body.chars().take_while(|c| c.is_ascii_digit()).count();
    if digits > 0 {
        let after_digits = body_start + digits;
        let rest = &source[after_digits..line_end];
        if rest.starts_with(". ") {
            let content_start = after_digits + 2;
            return make_line(
                BlockKind::Numbered,
                content_start,
                None,
                content_start,
                None,
            );
        }
    }

    // Blockquote
    if body.starts_with('>') {
        let after_gt = body_start + 1;
        let content_start = if source[after_gt..line_end].starts_with(' ') {
            after_gt + 1
        } else {
            after_gt
        };
        return make_line(BlockKind::Quote, content_start, None, content_start, None);
    }

    // Regular paragraph
    make_line(BlockKind::Paragraph, body_start, None, body_start, None)
}

/// Parse a whole document into lines, tracking fenced code blocks.
pub fn parse_document(source: &str) -> ParsedDocument {
    let mut lines = Vec::new();
    let mut in_code = false;
    let mut line_start = 0usize;
    let bytes = source.as_bytes();

    loop {
        let line_end = source[line_start..]
            .find('\n')
            .map(|rel| line_start + rel)
            .unwrap_or(source.len());
        let line = &source[line_start..line_end];
        let trimmed = line.trim_start();
        let is_fence = trimmed.starts_with("```") || trimmed.starts_with("~~~");

        if in_code {
            if is_fence {
                // Closing fence line: hidden marker line.
                let mut runs = Vec::new();
                push_run(
                    &mut runs,
                    line_start..line_end,
                    Marks::default(),
                    RunKind::Marker,
                );
                lines.push(ParsedLine {
                    line_start,
                    line_end,
                    block: BlockKind::CodeFence,
                    indent: 0,
                    prefix_range: Some(line_start..line_end),
                    checkbox_range: None,
                    content_range: line_end..line_end,
                    runs,
                    links: Vec::new(),
                });
                in_code = false;
            } else {
                let mut runs = Vec::new();
                let marks = Marks {
                    code: true,
                    ..Default::default()
                };
                push_run(&mut runs, line_start..line_end, marks, RunKind::Code);
                lines.push(ParsedLine {
                    line_start,
                    line_end,
                    block: BlockKind::Code,
                    indent: 0,
                    prefix_range: None,
                    checkbox_range: None,
                    content_range: line_start..line_end,
                    runs,
                    links: Vec::new(),
                });
            }
        } else if is_fence {
            let mut runs = Vec::new();
            push_run(
                &mut runs,
                line_start..line_end,
                Marks::default(),
                RunKind::Marker,
            );
            lines.push(ParsedLine {
                line_start,
                line_end,
                block: BlockKind::CodeFence,
                indent: 0,
                prefix_range: Some(line_start..line_end),
                checkbox_range: None,
                content_range: line_end..line_end,
                runs,
                links: Vec::new(),
            });
            in_code = true;
        } else {
            lines.push(parse_prefix(source, line_start, line_end));
        }

        if line_end >= source.len() {
            break;
        }
        line_start = line_end + 1;
        if line_start > source.len() {
            break;
        }
        // Handle trailing newline: add an empty final line.
        if line_start == source.len() {
            lines.push(ParsedLine {
                line_start,
                line_end: line_start,
                block: BlockKind::Blank,
                indent: 0,
                prefix_range: None,
                checkbox_range: None,
                content_range: line_start..line_start,
                runs: Vec::new(),
                links: Vec::new(),
            });
            break;
        }
    }

    let _ = bytes;
    ParsedDocument { lines }
}

/// Derived data computed from the Markdown content.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Derived {
    pub plain_text: String,
    pub tags: Vec<String>,
    pub links: Vec<String>,
    pub attachment_ids: Vec<String>,
}

pub fn derive(source: &str) -> Derived {
    let doc = parse_document(source);
    let plain_text = doc.plain_text(source);
    let tags: Vec<String> = doc.tags().into_iter().collect();
    let links: Vec<String> = doc.links().into_iter().collect();
    let mut attachment_ids: Vec<String> = Vec::new();
    for image in doc.images() {
        if !attachment_ids.contains(&image.id) {
            attachment_ids.push(image.id);
        }
    }
    Derived {
        plain_text,
        tags,
        links,
        attachment_ids,
    }
}

/// Title derived from the first non-empty plain-text line, truncated to 80 chars.
pub fn derive_title(source: &str) -> String {
    let doc = parse_document(source);
    let plain = doc.plain_text(source);
    for line in plain.lines() {
        let trimmed = line.trim();
        if !trimmed.is_empty() {
            let title: String = trimmed.chars().take(80).collect();
            return title;
        }
    }
    "Untitled".to_string()
}

/// Extract unfinished task lines (plus indented continuation lines) from content.
/// Returns `(new_content, moved_lines)` where moved_lines are raw lines without newline.
pub fn take_unchecked_task_lines(source: &str) -> (String, Vec<String>) {
    let doc = parse_document(source);
    let mut remove = vec![false; doc.lines.len()];
    let mut moved = Vec::new();

    for (idx, line) in doc.lines.iter().enumerate() {
        if let BlockKind::Task { checked: false } = line.block {
            remove[idx] = true;
            let base_indent = line.indent;
            moved.push(source[line.line_start..line.line_end].to_string());
            // Take continuation lines indented deeper than the task marker.
            let mut next = idx + 1;
            while next < doc.lines.len() {
                let nl = &doc.lines[next];
                if nl.is_blank() {
                    break;
                }
                if nl.indent > base_indent + 1 {
                    remove[next] = true;
                    moved.push(source[nl.line_start..nl.line_end].to_string());
                    next += 1;
                } else {
                    break;
                }
            }
        }
    }

    if moved.is_empty() {
        return (source.to_string(), moved);
    }

    let mut out = String::new();
    for (idx, line) in doc.lines.iter().enumerate() {
        if remove[idx] {
            continue;
        }
        // Only append a newline for lines that actually had one in the source.
        let had_newline = line.line_end < source.len();
        if line.line_start == source.len() && out.is_empty() {
            continue;
        }
        out.push_str(&source[line.line_start..line.line_end]);
        if had_newline {
            out.push('\n');
        }
    }
    // Avoid leaving a dangling extra newline when all lines were removed.
    while out.ends_with("\n\n") {
        out.pop();
    }
    let _ = &doc;
    (out, moved)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_heading_and_marks() {
        let src = "# Judul\n\nIni **tebal** dan *miring* dan ~~coret~~ serta `kode`.";
        let doc = parse_document(src);
        assert_eq!(doc.lines[0].block, BlockKind::Heading(1));
        assert_eq!(
            doc.plain_text(src),
            "Judul\n\nIni tebal dan miring dan coret serta kode."
        );
        assert_eq!(doc.lines[0].prefix_range, Some(0..2));

        let line = &doc.lines[2];
        let bold = line
            .runs
            .iter()
            .find(|r| r.marks.bold && r.text(src) == "tebal");
        assert!(bold.is_some());
        let italic = line
            .runs
            .iter()
            .find(|r| r.marks.italic && r.text(src) == "miring");
        assert!(italic.is_some());
        let strike = line
            .runs
            .iter()
            .find(|r| r.marks.strikethrough && r.text(src) == "coret");
        assert!(strike.is_some());
        let code = line
            .runs
            .iter()
            .find(|r| matches!(r.kind, RunKind::Code) && r.text(src) == "kode");
        assert!(code.is_some());
    }

    #[test]
    fn active_line_markers_are_marker_runs() {
        let src = "**bold**";
        let doc = parse_document(src);
        let line = &doc.lines[0];
        let markers: Vec<_> = line
            .runs
            .iter()
            .filter(|r| r.kind == RunKind::Marker)
            .map(|r| r.text(src))
            .collect();
        assert_eq!(markers, vec!["**", "**"]);
    }

    #[test]
    fn parses_lists_tasks_quotes_hr() {
        let src = "- satu\n- [ ] dua\n- [x] tiga\n1. empat\n> lima\n---\n```rust\nfn x() {}\n```";
        let doc = parse_document(src);
        assert_eq!(doc.lines[0].block, BlockKind::Bullet);
        assert_eq!(doc.lines[1].block, BlockKind::Task { checked: false });
        assert_eq!(doc.lines[2].block, BlockKind::Task { checked: true });
        assert_eq!(doc.lines[3].block, BlockKind::Numbered);
        assert_eq!(doc.lines[4].block, BlockKind::Quote);
        assert_eq!(doc.lines[5].block, BlockKind::HorizontalRule);
        assert_eq!(doc.lines[6].block, BlockKind::CodeFence);
        assert_eq!(doc.lines[7].block, BlockKind::Code);
        assert_eq!(doc.lines[8].block, BlockKind::CodeFence);

        let tasks = doc.tasks(src);
        assert_eq!(tasks.len(), 2);
        assert!(!tasks[0].checked);
        assert_eq!(tasks[0].text, "dua");
        assert!(tasks[1].checked);
        assert_eq!(tasks[1].text, "tiga");
    }

    #[test]
    fn parses_links_images_tags_and_wikilinks() {
        let src = "Lihat [situs](https://example.com) dan [[Catatan]] #penting";
        let doc = parse_document(src);
        let line = &doc.lines[0];
        assert_eq!(line.links.len(), 1);
        assert_eq!(line.links[0].url, "https://example.com");
        assert_eq!(line.links[0].text, "situs");
        assert!(doc.tags().contains("penting"));
        assert!(doc.links().contains("catatan"));

        let img_src = "Teks ![foto](attachment:abc-123?w=320&h=200) akhir";
        let doc = parse_document(img_src);
        let imgs = doc.images();
        assert_eq!(imgs.len(), 1);
        assert_eq!(imgs[0].id, "abc-123");
        assert_eq!(imgs[0].width, 320.0);
        assert_eq!(imgs[0].height, 200.0);
        assert_eq!(imgs[0].range, 5..img_src.len() - 6);
        assert_eq!(doc.plain_text(img_src), "Teks  akhir");
    }

    #[test]
    fn ignores_tags_wikilinks_and_tasks_in_code() {
        let src = "`#inline`\n```\n#code [[Link]]\n- [ ] task\n```\n#real [[Real]]";
        let doc = parse_document(src);
        assert_eq!(doc.tags().into_iter().collect::<Vec<_>>(), vec!["real"]);
        assert_eq!(doc.links().into_iter().collect::<Vec<_>>(), vec!["real"]);
        assert!(doc.tasks(src).is_empty());
    }

    #[test]
    fn derives_title_and_truncates() {
        assert_eq!(derive_title(""), "Untitled");
        assert_eq!(
            derive_title("\n\n# **Belanja** bulanan\nisi"),
            "Belanja bulanan"
        );
        let long = "a".repeat(120);
        assert_eq!(derive_title(&long).chars().count(), 80);
    }

    #[test]
    fn derives_plain_tags_links_attachments() {
        let src = "![foto](attachment:att-1?w=100&h=80) #tag1 ##not\n[[Target]] ![x](attachment:att-1?w=50&h=50)";
        let d = derive(src);
        assert_eq!(d.tags, vec!["tag1"]);
        assert_eq!(d.links, vec!["target"]);
        assert_eq!(d.attachment_ids, vec!["att-1"]);
        assert!(!d.plain_text.contains("attachment"));
    }

    #[test]
    fn image_token_roundtrip() {
        let token = image_token("id-1", "alt", 512.0, 256.0);
        assert_eq!(token, "![alt](attachment:id-1?w=512&h=256)");
        let img = parse_image_at(&token, 0).unwrap();
        assert_eq!(img.id, "id-1");
        assert_eq!(img.width, 512.0);
        assert_eq!(img.height, 256.0);
    }

    #[test]
    fn takes_unchecked_tasks_and_continuations() {
        let src = "# Hari\n- [x] selesai\n- [ ] belum\n  lanjutan\n- [ ] juga\ncatatan";
        let (rest, moved) = take_unchecked_task_lines(src);
        assert_eq!(moved, vec!["- [ ] belum", "  lanjutan", "- [ ] juga"]);
        assert!(rest.contains("- [x] selesai"));
        assert!(!rest.contains("belum"));
        assert!(rest.contains("catatan"));
    }

    #[test]
    fn take_tasks_noop_when_none() {
        let src = "hanya teks\n- [x] selesai";
        let (rest, moved) = take_unchecked_task_lines(src);
        assert_eq!(rest, src);
        assert!(moved.is_empty());
    }

    #[test]
    fn underline_and_italic_underscore() {
        let src = "<u>garis</u> dan _miring_ dan *bintang*";
        let doc = parse_document(src);
        let line = &doc.lines[0];
        assert!(line
            .runs
            .iter()
            .any(|r| r.marks.underline && r.text(src) == "garis"));
        assert!(line
            .runs
            .iter()
            .any(|r| r.marks.italic && r.text(src) == "miring"));
        assert!(line
            .runs
            .iter()
            .any(|r| r.marks.italic && r.text(src) == "bintang"));
    }
}
