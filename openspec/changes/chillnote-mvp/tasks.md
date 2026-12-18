# Tasks

## 1. Setup and editor spike

- [x] 1.1 Initialize a binary Cargo package `chillnote` with dependencies from design.md and `rust-toolchain.toml` pinned to stable; verify `cargo check` passes on Rust 1.100.1
- [x] 1.2 Create module skeleton (`app`, `domain`, `editor`, `storage`, `views`, `theme`, `shortcuts`) and a minimal eframe window; verify `cargo run` opens a window with placeholder Notes/Daily mode labels
- [x] 1.3 Build the Markdown parse model with source byte ranges (blocks and inline spans, fenced-code tracking); verify unit tests cover headings, marks, lists, tasks, images, tags, wiki-links, and code exclusions
- [x] 1.4 Spike: render live preview through a custom `TextEdit` layouter that styles spans and hides markers on inactive lines while showing them on the active line; verify unit tests for span mapping and a manual check of typing, selection, IME, and scrolling
- [x] 1.5 Spike: reserve an atomic inline slot in the galley for an image token and overlay a paintable rect with drag handles; verify clicking selects it, dragging changes its stored token size, and text selection around it still works (record fallback in design.md if unstable)
- [x] 1.6 Spike: overlay an interactive checkbox for task items and toggle the underlying `[ ]`/`[x]` marker on click; verify clicking toggles without breaking caret placement or undo

## 2. Storage and domain

- [x] 2.1 Implement embedded SQLite migrations creating `notes`, `attachments`, `note_attachments`, `note_tags`, `note_links`, `settings`, and `notes_fts` with sync triggers; verify a migration test on a temp database reports the expected `user_version` and tables
- [x] 2.2 Implement derived-content extraction (plain text, lowercase tags, normalized wiki-link targets, referenced attachment ids) skipping code ranges; verify unit tests for each extractor
- [x] 2.3 Implement repository note create/load/save with a single transaction updating derived tables and FTS; verify integration tests assert index and FTS consistency after edits
- [x] 2.4 Implement note title derivation and manual-title flag (`title_manual`); verify tests cover first-line derivation, marker stripping, 80-char truncation, `Untitled`, and manual title preservation
- [x] 2.5 Implement soft delete, restore, permanent delete, empty trash, and unreferenced-attachment cleanup including daily-note restore merge on active-date conflict; verify integration tests for each path
- [x] 2.6 Implement settings repository with defaults (theme dark, font size 15, template `# {{date}}`, sort mode, pane ratio, window geometry, rollover guard); verify round-trip and validation tests

## 3. Rich-text editor

- [x] 3.1 Implement `EditorState` with buffer, selection/caret integration, `EditorCommand` application, and coalesced undo/redo snapshots; verify unit tests for text edits, grouping, undo, and redo
- [x] 3.2 Implement live-preview rendering for headings, bold, italic, underline, strikethrough, inline code, code blocks, quotes, bullet/numbered/task lists, links, and horizontal rules with layout caching; verify unit tests for layout inputs and a manual visual check of each format
- [x] 3.3 Wire formatting toolbar controls and `Ctrl+B/I/U/E/Shift+X` commands with active-mark indication; verify command tests toggle marks on selections and a manual check confirms toolbar state follows the caret
- [x] 3.4 Implement Markdown input shortcuts (`# `, `- `, `1. `, `- [ ] `, `> `, triple backticks), Enter list continuation, and Tab/Shift+Tab indent; verify unit tests for each conversion and manual typing checks
- [x] 3.5 Wire interactive checkboxes to toggle task items as single undoable commands; verify clicking a checkbox changes the saved Markdown, undo restores it, and the task-overview index reflects the change
- [x] 3.6 Implement external link click handling through a small opener abstraction; verify a unit test confirms the URL is passed for a rendered link and clicking does not move the caret into the link text

## 4. Image attachments

- [x] 4.1 Implement the image pipeline (EXIF orientation, fit within 512x512 without upscaling, alpha detection, JPEG/PNG encode, sha256); verify tests with landscape, portrait, small, opaque, transparent, and rotated fixtures
- [x] 4.2 Implement background image worker and clipboard paste (`arboard`) with placeholder insertion and decode-error toast; verify tests using injected image bytes and a manual paste check on the current Linux display server
- [x] 4.3 Render attachments inline via cached textures with selection, drag-resize (aspect lock unless Shift, 32 px minimum, column-width maximum), deletion, and undo; verify geometry helper tests plus a manual resize-and-restart check
- [x] 4.4 Link attachments to notes on save and garbage-collect unreferenced attachments after image removal or permanent note deletion; verify integration tests including shared-attachment retention

## 5. Notes views and app shell

- [x] 5.1 Build the Notes layout with editor on the left, note title list on the right, selection highlight, and Notes/Daily mode switching; verify an `egui_kittest` test or manual checklist confirms selecting a title loads it and switching modes preserves selection
- [x] 5.2 Implement note creation (`Ctrl+N`), inline title editing, pin/unpin, and sort modes (updated, created, title) with persistence; verify repository tests and a UI check that pinned notes stay first after restart
- [x] 5.3 Implement 500 ms debounced autosave, flush on note/mode switch and window close, and the saved/saving/error indicator; verify tests with a controllable clock and an integration test that switching notes immediately preserves edits
- [x] 5.4 Implement trash view with restore, permanent-delete confirmation, and empty-trash actions; verify UI state tests and a manual check that trashed notes disappear from lists, search, and tasks
- [x] 5.5 Implement window size/position and pane-ratio persistence with off-screen clamping; verify clamp helper tests and a manual restart check of restored geometry

## 6. Daily notes

- [x] 6.1 Build the month calendar (Monday first, previous/next arrows, Today button, date selection) with pure calendar date helpers; verify helper tests for month boundaries, leap years, and week layout plus a UI navigation check
- [x] 6.2 Implement daily note opening with template draft substitution, persist-on-first-edit, and calendar marker queries/updates; verify integration tests for template text, untouched-draft non-persistence, and marker add/remove
- [x] 6.3 Implement rollover of unfinished checklist items from the most recent earlier daily note into today's note, once per local date, in one transaction; verify integration tests for moving items, keeping completed items, idempotence, and no-op when nothing is unfinished
- [x] 6.4 Connect daily note trash/restore and task-overview exclusion to the calendar; verify a test that trashing removes the marker and restoring brings it back

## 7. Search, tags, links, and tasks

- [x] 7.1 Implement FTS5 query building (token prefix terms, special-character escaping, title/content match, snippets, fallback for non-token queries) excluding trash; verify repository tests for word, prefix, case-insensitive, empty, and unmatched queries
- [x] 7.2 Build the `Ctrl+K` search overlay with debounced updates, recent notes on empty query, keyboard navigation, Enter to open, and Escape to close; verify with `egui_kittest` or a manual keyboard checklist covering regular and daily results
- [x] 7.3 Implement the tag list, click-to-filter notes, clear filter, and exclusion of tags only present on trashed notes; verify repository/UI tests
- [x] 7.4 Implement wiki-link interaction (open matching note, create missing target after confirmation) and the backlinks panel for the open note; verify tests for case-insensitive resolution, daily targets, backlink updates after save, and exclusion of trashed sources
- [x] 7.5 Implement the All Tasks view grouped by source with completion toggle, completed-items toggle, source navigation, and code/trash exclusion; verify integration tests for collecting, completing, unchecking, and source opening

## 8. Export and import

- [x] 8.1 Implement streaming JSON bundle export for active notes and referenced attachments with base64 data and format/version header; verify tests parse the output and assert schema fields, base64 payload, and exclusion of trash
- [x] 8.2 Implement Markdown ZIP export with sanitized unique note filenames, `daily/YYYY-MM-DD.md`, `attachments/` files, and rewritten relative image links; verify a test unzips the archive and checks paths and link targets
- [x] 8.3 Implement bundle validation (format, version, base64, checksum) and transactional merge/replace import with fresh note IDs, attachment dedupe by checksum, image-token rewriting, existing-date daily merge, FTS rebuild, and rollback on failure; verify integration tests for round-trip, merge conflicts, replace, and rollback
- [x] 8.4 Wire export/import UI with file dialogs, replace confirmation, background worker, and progress/error reporting; verify state tests for dialogs/confirmation and a manual export-import check with images

## 9. Settings, shortcuts, and integration verification

- [x] 9.1 Build the settings view for theme (light/dark), editor font size (12–24 clamped), daily template, and shortcut reference; verify persistence tests and a manual restart check for each setting
- [x] 9.2 Wire global shortcuts (`Ctrl+1`/`Ctrl+2`, `Ctrl+S`, `Ctrl+K`, `Ctrl+N`, overlay Escape) and verify they match the shortcut reference entries and behave correctly from both modes
- [x] 9.3 Integration check: run `cargo fmt --check`, `cargo clippy` if available, and the full `cargo test` suite; verify all pass
- [x] 9.4 Integration check: perform an end-to-end manual pass covering create/edit/format/checklist/image resize, pin/trash/restore, daily calendar/template/rollover, search, tag filter, wiki-link/backlinks, All Tasks, settings, and JSON export→replace-import round-trip; fix any regressions found
- [x] 9.5 Document build, run, test commands, data file location, shortcuts, and export bundle format in `README.md`; verify the documented commands work as written

## Workflow follow-up

- Archive the change after implementation and verification are complete.
- Confirm archived specs appear under `openspec/specs/` and the change is recorded in the archive.
