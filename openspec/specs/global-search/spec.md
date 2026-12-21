# global-search Specification

## Purpose

Defines keyboard-driven full-text search across regular notes and daily notes so users can quickly find and open any active note.

## Requirements

### Requirement: Ctrl+K opens global search
Pressing `Ctrl+K` SHALL open a search overlay from anywhere in the application, with the search field focused and ready for typing.

#### Scenario: Opening search from the editor
- **WHEN** the user presses `Ctrl+K` while editing a note
- **THEN** the search overlay opens and keyboard input goes to the search field

### Requirement: Search matches titles and content of active notes
Search SHALL match the query case-insensitively against note titles and plain text content of all active regular notes and daily notes, using word-prefix matching, and SHALL exclude trashed notes. Results SHALL show the title, whether it is a regular or daily note, and a short text snippet around the match.

#### Scenario: Finding a note by content
- **WHEN** the user types a word that appears only in the body of a note
- **THEN** that note appears in the results with a snippet containing the matched text

#### Scenario: Matching a word prefix
- **WHEN** the user types the beginning of a word present in a note
- **THEN** that note is included in the results

#### Scenario: Trashed notes are excluded
- **WHEN** a note matching the query has been moved to trash
- **THEN** it does not appear in the results

### Requirement: Search results update while typing
The result list SHALL refresh as the user types, without requiring a separate submit action, and SHALL reflect saved edits.

#### Scenario: Refining the query
- **WHEN** the user extends the query with additional characters
- **THEN** the results update to match the refined query

### Requirement: Search supports keyboard navigation and opening
The user SHALL be able to move through results with the Up and Down arrow keys, open the highlighted result with Enter, or click a result with the pointer. Opening a result SHALL show the note in the appropriate mode and close the overlay. Pressing Escape SHALL close the overlay without changing the open note.

#### Scenario: Opening a result with Enter
- **WHEN** the user types a query and presses Enter on a highlighted regular note result
- **THEN** the overlay closes and Notes mode opens that note

#### Scenario: Opening a daily note result
- **WHEN** the user opens a highlight that belongs to a daily note
- **THEN** Daily Notes mode opens on that note's date with the note displayed

#### Scenario: Closing search without opening
- **WHEN** the user presses Escape while the search overlay is open
- **THEN** the overlay closes and the previously open note remains displayed

### Requirement: Search handles empty and unmatched queries
With an empty query the overlay SHALL show recently updated notes. When no notes match the query the overlay SHALL show a clear no-results message.

#### Scenario: Empty query shows recent notes
- **WHEN** the overlay opens with no query typed
- **THEN** recently updated active notes are listed

#### Scenario: Query with no matches
- **WHEN** the user types a query that matches no active note
- **THEN** the overlay displays a no-results message
