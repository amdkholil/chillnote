# notes Specification

## Purpose

Defines how regular notes are created, edited, organized, saved, and recovered, including the two-pane layout with the note title list on the left and the editor on the right.

## Requirements

### Requirement: Notes view uses editor-left, list-right layout
In Notes mode the application SHALL show a list of note titles on the left and the note editor on the right, with the currently open note highlighted, and SHALL let the user switch between Notes mode and Daily Notes mode.

#### Scenario: Opening a note from the list
- **WHEN** the user clicks a note title in the left-hand list
- **THEN** the editor on the right loads that note's content and the clicked title is highlighted

#### Scenario: Switching modes
- **WHEN** the user switches from Daily Notes to Notes mode
- **THEN** the Notes layout is shown with the previously opened note selected

### Requirement: Users can create notes
The application SHALL let the user create a new note with a toolbar button or `Ctrl+N`, place it at the top of the list, and focus its editor.

#### Scenario: Creating a note
- **WHEN** the user presses `Ctrl+N`
- **THEN** a new empty note is created, selected, and ready for typing

### Requirement: Note titles are explicit but auto-derived until edited
Each note SHALL have an editable title. A new note whose title has not been set SHALL derive its title from the first non-empty content line with Markdown markers stripped, truncated to 80 characters, or be shown as "Untitled" when the content is empty. Once the user edits the title, auto-derivation MUST stop for that note.

#### Scenario: Title derived from first line
- **WHEN** a new note has no title and the user types `# Belanja bulanan` as its first line
- **THEN** the note appears in the list with the title `Belanja bulanan`

#### Scenario: Manual title is preserved
- **WHEN** the user sets a note title to `Rencana` and later edits the first line of the content
- **THEN** the title remains `Rencana`

### Requirement: Notes auto-save edits
The application SHALL save changes to the open note automatically within 500 ms of the last edit, and SHALL flush pending changes when switching notes, switching modes, or closing the window. A status indicator SHALL show whether changes are saved or still being saved.

#### Scenario: Indicating unsaved changes
- **WHEN** the user types in the editor
- **THEN** the status indicator shows a saving state and changes to a saved state once persistence completes

#### Scenario: Switching notes flushes pending edits
- **WHEN** the user types and immediately selects another note before the debounce interval elapses
- **THEN** the earlier note's edits are saved and are present when it is reopened

#### Scenario: Saved edits survive restart
- **WHEN** the user edits a note, sees the saved state, and restarts the application
- **THEN** the note contains the saved edits

### Requirement: Notes can be pinned and sorted
The application SHALL let the user pin or unpin a note. Pinned notes SHALL be listed before unpinned notes. The user SHALL be able to sort the list by last updated (default), creation date, or title, and pin state and sort choice SHALL persist across restarts.

#### Scenario: Pinning a note
- **WHEN** the user pins an older note
- **THEN** that note moves to the top section of the list and remains there after restart

#### Scenario: Sorting by title
- **WHEN** the user chooses title sorting
- **THEN** unpinned notes are ordered alphabetically by title after the pinned notes

### Requirement: Deleted notes go to trash and can be restored
Deleting a note SHALL move it to trash instead of removing it permanently. Trashed notes MUST NOT appear in the note list, search results, or the all-tasks view. The user SHALL be able to restore a trashed note or permanently delete it after confirmation.

#### Scenario: Moving a note to trash
- **WHEN** the user deletes the open note
- **THEN** the note disappears from the active list, appears in the trash view, and is excluded from search and task results

#### Scenario: Restoring a note
- **WHEN** the user restores a note from trash
- **THEN** the note returns to the active list with its content and pin state intact

#### Scenario: Permanently deleting a note
- **WHEN** the user confirms permanent deletion of a trashed note
- **THEN** the note is removed permanently and cannot be restored
