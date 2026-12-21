# app-settings Specification

## Purpose

Defines user preferences that shape the editing environment, including appearance, typography, daily template, keyboard shortcut help, and remembered window and pane layout.

## Requirements

### Requirement: Users can choose a light or dark theme
The application SHALL provide a light and a dark theme setting, apply the chosen theme to the whole interface immediately, and remember the choice across restarts.

#### Scenario: Switching to dark theme
- **WHEN** the user selects the dark theme in settings
- **THEN** the interface switches to dark colors immediately and is still dark after restart

#### Scenario: Theme applies to editor and calendar
- **WHEN** a theme is active
- **THEN** the editor, note list, calendar, and dialogs all use that theme's colors

### Requirement: Users can change the editor font size
Settings SHALL provide an editor font size control within a defined range (minimum 12, maximum 24) that updates the editor text size immediately and persists across restarts.

#### Scenario: Increasing font size
- **WHEN** the user sets the editor font size to a larger value
- **THEN** editor text is displayed larger immediately and keeps that size after restart

#### Scenario: Font size is clamped to range
- **WHEN** the user attempts to set a font size below 12 or above 24
- **THEN** the value is clamped to the allowed range

### Requirement: Window and pane layout are remembered
The application SHALL remember the window size and position and the widths of the editor and list panes, and restore them on the next launch. If a restored window position lies outside all available displays, the window SHALL be placed on an available display.

#### Scenario: Restoring window size
- **WHEN** the user resizes the window, closes the application, and reopens it
- **THEN** the window opens with the same size

#### Scenario: Restoring pane widths
- **WHEN** the user adjusts the divider between editor and list and restarts the application
- **THEN** the panes reopen at the adjusted widths

#### Scenario: Off-screen position fallback
- **WHEN** the stored window position is not on any currently available display
- **THEN** the window opens at a visible position on an available display

### Requirement: Daily template is configurable
Settings SHALL provide a daily template editor whose value is saved and used as the starting content for new daily notes, supporting the `{{date}}` placeholder.

#### Scenario: Editing the daily template
- **WHEN** the user changes the daily template to a new multi-line text and opens a date with no daily note
- **THEN** the editor for that date shows the new template with `{{date}}` replaced by the date

#### Scenario: Template persists across restarts
- **WHEN** the user saves a daily template and restarts the application
- **THEN** the saved template is still present and used for new daily notes

### Requirement: Keyboard shortcut reference is available
The application SHALL provide a help view listing the keyboard shortcuts for note creation, search, format marks, undo/redo, saving, and mode switching.

#### Scenario: Opening the shortcut reference
- **WHEN** the user opens the shortcut help from the interface
- **THEN** a list of shortcuts with their actions is displayed and can be closed again
