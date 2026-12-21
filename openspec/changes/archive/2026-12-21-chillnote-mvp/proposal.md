# Proposal

## Why

There is no local-first, distraction-free note-taking app in this workspace yet. We want a native Rust desktop app for personal notes and daily journaling that works offline, supports rich-text editing with inline images, and keeps all data in a single SQLite database that can be exported and imported. The UI framework is egui because it already provides text-editing fundamentals (caret, selection, IME, undo, wrapping) that would otherwise have to be rebuilt from scratch.

## What Changes

- Scaffold a new Rust desktop application using **egui/eframe** with two primary modes: **Notes** and **Daily Notes**.
- **Notes mode**: editor on the left, note title list on the right; create, edit, pin, sort, soft-delete (trash), restore, and auto-save notes.
- **Rich-text editor** (WYSIWYG Markdown live-preview style): headings, bold, italic, underline, strikethrough, inline code, code blocks, blockquotes, bullet/numbered/task lists, links, horizontal rules, Markdown input shortcuts, and interactive checklists that toggle directly in place.
- **Images**: paste from clipboard, automatically downscale to fit within 512x512 preserving aspect ratio, re-encode, store as attachment data, display inline within the note flow, and resize visually with drag handles without re-encoding the stored image.
- **Daily notes**: month calendar with previous/next month arrows, "Today" button, markers on dates containing notes, click a date to open its daily note, daily template, and rollover/move of unfinished checklist items to the current day.
- **SQLite storage** with migrations, FTS5 full-text search (Ctrl+K), tags, wiki-links with backlinks, and a cross-note "All Tasks" view.
- **Export/import**: versioned JSON bundle with base64 attachments (merge or replace), plus Markdown zip export; scheduled auto-backup and version history are deferred to backlog.
- **Settings**: dark/light theme, font size, remembered window size and pane widths.
- **Backlog (not in V1)**: global quick-capture hotkey with tray/single-instance, note version history, scheduled auto-backup.

## Capabilities

### New Capabilities

- `rich-text-editor`: formatting marks and block types, WYSIWYG rendering, Markdown input shortcuts, interactive checklists, and inline images with drag-resize.
- `notes`: note lifecycle (create, auto-save, pin, sort, trash/restore), title list pane, and editor/list layout.
- `daily-notes`: monthly calendar navigation, per-date notes, date markers, daily template, and unfinished-task rollover.
- `image-attachments`: clipboard image paste, 512x512 fit compression, re-encoding, storage, and orphan cleanup.
- `global-search`: full-text search across notes and daily notes with keyboard-driven quick open.
- `tags-and-links`: inline `#tags` with filtering, `[[wiki-links]]` between notes, and backlink listing.
- `task-overview`: aggregated "All Tasks" view of open checklists across notes and daily notes.
- `export-import`: versioned JSON export/import with base64 images, merge/replace modes, and Markdown zip export.
- `app-settings`: theme, font size, window/pane state persistence, and keyboard shortcut reference.

### Modified Capabilities

None (new project; no existing capabilities).

## Impact

- New application crate and source tree (workspace currently contains only OpenSpec files).
- Dependencies: `eframe`/`egui` (0.38+), `rusqlite` with bundled SQLite + FTS5, `serde`/`serde_json`, `chrono`, `image`, `arboard` (clipboard), `base64`, `sha2`, `directories` (app data paths), `zip` (Markdown export), plus test/dev crates as needed.
- Requires Rust >= 1.95 (rustup stable 1.100.1 is available on this machine).
- Local data stored under the OS app-data directory as a single SQLite database (`chillnote.db`).
- No network services; fully offline.
- Out of scope for V1: mobile/web targets, cloud sync, collaboration, scripting/plugins, table editing, math equations, PDF export.
