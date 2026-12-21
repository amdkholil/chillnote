# task-overview Specification

## Purpose

Defines the cross-note task overview that collects checklist items from notes and daily notes so users can review and complete tasks in one place.

## Requirements

### Requirement: All Tasks view lists unfinished checklist items from all active notes
The application SHALL provide an All Tasks view listing every unchecked checklist item from all active regular notes and daily notes, grouped by source note, with the source title or date shown for each group.

#### Scenario: Tasks from multiple notes are collected
- **WHEN** one regular note and one daily note each contain an unchecked checklist item and the user opens All Tasks
- **THEN** both items are listed, each under its source note

#### Scenario: Checked items are hidden by default
- **WHEN** a note contains only checked checklist items
- **THEN** those items are not shown in the default unfinished list

#### Scenario: Trashed notes are excluded from All Tasks
- **WHEN** a note containing an unchecked item is moved to trash
- **THEN** that item no longer appears in All Tasks

### Requirement: Tasks can be completed from the All Tasks view
Toggling a task's checkbox in the All Tasks view SHALL mark it completed in its source note, persist the change immediately, and remove it from the unfinished list unless completed items are being shown.

#### Scenario: Completing a task from the overview
- **WHEN** the user checks an item in All Tasks
- **THEN** the item becomes checked in the source note, the change is saved, and the item leaves the unfinished list

#### Scenario: Completion is visible in the source note
- **WHEN** the user completes a task in All Tasks and opens the source note
- **THEN** the corresponding checklist item is shown as checked

### Requirement: Completed tasks can be reviewed
The All Tasks view SHALL provide a toggle to show or hide completed checklist items alongside unfinished ones.

#### Scenario: Showing completed tasks
- **WHEN** the user enables the completed-tasks toggle
- **THEN** completed checklist items are listed with their checked state

#### Scenario: Unchecking a completed task
- **WHEN** the user unchecks a completed item while completed tasks are shown
- **THEN** the item becomes unchecked in the source note and is saved

### Requirement: Tasks link back to their source note
Activating a task's source SHALL open the note or daily note that contains it.

#### Scenario: Opening a regular note from a task
- **WHEN** the user clicks the source of a task belonging to a regular note
- **THEN** Notes mode opens that note

#### Scenario: Opening a daily note from a task
- **WHEN** the user clicks the source of a task belonging to a daily note
- **THEN** Daily Notes mode opens that date's daily note

### Requirement: Checklist-like text inside code is not treated as tasks
Task collection SHALL ignore lines inside fenced code blocks and inline code, even when they use `- [ ]` or `- [x]` syntax.

#### Scenario: Task syntax inside a code block
- **WHEN** a note contains `- [ ]` only inside a fenced code block
- **THEN** no task from that line appears in All Tasks
