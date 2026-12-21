# rich-text-editor Specification

## Purpose

Defines the in-place rich-text editing experience for note content: rendered formatting, Markdown typing shortcuts, interactive checklists, and inline images that can be resized with the pointer.

## Requirements

### Requirement: Formatting is rendered in place
The editor SHALL render note content in a WYSIWYG style, displaying headings, bold, italic, underline, strikethrough, inline code, fenced code blocks, blockquotes, bullet lists, numbered lists, task lists, links, and horizontal rules as formatted output while editing.

#### Scenario: Heading is rendered without visible markers
- **WHEN** a line of content is a level-1 heading and the caret is on another line
- **THEN** the editor displays it as a larger heading without showing the leading `#` marker

#### Scenario: Markers are revealed on the active line
- **WHEN** the caret moves onto a formatted line
- **THEN** the editor shows the underlying Markdown markers for that line so the user can edit them

### Requirement: Formatting commands toggle marks on a selection
The editor SHALL provide toolbar controls and keyboard shortcuts (`Ctrl+B` bold, `Ctrl+I` italic, `Ctrl+U` underline, `Ctrl+E` inline code, `Ctrl+Shift+X` strikethrough) that apply or remove the corresponding mark on the selected text, and the toolbar SHALL indicate which marks are active at the caret.

#### Scenario: Applying bold to selected text
- **WHEN** the user selects a word and presses `Ctrl+B`
- **THEN** the word is displayed in bold and the bold toolbar control shows as active

#### Scenario: Removing an existing mark
- **WHEN** the user selects bold text and presses `Ctrl+B` again
- **THEN** the bold mark is removed from that text

### Requirement: Markdown input shortcuts convert blocks while typing
The editor SHALL convert line prefixes typed at the start of a line into the corresponding block: `#` through `######` for headings, `- ` or `* ` for bullet items, `1. ` for numbered items, `- [ ] ` for task items, `> ` for quotes, and triple backticks for code blocks.

#### Scenario: Typing a task prefix
- **WHEN** the user types `- [ ] ` at the start of an empty line
- **THEN** the line becomes an unchecked checklist item with an interactive checkbox and the prefix markers are replaced by the checkbox

#### Scenario: Continuing a list on Enter
- **WHEN** the caret is at the end of a bullet, numbered, or task item and the user presses Enter
- **THEN** a new item of the same type is created on the next line, with the same checked state only for task items where the new item starts unchecked

#### Scenario: Indenting list items
- **WHEN** the caret is in a list or task item and the user presses Tab or Shift+Tab
- **THEN** the item is indented or outdented by one level respectively

### Requirement: Checklists toggle directly in place
The editor SHALL display task list items with an interactive checkbox that toggles the item between checked and unchecked when clicked, without requiring the user to enter text-editing mode or edit the Markdown marker manually.

#### Scenario: Checking an item with the pointer
- **WHEN** the user clicks the checkbox of an unchecked task item
- **THEN** the item becomes checked, its text is shown with strikethrough styling, and the checked state is saved with the note

#### Scenario: Unchecking an item
- **WHEN** the user clicks the checkbox of a checked task item
- **THEN** the item becomes unchecked and its normal text styling is restored

### Requirement: Images are displayed inline and resize non-destructively
The editor SHALL display embedded images inline within the content flow at their stored display size. Clicking an image selects it and shows drag handles; dragging a corner handle SHALL change only the stored display width and height while preserving aspect ratio by default (Shift allows free resize), clamped to a 32 px minimum and the editor column width. Resizing MUST NOT re-encode or alter the stored image data.

#### Scenario: Displaying an image inline with surrounding text
- **WHEN** a note contains an image between two paragraphs
- **THEN** the editor displays the image within the content flow between the paragraphs at its stored display size

#### Scenario: Resizing an image with the pointer
- **WHEN** the user selects an image and drags a corner handle outward
- **THEN** the image is displayed larger, its aspect ratio is preserved, and the new display dimensions persist after leaving and reopening the note

#### Scenario: Stored image bytes remain unchanged after resize
- **WHEN** the user resizes an image and later exports the note
- **THEN** the exported attachment has the same intrinsic dimensions and bytes as before the resize

#### Scenario: Removing a selected image
- **WHEN** an image is selected and the user presses Delete or Backspace
- **THEN** the image is removed from the content and the surrounding text closes the gap

### Requirement: Undo and redo cover all document edits
The editor SHALL support undo and redo (`Ctrl+Z`, `Ctrl+Shift+Z`, and `Ctrl+Y`) for typing, formatting commands, Markdown conversions, checklist toggles, image removal, and image resizing.

#### Scenario: Undoing a checklist toggle
- **WHEN** the user checks an item and then presses `Ctrl+Z`
- **THEN** the item returns to unchecked

#### Scenario: Undoing an image resize
- **WHEN** the user resizes an image and then presses `Ctrl+Z`
- **THEN** the image returns to its previous display size

### Requirement: Regular links open in the system browser
The editor SHALL make external links clickable while allowing normal text editing around them.

#### Scenario: Opening an external link
- **WHEN** the user clicks a rendered external link
- **THEN** the target URL is opened in the operating system's default browser
