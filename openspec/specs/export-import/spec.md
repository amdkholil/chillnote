# export-import Specification

## Purpose

Defines exporting notes, daily notes, and image attachments to portable files and importing them back with safe merge and replace behaviors.

## Requirements

### Requirement: Export produces a versioned JSON bundle with base64 images
The application SHALL export all active notes and daily notes, including titles, content, timestamps, pin state, and daily dates, into a single JSON file that records a format identifier and schema version. The bundle SHALL include every attachment referenced by those notes with its data encoded as base64, and MUST exclude trashed notes.

#### Scenario: Exporting notes with images
- **WHEN** the user exports to JSON and an active note contains an image
- **THEN** the exported file contains the note and the image attachment encoded as base64

#### Scenario: Trashed notes are not exported
- **WHEN** a note is in trash at export time
- **THEN** the exported JSON bundle does not contain that note

#### Scenario: Export file is self-contained
- **WHEN** the exported JSON file is copied to another machine without the original database
- **THEN** it still contains all data needed to restore the exported notes and images

### Requirement: Export produces a Markdown archive
The application SHALL also be able to export active notes as a ZIP archive containing one Markdown file per note, daily notes under a `daily/` folder named by date, and referenced images under an `attachments/` folder, with image references rewritten to relative paths.

#### Scenario: Exporting Markdown archive
- **WHEN** the user exports Markdown and a note contains an image
- **THEN** the archive contains the note as a `.md` file, the image under `attachments/`, and the note's image reference points to the relative attachment path

#### Scenario: Daily notes are grouped
- **WHEN** daily notes are included in the Markdown export
- **THEN** each daily note is placed in the `daily/` folder with a filename based on its date

### Requirement: Import validates the bundle before changing data
Importing a JSON bundle SHALL validate the format identifier, schema version, and file integrity before modifying stored data. A malformed file or a bundle from an unsupported newer version SHALL be rejected with an error message and MUST leave all existing data unchanged.

#### Scenario: Rejecting a corrupt file
- **WHEN** the user selects a file that is not a valid export bundle
- **THEN** an error message is shown and no notes, daily notes, or attachments are changed

#### Scenario: Rejecting an unsupported version
- **WHEN** the user selects a bundle whose schema version is newer than the application supports
- **THEN** an error message is shown and existing data is unchanged

### Requirement: Merge import preserves existing data
In merge mode, import SHALL add imported regular notes as new notes without overwriting existing notes, reuse existing attachments whose checksum matches and otherwise add them, and combine imported daily notes into existing daily notes for the same date without losing either content. Imported notes SHALL receive new identifiers so they cannot conflict with existing notes.

#### Scenario: Merging notes without overwriting
- **WHEN** the database already contains a note and the user imports a bundle containing a note with the same identifier
- **THEN** the existing note is unchanged and the imported note is added as a separate note

#### Scenario: Merging a daily note for an existing date
- **WHEN** the database already has a daily note for 2026-12-17 and the bundle also contains a daily note for 2026-12-17
- **THEN** both contents are preserved in the daily note for 2026-12-17

#### Scenario: Reusing duplicate attachment data
- **WHEN** an imported attachment has the same checksum as an existing attachment
- **THEN** the existing attachment data is reused and no duplicate is stored

### Requirement: Replace import requires confirmation and is atomic
In replace mode, after explicit user confirmation, the application SHALL remove existing notes, daily notes, trash, and attachments and replace them with the contents of the bundle. If any step fails, the stored data MUST remain as it was before the import. Replace import MUST NOT change application settings.

#### Scenario: Replacing all data
- **WHEN** the user confirms replace import of a valid bundle
- **THEN** previously existing notes and attachments are gone and the bundle's notes, daily notes, and attachments are present

#### Scenario: Failed replace leaves data intact
- **WHEN** replace import fails partway through
- **THEN** all notes, daily notes, and attachments remain as they were before the import began

### Requirement: Export and import round-trip preserves the library
Exporting to JSON and importing that bundle into an empty library SHALL reproduce note titles, content, daily dates, pin states, checklist states, and inline images with their stored display dimensions.

#### Scenario: Round-trip to an empty library
- **WHEN** a library is exported to JSON, the data is cleared, and the bundle is imported
- **THEN** all exported notes, daily notes, pins, checklist states, and images with their display dimensions are restored
