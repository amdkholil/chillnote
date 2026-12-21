# daily-notes Specification

## Purpose

Defines calendar-driven daily journaling: navigating months, opening the note attached to a date, seeing which dates contain notes, applying a daily template, and moving unfinished tasks forward.

## Requirements

### Requirement: Daily notes view shows a monthly calendar
Daily Notes mode SHALL display a one-month calendar with previous-month and next-month arrow buttons, a "Today" button, and weekday columns starting on Monday. Clicking a date SHALL open that date's note in the editor beside the calendar.

#### Scenario: Navigating to the previous month
- **WHEN** the user clicks the previous-month arrow
- **THEN** the calendar shows the preceding month and its dates

#### Scenario: Returning to today
- **WHEN** the user has navigated to another month and clicks "Today"
- **THEN** the calendar returns to the month containing today's local date and today's daily note is opened

#### Scenario: Opening a date
- **WHEN** the user clicks a date in the calendar
- **THEN** the selected date is highlighted and the editor shows the daily note for that date

### Requirement: Each date has at most one daily note
The application SHALL associate daily notes with a local calendar date (`YYYY-MM-DD`), store at most one active daily note per date, and reopen the same note whenever that date is selected again.

#### Scenario: Reopening a date
- **WHEN** the user writes content on a date, selects another date, and later selects the first date again
- **THEN** the editor shows the content previously written for that date

#### Scenario: Same date after restart
- **WHEN** the user restarts the application and selects a date that already has a daily note
- **THEN** the existing note for that date is loaded

### Requirement: Calendar marks dates that contain notes
The calendar SHALL show a visual marker on every date that has a persisted, non-empty, non-trashed daily note. The marker SHALL appear or disappear as soon as the note is saved, emptied, trashed, or restored.

#### Scenario: Marker appears after first save
- **WHEN** the user writes content in an empty daily note and the note is saved
- **THEN** that date displays a marker in the calendar

#### Scenario: Marker disappears when note is trashed
- **WHEN** the user moves a daily note to trash
- **THEN** that date no longer displays a marker

### Requirement: New daily notes start from a daily template
New daily notes SHALL start from the daily template configured in settings, with each `{{date}}` placeholder replaced by the date in `YYYY-MM-DD` form. A daily note produced only by the template SHALL NOT be persisted and SHALL NOT show a calendar marker until the user edits it.

#### Scenario: Applying the template
- **WHEN** the user opens a date with no existing daily note and the template is `# {{date}}`
- **THEN** the editor shows `# 2026-12-17` for that date

#### Scenario: Untouched template is not saved
- **WHEN** the user opens an empty date showing the template and leaves without editing
- **THEN** no daily note is persisted and the calendar shows no marker for that date

### Requirement: Unfinished tasks roll over to today
On the first opening of today's daily note each local day, the application SHALL move unfinished checklist items from the most recent earlier daily note that has unfinished items into today's daily note, removing them from the source note and preserving their text and order. Completed items MUST remain in the source note. The rollover for a given date MUST happen at most once.

#### Scenario: Moving unfinished tasks
- **WHEN** yesterday's daily note has two checked items and one unchecked item, and today's daily note is opened for the first time
- **THEN** the unchecked item is removed from yesterday's note and added as an unchecked item in today's note, while the two checked items stay in yesterday's note

#### Scenario: Rollover happens once
- **WHEN** the user reopens today's daily note later the same day
- **THEN** no additional items are moved or duplicated

#### Scenario: No unfinished tasks
- **WHEN** the most recent earlier daily note has no unfinished checklist items
- **THEN** today's daily note is unchanged and no tasks are moved

### Requirement: Daily notes support trash and restore
A daily note SHALL be removable to trash and restorable like a regular note, and its calendar marker and task-overview entries SHALL follow the same trash rules.

#### Scenario: Restoring a trashed daily note
- **WHEN** the user restores a trashed daily note
- **THEN** the date's content returns and its calendar marker reappears
