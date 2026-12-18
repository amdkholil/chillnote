# Design

## Context

See `proposal.md` for motivation and scope. This is a greenfield Rust desktop application; the workspace contains only OpenSpec files. The chosen stack is **egui/eframe** (0.38+) on Rust stable (1.100.1 installed via rustup), because egui's `TextEdit` provides caret handling, selection, IME, wrapping, and scrolling that would have to be rebuilt in a lower-level framework.

The hardest requirement is a WYSIWYG editor with inline images that resize with pointer handles and interactive checklists. egui does not ship a rich-text editor; the design layers a live-preview document engine on top of `TextEdit` and its custom `layouter` hook. The relevant specs are `rich-text-editor`, `notes`, `daily-notes`, `image-attachments`, `global-search`, `tags-and-links`, `task-overview`, `export-import`, and `app-settings`.

## Goals / Non-Goals

**Goals:**
- One native binary, fully offline, single SQLite database file.
- WYSIWYG Markdown live-preview editing with interactive checklists and inline resizable images.
- Safe autosave and crash-resilient storage (WAL).
- Portable, versioned export/import including images.
- Clear module boundaries so the editor, storage, and views can be tested independently.

**Non-Goals:**
- Collaborative editing or CRDTs.
- Scripting/plugins, math equations, or table editing.
- Global hotkey/tray quick capture, version history, scheduled backups (backlog).
- Multi-window editing of the same note.
- Perfect CommonMark compliance; only the formatting subset listed in the specs.

## Decisions

### 1. Stack and crate layout

Single binary crate `chillnote` with modules:

```text
src/
  main.rs            eframe bootstrap, window geometry, close flush
  app.rs             AppState, Action dispatch, modes, background channels
  domain/            Note, Id, Date, title derivation, Markdown parse model
  editor/            EditorState, layout/live-preview, commands, image overlay
  storage/           Repository (rusqlite), migrations, export, import
  views/             notes, daily/calendar, search, tasks, trash, settings
  theme.rs           light/dark palettes, typography scale
  shortcuts.rs       key mapping and shortcut reference data
```

Dependencies (resolved at implementation time, versions pinned in `Cargo.lock`):
`eframe`/`egui` (0.38+), `rusqlite` (feature `bundled`, enables FTS5), `serde`/`serde_json`, `uuid`, `chrono`, `image` (jpeg + png), `arboard`, `base64`, `sha2`, `zip`, `rfd`, `directories`, `thiserror`, `log`/`env_logger`; dev: `tempfile`, `egui_kittest`.

Alternatives: iced (no rich-text editing foundation; custom widget from scratch), GPUI (promising young ecosystem crates, pre-1.0 churn and pinned dependencies), Makepad 2.0 (built-in `RichTextEditor` but lacks images and task lists and is unpublished as 2.0), Slint (plain `TextEdit`).

### 2. Document model: Markdown source as the single source of truth

Each note stores its content as a Markdown string. Images are encoded inline as:

```text
![alt](attachment:<attachment-uuid>?w=<display_w>&h=<display_h>)
```

- `w`/`h` are the user's display dimensions in logical pixels; intrinsic image size lives in the `attachments` row.
- The live-preview renderer hides Markdown syntax on inactive lines and styles text using a parsed line/span model with **source byte ranges** for every span, so every layout element maps back to its position in the buffer.
- On the line containing the caret (or a selection endpoint), raw Markdown markers are shown in a muted style so they remain editable.
- Storing Markdown instead of a rich block tree keeps export to Markdown trivial, makes data recoverable/readable, and lets egui's `TextEdit` own the text buffer.
- A plain-text projection (`plain_text`) and indices (tags, links) are derived on save.

Alternatives: JSON rich block tree (ProseMirror-like) — cleaner semantic model but needs a full custom editor and cursor engine inside egui, plus an exporter; rejected. Storing styled spans — fragile across app versions and hard to edit.

### 3. Live-preview editor on top of egui `TextEdit`

`EditorState` owns the working `String` buffer, selection/caret, an undo stack, and layout caches. Rendering pipeline:

1. **Parse** — a line-based parser tracks fenced-code state and produces blocks (heading level, paragraph, quote, bullet, numbered, task, code) and inline spans (bold, italic, underline, strike, inline code, link, image token, wiki-link, tag), each with source byte ranges. Parsed output is cached by `(content_hash, active_line)`.
2. **Layout** — a custom `TextEdit::layouter` builds an egui `LayoutJob` with `TextFormat` per span (font size/weight/italics, monospace, strikethrough, underline, colors, link styling, code background). Wrap width, theme, font size, and active line are part of the cache key.
3. **Galley post-processing** — for fidelity, the layed-out galley rows are adjusted while keeping the galley's job text equal to the buffer so `TextEdit` cursor mapping stays valid:
   - markers on inactive lines have their glyph advance suppressed so they are visually hidden;
   - task items get their `[ ]`/`[x]` marker replaced by a reserved checkbox slot;
   - image tokens collapse into a single atomic slot of `w × h` logical pixels.
4. **Overlay painting** — after `TextEdit::show` returns its output, an overlay layer paints checkboxes, images, link hover cursor, and image selection/resize handles using the galley-positioned rects.

This mirrors how egui-based Markdown editors (e.g. MDEdit, alumina-markdown, and inline-image composers) work, but the exact post-processing/cursor interplay is the main technical risk and gets a dedicated spike (see Risks and `tasks.md`).

All document mutations go through `EditorCommand` (insert/delete text from `TextEdit` diff, toggle mark on selection, convert block prefix, continue list on Enter, toggle checkbox, delete image token, resize image token). Each command produces a new buffer + selection and records an undo snapshot; typing is coalesced into undo groups by time and edit kind. egui's internal undo is disabled/ignored in favor of this stack so every edit type is undoable uniformly.

Shortcut handling order: editor key handler intercepts `Ctrl+B/I/U/E/Shift+X`, `Ctrl+Z/Y`, Tab/Shift+Tab, list continuation on Enter, and paste-with-image before egui's default behavior.

### 4. Images: clipboard → compression → attachment → inline display

- **Capture:** when the editor has focus, `Ctrl+V` checks the clipboard for image data via `arboard` before falling back to text paste. The raw RGBA bytes and dimensions are read on the UI thread; decode/resize/encode run on a dedicated worker thread to avoid blocking the frame loop. While the worker runs, a temporary placeholder marks the insertion point.
- **Compression:** decode with `image`, apply EXIF orientation, compute scale `min(1.0, 512/w, 512/h)`, resize (Lanczos3), detect alpha (`any pixel alpha < 255`), encode opaque as JPEG quality 82 and alpha as PNG. Never upscale.
- **Storage:** deduplicate by `sha256`; insert into `attachments` (BLOB `data`) and link via `note_attachments` in the same transaction as the note save. Pasting returns the attachment id; the editor inserts the Markdown image token at the caret with default display size equal to the intrinsic size (clamped to the column width).
- **Inline resize:** clicking an image selects its token; corner handles are hit-tested in the overlay. Dragging updates `w`/`h` in the token (32 px min, editor column width max, aspect ratio locked unless Shift), rounded to integers, as one undoable command, saved with the note. Only the token's `w`/`h` change; the attachment row and bytes are never touched.
- **Rendering:** decoded attachment bytes are cached in an LRU by `attachment_id` as `egui::TextureHandle`; images are painted into their reserved rect using the galley's position, scaled to `w × h`.
- **Cleanup:** on permanent note deletion, emptying trash, and after saving a note whose image tokens were removed, delete `attachments` rows not referenced by any row in `note_attachments` (after recomputing the edited note's rows).

Alternative considered: native image widget as a separate block below the paragraph (simpler, but rejected because the user wants images inline within the note).

### 5. SQLite schema and repository

Single database at the OS app-data directory (`directories::ProjectDirs`, e.g. `~/.local/share/chillnote/chillnote.db`). Connection settings: `journal_mode=WAL`, `foreign_keys=ON`, `synchronous=NORMAL`. Schema version tracked with `PRAGMA user_version`; migrations are embedded SQL steps applied on startup in a transaction.

```sql
CREATE TABLE notes (
  id TEXT PRIMARY KEY,                    -- UUID v4
  kind TEXT NOT NULL CHECK (kind IN ('note','daily')),
  daily_date TEXT,                        -- 'YYYY-MM-DD' local date, NULL for regular notes
  title TEXT NOT NULL DEFAULT '',
  title_manual INTEGER NOT NULL DEFAULT 0,
  content TEXT NOT NULL DEFAULT '',       -- Markdown live-preview source
  plain_text TEXT NOT NULL DEFAULT '',
  pinned INTEGER NOT NULL DEFAULT 0,
  pinned_at INTEGER,
  created_at INTEGER NOT NULL,
  updated_at INTEGER NOT NULL,
  deleted_at INTEGER                      -- NULL = active, else trash timestamp
);
CREATE UNIQUE INDEX daily_active_unique ON notes(daily_date)
  WHERE kind = 'daily' AND deleted_at IS NULL;
CREATE INDEX notes_list ON notes(kind, deleted_at, pinned DESC, updated_at DESC);

CREATE TABLE attachments (
  id TEXT PRIMARY KEY,
  sha256 TEXT NOT NULL UNIQUE,
  mime TEXT NOT NULL,
  width INTEGER NOT NULL,                 -- intrinsic, <= 512
  height INTEGER NOT NULL,
  byte_size INTEGER NOT NULL,
  data BLOB NOT NULL,
  created_at INTEGER NOT NULL
);
CREATE TABLE note_attachments (
  note_id TEXT NOT NULL REFERENCES notes(id) ON DELETE CASCADE,
  attachment_id TEXT NOT NULL REFERENCES attachments(id) ON DELETE CASCADE,
  PRIMARY KEY (note_id, attachment_id)
);

CREATE TABLE note_tags (
  note_id TEXT NOT NULL REFERENCES notes(id) ON DELETE CASCADE,
  tag TEXT NOT NULL,
  PRIMARY KEY (note_id, tag)
);
CREATE TABLE note_links (
  note_id TEXT NOT NULL REFERENCES notes(id) ON DELETE CASCADE,
  target TEXT NOT NULL,                   -- normalized lowercase trimmed link target
  PRIMARY KEY (note_id, target)
);

CREATE VIRTUAL TABLE notes_fts USING fts5(
  title, plain_text,
  content='notes', content_rowid='rowid', tokenize='unicode61'
);
-- FTS sync triggers on notes insert/update/delete.

CREATE TABLE settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);
```

- **Titles:** regular notes derive the title on save when `title_manual = 0` (first non-empty line with Markdown markers/image tokens/link markup stripped, truncated to 80 chars, fallback `Untitled`); editing the title field sets `title_manual = 1`. Daily notes use the ISO date as title and ignore derivation.
- **Trash:** soft delete sets `deleted_at`. Permanent delete removes the row (cascades indices); attachments are then garbage-collected. Restoring a daily note whose date already has an active daily note merges the restored content into that active note and deletes the duplicate row (avoids violating the active-date unique index) while keeping both contents.
- **Daily creation:** opening a date with no active note creates an in-memory draft from the daily template; the row is inserted on the first substantive edit (or rollover insertion).
- **Save transaction:** update `notes`, recompute `plain_text`, `note_tags`, `note_links`, `note_attachments`, all in one transaction so the derived state is always consistent.

### 6. Search, tags, links, and tasks

- **Global search** queries `notes_fts` with `unicode61` tokenization; the user query is tokenized and each token turned into a prefix term (`"tok"*`) with FTS special characters stripped. Results join `notes` filtered by `deleted_at IS NULL`, ordered by relevance then `updated_at DESC`. Queries that tokenize to nothing fall back to a `LIKE` scan. Results include a snippet built from `plain_text` around the first match. Opening results maps to Notes mode or Daily mode + date.
- **Tags and links** are extracted from the parsed document at save time, skipping fenced code and inline code ranges. Tags match `#` preceded by start/whitespace/punctuation followed by Unicode alphanumerics, `_`, `-`; stored lowercase. Wiki-links match `[[...]]`, trimmed, normalized lowercase for the index; resolution matches active notes by case-insensitive title, choosing the most recently updated on duplicates; missing targets prompt to create a regular note. Backlinks query `note_links` joined to active source notes where `target = lower(current_title)` and source id differs. Renaming a title changes future resolution but does not rewrite existing links in V1.
- **All Tasks** scans parsed documents of all active notes (not FTS): each list item line with `[ ]`/`[x]` outside code blocks becomes a task entry `(note_id, line_index, source_byte_range, checked, text)`. The view groups by source note; toggling performs a targeted text edit on that note's buffer and saves immediately. Completed tasks are hidden unless the toggle is on.

### 7. Daily notes, template, and rollover

- Calendar state: viewed `(year, month)`, selected date, week starts Monday. Cell markers come from a query of active daily notes with non-empty content. "Today" uses the local date at click time.
- Template stored in `settings.daily_template` (default `# {{date}}\n\n`); `{{date}}` replaced with `YYYY-MM-DD`.
- **Rollover:** a `settings.last_rollover_date` guard ensures at most one rollover per local date. When today's daily note is opened and the guard is older than today, the repository runs one transaction:
  1. find the most recent earlier active daily note (`daily_date < today`) containing at least one unchecked task line outside code;
  2. extract its unchecked task lines (including continuation/indented sub-lines belonging to the item) and remove them from that note's content, re-saving its derived data;
  3. append the extracted block to today's note content (creating today's row from the template if needed, or merging with an existing draft) and save;
  4. set `last_rollover_date = today`.
- If today's note is an untouched template draft, rollover is the first substantive edit and persists it.

### 8. Export / import

JSON bundle (format version 1):

```json
{
  "format": "chillnote-export",
  "version": 1,
  "exported_at": "2026-12-17T10:00:00Z",
  "notes": [
    { "id": "...", "kind": "note", "daily_date": null, "title": "...", "content": "...",
      "pinned": true, "pinned_at": 1790000000, "created_at": 1790000000, "updated_at": 1790000000 }
  ],
  "attachments": [
    { "id": "...", "mime": "image/jpeg", "width": 512, "height": 256,
      "sha256": "...", "byte_size": 12345, "data_base64": "..." }
  ]
}
```

- Active notes only; attachments collected from their image tokens. The writer streams JSON so base64 data does not build a giant in-memory string.
- **Markdown ZIP:** `notes/<sanitized-title>.md` (collision suffix `-2`, `-3`, ...), `daily/YYYY-MM-DD.md`, `attachments/<attachment-uuid>.<ext>`; image tokens rewritten to relative links `attachments/<file>`.
- **Import (all modes):** read and validate entire file first (format, version ≤ 1, JSON shape, base64 decode, sha256 match), then run in a single SQLite transaction on a worker thread with UI input blocked.
  - *Merge:* fresh UUIDs for notes; same-date daily notes are combined into the existing active daily note (`existing + "\n\n---\n\n" + incoming`, or under a heading separator if empty); daily dates without an active note become daily notes; attachments reused when `sha256` matches, otherwise inserted; image tokens in content rewritten to the new/existing attachment ids; all derived indices and FTS updated.
  - *Replace:* after confirmation, delete all notes and attachments (cascades indices), then insert bundle data with fresh identifiers and rewritten image tokens; rebuild FTS; settings table untouched. Any error rolls back the transaction, leaving data intact.
- Export/import run on a worker thread using its own DB connection; UI disables conflicting actions until completion and reports success/failure via channel.

### 9. Application state, autosave, settings, and window

- `AppState` holds `mode`, view states, `EditorState`, `Repository`, background job channels, and toasts. UI functions emit `Action`s collected and applied after rendering to avoid borrow conflicts in immediate mode.
- **Autosave:** any buffer mutation marks the note dirty; a 500 ms debounce (checked each frame against `Instant`) triggers save; note/mode switches and window close flush immediately before changing context. Status indicator reads `saved`/`saving`/`error`.
- **Settings** stored in `settings` table: theme (`dark` default or `light`), `editor_font_size` (12–24, default 15), `sort_mode`, `daily_template`, `pane_ratio`, `window` geometry JSON, `last_rollover_date`. Initial window size/position is read before `run_native`; after startup, stored position is clamped to available monitors.
- **Shortcuts:** `Ctrl+N` new note, `Ctrl+K` search, `Ctrl+1` Notes mode, `Ctrl+2` Daily mode, `Ctrl+Z`/`Ctrl+Shift+Z`/`Ctrl+Y`, `Ctrl+B/I/U/E`, `Ctrl+Shift+X`, `Ctrl+S` force save, `Tab`/`Shift+Tab` list indent, `Esc` close overlays. Help view lists these.
- **Theme:** two `egui::Visuals` palettes and semantic color roles (text, muted, accent, code bg, quote bar, marker) plus typography scale; editor fonts and sizes derive from settings.

### 10. Testing strategy

- **Unit:** Markdown parser and source-range mapping, title derivation, tag/wiki-link/task extraction (including code exclusions), image fit calculation/resize/encode/alpha detection, rollover extraction, merge/replace planning, FTS query escaping, export serialization.
- **Integration (temp SQLite files):** migrations, save transaction derived-data consistency, trash/restore/cleanup, daily unique-date + restore merge, rollover once-per-day, search results, backlinks, export→clear→import round-trip, failed import rollback.
- **UI (egui_kittest):** notes layout/create/pin/trash, calendar navigation/markers, search overlay keyboard flow, settings persistence, shortcut help. Editor resize geometry and galley mapping tested with pure layout helpers where possible.
- **Fixtures:** large/small opaque/transparent images, EXIF-rotated JPEG, corrupt bytes, old export version.

## Risks / Trade-offs

- **Live-preview galley post-processing (hiding markers, atomic image/checkbox slots, cursor mapping)** is the riskiest part → Phase 0 spike validates cursor movement, selection across styles/images, IME, wrapping, scroll, and click hit-testing before other features depend on it. Fallback if full hiding is unstable: show markers in muted color on all lines (still rendered WYSIWYG styling) and keep images as atomic inline slots; specs would be adjusted with the user.
- **egui pre-1.0 API churn** → pin exact `egui`/`eframe` and `egui_kittest` versions in `Cargo.lock`; upgrade as a deliberate task with visual checks.
- **Clipboard image differences across X11/Wayland/macOS/Windows** → `arboard` first, manual test on Linux X11 and Wayland; decode/encode errors surface as toasts and never touch content.
- **Large paste/first-decode latency** → worker thread + placeholder; texture cache; test with 8K screenshots.
- **Overlay interaction conflicts (handles vs text selection vs scrolling)** → hit-test handles before forwarding pointer events; selection drag ignores handle zones; dedicated geometry tests.
- **Memory/size of JSON export with base64** → streaming writer/reader; attachments stored as BLOB in SQLite; base64 only at the boundary (and required by the export format per user requirement).
- **FTS/index drift** → all derived tables and FTS updated in the same transaction as the note; rebuild during import and migrations; tests assert consistency.
- **Surprise from moving tasks during rollover** → rollover is transactional, once per local date, preserves item text/order, and completed items stay; users can move items back manually (normal editing).
- **Title-based wiki-links break on rename / duplicate titles** → resolution picks most recently updated active note; V1 documents this limitation; link auto-updating is future work.
- **Off-thread DB work (export/import) concurrent with autosave** → UI disables editing during replace/merge import; worker uses its own connection; WAL allows readers, single writer serialized by SQLite busy timeout.

## Migration Plan

Greenfield project with no existing data. On startup, the app creates the app-data directory if needed, opens `chillnote.db`, and applies embedded migrations from `PRAGMA user_version` to the current version inside a transaction. Rollback for development is deleting the database file (documented for developers, not exposed in UI). Export bundles carry `version: 1`; future schema changes add migration steps and bump the export version while keeping import support for older versions.

## Open Questions

None that block implementation. Month/weekday label localization (English vs Indonesian) can be finalized during the calendar task without changing specs or architecture.
