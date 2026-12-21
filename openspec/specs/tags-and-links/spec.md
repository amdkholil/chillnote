# tags-and-links Specification

## Purpose

Defines inline tags for filtering notes and wiki-style links for connecting notes and daily notes, including backlink discovery.

## Requirements

### Requirement: Inline tags are recognized and indexed
The application SHALL recognize tags written as `#` followed by letters, digits, hyphens, or underscores, excluding occurrences inside code blocks and inline code. Tags SHALL be normalized to lowercase and indexed for each note when the note is saved.

#### Scenario: Recognizing a tag
- **WHEN** a note contains `#alpha` outside code and the note is saved
- **THEN** the tag `alpha` is associated with that note in the tag list

#### Scenario: Ignoring tags inside code
- **WHEN** `#notatag` appears only inside a fenced code block or inline code
- **THEN** it is not added to the tag list

#### Scenario: Removing a tag
- **WHEN** the user removes the last `#alpha` occurrence from a note and the note is saved
- **THEN** `alpha` is no longer associated with that note

### Requirement: Tag list filters the notes view
The application SHALL show a list of tags present in active notes. Clicking a tag SHALL filter the note list to active notes that carry that tag, and clearing the filter SHALL restore the full active note list.

#### Scenario: Filtering by tag
- **WHEN** the user clicks tag `alpha`
- **THEN** the Notes list shows only active notes tagged `alpha` and indicates the active filter

#### Scenario: Clearing the tag filter
- **WHEN** the user clears the active `alpha` filter
- **THEN** the Notes list shows all active notes again

#### Scenario: Trashed notes are not listed under tags
- **WHEN** the only note carrying tag `alpha` is moved to trash
- **THEN** `alpha` is no longer offered from active notes

### Requirement: Wiki-links open or create target notes
Text of the form `[[Title]]` outside code SHALL be rendered as an interactive link to the active note whose title matches `Title` case-insensitively (trimmed). Activating a link to an existing note SHALL open that note; activating a link with no matching active note SHALL offer to create a new note with that title.

#### Scenario: Following a link to an existing note
- **WHEN** the user clicks `[[Belanja]]` and an active note titled `belanja` exists
- **THEN** that note opens

#### Scenario: Following a link to a missing note
- **WHEN** the user clicks `[[Ide liburan]]` and no active note has that title
- **THEN** the application offers to create a new note titled `Ide liburan` and opens it if confirmed

#### Scenario: Link to a daily note
- **WHEN** the user clicks `[[2026-12-17]]` and a daily note for that date exists
- **THEN** Daily Notes mode opens the daily note for 2026-12-17

### Requirement: Backlinks are listed for the current note
For the note currently open in the editor, the application SHALL show a list of active notes and daily notes whose content contains a wiki-link whose target matches the current note's title case-insensitively. The list SHALL exclude the note itself and trashed notes and SHALL update after edits are saved.

#### Scenario: Viewing backlinks
- **WHEN** note `Belanja` is open and note `Rencana` contains `[[Belanja]]`
- **THEN** `Rencana` appears in the backlinks list for `Belanja`

#### Scenario: Backlink source is trashed
- **WHEN** the note containing `[[Belanja]]` is moved to trash
- **THEN** it no longer appears in the backlinks list for `Belanja`

#### Scenario: Backlink added by editing
- **WHEN** the user adds `[[Belanja]]` to another note and the note is saved
- **THEN** that note appears in `Belanja`'s backlinks list
