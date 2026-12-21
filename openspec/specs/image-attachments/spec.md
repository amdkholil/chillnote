# image-attachments Specification

## Purpose

Defines how images pasted into notes are captured from the clipboard, compressed to a bounded size, stored as note attachments, and cleaned up when no longer referenced.

## Requirements

### Requirement: Pasting a clipboard image inserts it at the caret
When the clipboard contains an image and the editor has focus, pasting SHALL insert that image at the caret position as an inline image in the note, without inserting clipboard text.

#### Scenario: Pasting an image into a note
- **WHEN** the user copies a screenshot and presses `Ctrl+V` in the editor
- **THEN** the image appears inline at the caret position and becomes part of the note content

#### Scenario: Pasting an image between text
- **WHEN** the caret is between two words of a paragraph and the user pastes an image
- **THEN** the image is inserted at that position and the note content around it is preserved

### Requirement: Pasted images are downscaled to fit within 512 by 512 pixels
Pasted images SHALL be resized so that neither width nor height exceeds 512 pixels, preserving aspect ratio. Images already within 512 pixels in both dimensions MUST NOT be upscaled. Image orientation metadata SHALL be applied before storing so the stored pixels appear upright.

#### Scenario: Downscaling a large landscape image
- **WHEN** the user pastes a 1024x512 image
- **THEN** the stored image is 512x256 pixels

#### Scenario: Downscaling a large portrait image
- **WHEN** the user pastes a 600x1200 image
- **THEN** the stored image is 256x512 pixels

#### Scenario: Keeping a small image unchanged
- **WHEN** the user pastes a 200x100 image
- **THEN** the stored image remains 200x100 pixels

### Requirement: Pasted images are re-encoded and stored as attachments
Each pasted image SHALL be re-encoded before storage: images without transparency as JPEG and images with transparency as PNG. Each attachment SHALL record its bytes, media type, intrinsic width and height, checksum, and byte size, and SHALL remain available after restarting the application and when exported.

#### Scenario: Opaque image is stored as JPEG
- **WHEN** the user pastes an opaque PNG screenshot
- **THEN** the stored attachment is encoded as JPEG with intrinsic dimensions within the 512-pixel limit

#### Scenario: Transparent image keeps transparency
- **WHEN** the user pastes a PNG with transparent pixels
- **THEN** the stored attachment is encoded as PNG and transparency is preserved when displayed

#### Scenario: Attachment survives restart
- **WHEN** the user pastes an image, saves the note, and restarts the application
- **THEN** the image is still displayed in the note

### Requirement: Unreadable clipboard images fail without changing the note
If a clipboard image cannot be decoded or encoded, the application SHALL show a non-blocking error message and SHALL leave the note content unchanged.

#### Scenario: Corrupt clipboard image
- **WHEN** the clipboard advertises image data that cannot be decoded and the user pastes
- **THEN** an error notification is shown and the note content is unchanged

### Requirement: Unreferenced attachments are cleaned up
When a note is permanently deleted or trash is emptied, any attachment that is no longer referenced by any existing note SHALL be removed from storage. An attachment still referenced by at least one note MUST remain available.

#### Scenario: Removing an attachment after permanent deletion
- **WHEN** the user permanently deletes the only note containing an image
- **THEN** the attachment data for that image is removed from storage

#### Scenario: Shared attachment is retained
- **WHEN** an attachment is referenced by two notes and one of them is permanently deleted
- **THEN** the attachment remains available for the other note

#### Scenario: Removing an image from content
- **WHEN** the user deletes an image from a note and saves it, and no other note references that image
- **THEN** the unreferenced attachment becomes eligible for cleanup on the next cleanup pass
