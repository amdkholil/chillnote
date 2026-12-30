//! UI views: Swiss-modern, calm and functional workspace.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use chrono::{DateTime, Datelike, Local};
use egui::{
    pos2, vec2, Align, Align2, Button, Color32, ComboBox, Context, CornerRadius, FontFamily,
    FontId, Frame, Key, Label, Layout, Margin, Modifiers, Order, RichText, ScrollArea, Sense,
    Slider, Stroke, StrokeKind, TextEdit, Ui,
};

use crate::app::{AppMode, AppState, ConfirmAction};
use crate::domain::calendar::{
    long_date_label, month_grid, month_label, next_month, prev_month, today_local,
};
use crate::domain::markdown::parse_document;
use crate::domain::{NoteKind, SortMode, TaskEntry, ThemeMode};
use crate::editor::commands::{apply_block_style, BlockStyle, MarkKind};
use crate::editor::view::current_selection_bytes;
use crate::editor::{EditorCommand, EditorEvents};
use crate::icons::{Icon, Icons};
use crate::storage::export::ImportMode;
use crate::theme::Palette;

fn fmt_timestamp(ts: i64) -> String {
    DateTime::from_timestamp(ts, 0)
        .map(|dt| {
            dt.with_timezone(&Local)
                .format("%d/%m/%Y %H:%M")
                .to_string()
        })
        .unwrap_or_default()
}

fn panel_card(p: &Palette) -> Frame {
    Frame::NONE
        .fill(p.card)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::same(18))
}

pub fn top_bar(ui: &mut Ui, app: &mut AppState) {
    let p = app.palette;
    let s = app.s;
    ui.horizontal_centered(|ui| {
        // Minimal vector icon: a rounded note tile with two short lines.
        // No texture allocation or image decode needed for the app bar.
        let (icon_rect, _) = ui.allocate_exact_size(vec2(18.0, 18.0), egui::Sense::hover());
        let icon = icon_rect.shrink(1.0);
        ui.painter().rect(
            icon,
            egui::CornerRadius::same(4),
            Color32::TRANSPARENT,
            Stroke::new(1.5, p.accent),
            StrokeKind::Inside,
        );
        ui.painter().line_segment(
            [
                pos2(icon.left() + 4.0, icon.top() + 6.0),
                pos2(icon.right() - 4.0, icon.top() + 6.0),
            ],
            Stroke::new(1.4, p.accent),
        );
        ui.painter().line_segment(
            [
                pos2(icon.left() + 4.0, icon.top() + 10.0),
                pos2(icon.right() - 7.0, icon.top() + 10.0),
            ],
            Stroke::new(1.4, p.gold),
        );
        ui.add_space(8.0);
        let tabs = [
            (AppMode::Notes, Icon::Notes, s.tab_notes),
            (AppMode::Daily, Icon::Calendar, s.tab_daily),
            (AppMode::Tasks, Icon::Tasks, s.tab_tasks),
            (AppMode::Trash, Icon::Trash, s.tab_trash),
        ];
        let current_mode = app.mode;
        let mut switch_to = None;
        for (mode, icon, label) in tabs {
            let active = current_mode == mode;
            if tab_button(ui, &mut app.icons, icon, label, active, &p).clicked() && !active {
                switch_to = Some(mode);
            }
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if app.update_badge_visible {
                if let crate::updater::UpdateStatus::Available { version, url } = &app.update_status
                {
                    let (version, url) = (version.clone(), url.clone());
                    let close_icon = app.icons.image(ui.ctx(), Icon::Close, p.text_muted);
                    if ui
                        .add(
                            Button::image_and_text(
                                close_icon,
                                RichText::new(s.close).size(12.0).color(p.text_muted),
                            )
                            .frame(false),
                        )
                        .on_hover_text(s.update_ignore)
                        .clicked()
                    {
                        app.dismiss_update_badge();
                    }
                    ui.add_space(4.0);
                    let refresh_icon = app.icons.image(ui.ctx(), Icon::Refresh, p.accent);
                    if ui
                        .add(
                            Button::image_and_text(
                                refresh_icon,
                                RichText::new(s.update_badge_fmt.replace("{v}", &version))
                                    .size(12.0)
                                    .color(p.accent),
                            )
                            .fill(p.accent_soft)
                            .stroke(Stroke::new(1.0, p.border))
                            .corner_radius(CornerRadius::same(8)),
                        )
                        .on_hover_text(s.update_open_release)
                        .clicked()
                    {
                        app.open_url(&url);
                    }
                    ui.add_space(8.0);
                }
            }

            let settings_active = app.mode == AppMode::Settings;
            if tab_button(
                ui,
                &mut app.icons,
                Icon::Settings,
                s.tab_settings,
                settings_active,
                &p,
            )
            .clicked()
                && !settings_active
            {
                switch_to = Some(AppMode::Settings);
            }
            ui.add_space(4.0);
            let search_icon = app.icons.image(ui.ctx(), Icon::Search, p.text_muted);
            let search_btn = Button::image_and_text(
                search_icon,
                RichText::new(s.search_button)
                    .size(12.0)
                    .color(p.text_muted),
            )
            .fill(p.bg)
            .stroke(Stroke::new(1.0, p.border))
            .corner_radius(CornerRadius::same(8));
            if ui.add(search_btn).on_hover_text("Ctrl+K").clicked() {
                app.open_search();
            }
        });
        if let Some(mode) = switch_to {
            app.switch_mode(mode);
        }
    });
}

fn tab_button(
    ui: &mut Ui,
    icons: &mut Icons,
    icon: Icon,
    label: &str,
    active: bool,
    p: &Palette,
) -> egui::Response {
    let color = if active { p.accent } else { p.text_muted };
    let image = icons.image(ui.ctx(), icon, color);
    let text = RichText::new(label).size(12.5).color(color);
    let btn = Button::image_and_text(image, text)
        .frame(false)
        .fill(if active {
            p.accent_soft
        } else {
            Color32::TRANSPARENT
        });
    let resp = ui.add(btn);
    if active {
        let r = resp.rect;
        ui.painter().rect_filled(
            egui::Rect::from_min_size(
                pos2(r.left() + 5.0, r.bottom() - 1.8),
                vec2((r.width() - 10.0).max(4.0), 1.8),
            ),
            1.0,
            p.accent,
        );
    }
    resp
}

// ---------------------------------------------------------------- notes

enum NoteSidebarAction {
    Select(String),
    Pin(String),
    Archive(String),
    Unarchive(String),
    Sticky(String),
    Delete(String),
    New,
    ToggleArchiveView,
    Sort(SortMode),
    Tag(Option<String>),
}

pub fn notes_sidebar(ui: &mut Ui, app: &mut AppState) {
    let p = app.palette;
    let s = app.s;
    let mut actions: Vec<NoteSidebarAction> = Vec::new();

    let archived = app.notes_view_archived;
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(if archived { s.archive } else { s.notes_title })
                .size(17.0)
                .strong()
                .color(p.text),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if archived {
                let back_icon = app.icons.image(ui.ctx(), Icon::Prev, p.text_muted);
                if ui
                    .add(
                        Button::image_and_text(
                            back_icon,
                            RichText::new(s.back_to_notes)
                                .size(11.5)
                                .color(p.text_muted),
                        )
                        .frame(false),
                    )
                    .clicked()
                {
                    actions.push(NoteSidebarAction::ToggleArchiveView);
                }
            } else {
                let add_icon = app.icons.image(ui.ctx(), Icon::Plus, Color32::WHITE);
                let add_btn = Button::image_and_text(
                    add_icon,
                    RichText::new(s.new_note).size(13.0).color(Color32::WHITE),
                )
                .fill(p.accent)
                .stroke(Stroke::NONE)
                .corner_radius(CornerRadius::same(8));
                if ui.add(add_btn).clicked() {
                    actions.push(NoteSidebarAction::New);
                }
            }
            ui.add_space(4.0);
            let arch_icon = app.icons.image(
                ui.ctx(),
                Icon::Archive,
                if archived { p.accent } else { p.text_muted },
            );
            let arch_label = if archived {
                s.notes_title.to_string()
            } else if app.archived_count > 0 {
                format!("{} ({})", s.archive, app.archived_count)
            } else {
                s.archive.to_string()
            };
            if ui
                .add(
                    Button::image_and_text(
                        arch_icon,
                        RichText::new(arch_label).size(11.5).color(if archived {
                            p.accent
                        } else {
                            p.text_muted
                        }),
                    )
                    .fill(if archived {
                        p.accent_soft
                    } else {
                        Color32::TRANSPARENT
                    })
                    .stroke(Stroke::NONE),
                )
                .on_hover_text(if archived {
                    s.back_to_notes
                } else {
                    s.archive_tooltip
                })
                .clicked()
            {
                actions.push(NoteSidebarAction::ToggleArchiveView);
            }
        });
    });
    ui.add_space(2.0);

    // Sort picker and tag filters apply only to active notes.
    if archived {
        ui.add_space(4.0);
        ui.separator();
        ui.add_space(4.0);
    } else {
        // Sort picker.
        ui.horizontal(|ui| {
            ui.label(RichText::new(s.sort_by).size(12.0).color(p.text_muted));
            let current = app.settings.sort_mode;
            ComboBox::from_id_salt("notes-sort")
                .selected_text(
                    RichText::new(match current {
                        SortMode::Updated => s.sort_updated,
                        SortMode::Created => s.sort_created,
                        SortMode::Title => s.sort_title,
                    })
                    .size(12.5),
                )
                .width(128.0)
                .show_ui(ui, |ui| {
                    for (mode, label) in [
                        (SortMode::Updated, s.sort_updated),
                        (SortMode::Created, s.sort_created),
                        (SortMode::Title, s.sort_title),
                    ] {
                        if ui
                            .selectable_label(current == mode, RichText::new(label).size(12.5))
                            .clicked()
                            && current != mode
                        {
                            actions.push(NoteSidebarAction::Sort(mode));
                        }
                    }
                });
        });

        // Tag filter chips.
        if !app.tags.is_empty() {
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                if chip_button(ui, s.all, app.tag_filter.is_none(), &p).clicked()
                    && app.tag_filter.is_some()
                {
                    actions.push(NoteSidebarAction::Tag(None));
                }
                for tag in &app.tags {
                    let selected = app.tag_filter.as_deref() == Some(tag.as_str());
                    if chip_button(ui, &format!("#{tag}"), selected, &p).clicked() {
                        actions.push(NoteSidebarAction::Tag(if selected {
                            None
                        } else {
                            Some(tag.clone())
                        }));
                    }
                }
            });
        }
    }

    ui.add_space(6.0);
    ui.separator();
    ui.add_space(4.0);

    if app.notes.is_empty() {
        ui.add_space(24.0);
        ui.vertical_centered(|ui| {
            ui.label(
                RichText::new(if archived {
                    s.archived_empty
                } else if app.tag_filter.is_some() {
                    s.no_notes_with_tag
                } else {
                    s.no_notes
                })
                .size(13.5)
                .color(p.text_muted),
            );
            ui.add_space(6.0);
            ui.label(
                RichText::new(if archived {
                    s.back_to_notes
                } else {
                    s.hint_new_note
                })
                .size(12.0)
                .color(p.text_muted),
            );
        });
        apply_note_actions(app, actions);
        return;
    }

    let notes = app.notes.clone();
    let selected_id = app.selected_note_id.clone();
    ScrollArea::vertical()
        .id_salt("notes-list-scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            for note in notes {
                let selected = selected_id.as_deref() == Some(note.id.as_str());
                let bg = if selected { p.accent_soft } else { p.card };
                let stroke = if selected {
                    Stroke::new(1.2, p.accent)
                } else {
                    Stroke::new(1.0, p.border)
                };
                Frame::NONE
                    .fill(bg)
                    .stroke(stroke)
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(Margin::symmetric(11, 9))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            let title = note.display_title().to_string();
                            let title_resp = ui
                                .add(
                                    Label::new(
                                        RichText::new(title)
                                            .size(14.0)
                                            .strong()
                                            .color(p.text_strong),
                                    )
                                    .sense(Sense::click())
                                    .truncate(),
                                )
                                .on_hover_cursor(egui::CursorIcon::PointingHand);
                            if title_resp.clicked() {
                                actions.push(NoteSidebarAction::Select(note.id.clone()));
                            }
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                let is_sticky = app.settings.sticky_note_id.as_deref()
                                    == Some(note.id.as_str());
                                {
                                    let icon = app.icons.image(
                                        ui.ctx(),
                                        Icon::Sticky,
                                        if is_sticky { p.accent } else { p.text_muted },
                                    );
                                    if ui
                                        .add(
                                            Button::image_and_text(
                                                icon,
                                                RichText::new(s.sticky).size(11.0).color(
                                                    if is_sticky { p.accent } else { p.text_muted },
                                                ),
                                            )
                                            .frame(false),
                                        )
                                        .on_hover_text(s.sticky_tooltip)
                                        .clicked()
                                    {
                                        actions.push(NoteSidebarAction::Sticky(note.id.clone()));
                                    }
                                }
                                if archived {
                                    let icon = app.icons.image(ui.ctx(), Icon::Archive, p.accent);
                                    if ui
                                        .add(
                                            Button::image_and_text(
                                                icon,
                                                RichText::new(s.unarchive)
                                                    .size(11.0)
                                                    .color(p.accent),
                                            )
                                            .frame(false),
                                        )
                                        .on_hover_text(s.unarchive_tooltip)
                                        .clicked()
                                    {
                                        actions.push(NoteSidebarAction::Unarchive(note.id.clone()));
                                    }
                                } else {
                                    let pin_label = if note.pinned { s.unpin } else { s.pin };
                                    let pin_icon =
                                        app.icons.image(ui.ctx(), Icon::Pin, p.text_muted);
                                    if ui
                                        .add(
                                            Button::image_and_text(
                                                pin_icon,
                                                RichText::new(pin_label)
                                                    .size(11.0)
                                                    .color(p.text_muted),
                                            )
                                            .frame(false),
                                        )
                                        .on_hover_text(if note.pinned {
                                            s.unpin_tooltip
                                        } else {
                                            s.pin_tooltip
                                        })
                                        .clicked()
                                    {
                                        actions.push(NoteSidebarAction::Pin(note.id.clone()));
                                    }
                                    if note.pinned {
                                        ui.label(RichText::new("•").size(9.0).color(p.gold));
                                    }
                                }
                            });
                        });
                        let snippet = note
                            .plain_text
                            .lines()
                            .skip(1)
                            .find(|l| !l.trim().is_empty())
                            .map(|l| l.trim().to_string())
                            .unwrap_or_else(|| {
                                note.plain_text
                                    .lines()
                                    .next()
                                    .unwrap_or("")
                                    .trim()
                                    .to_string()
                            });
                        if !snippet.is_empty() {
                            ui.add(
                                Label::new(
                                    RichText::new(snippet.chars().take(80).collect::<String>())
                                        .size(12.0)
                                        .color(p.text_muted),
                                )
                                .truncate(),
                            );
                        }
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(fmt_timestamp(note.updated_at))
                                    .size(11.0)
                                    .color(p.text_muted),
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                let del_icon = app.icons.image(ui.ctx(), Icon::Trash, p.danger);
                                if ui
                                    .add(
                                        Button::image_and_text(
                                            del_icon,
                                            RichText::new(s.delete).size(11.0).color(p.danger),
                                        )
                                        .frame(false),
                                    )
                                    .on_hover_text(s.move_to_trash_tooltip)
                                    .clicked()
                                {
                                    actions.push(NoteSidebarAction::Delete(note.id.clone()));
                                }
                                if !archived {
                                    let arch_icon =
                                        app.icons.image(ui.ctx(), Icon::Archive, p.text_muted);
                                    if ui
                                        .add(
                                            Button::image_and_text(
                                                arch_icon,
                                                RichText::new(s.archive)
                                                    .size(11.0)
                                                    .color(p.text_muted),
                                            )
                                            .frame(false),
                                        )
                                        .on_hover_text(s.archive_tooltip)
                                        .clicked()
                                    {
                                        actions.push(NoteSidebarAction::Archive(note.id.clone()));
                                    }
                                }
                            });
                        });
                    });
                ui.add_space(6.0);
            }
        });

    apply_note_actions(app, actions);
}

fn apply_note_actions(app: &mut AppState, actions: Vec<NoteSidebarAction>) {
    for action in actions {
        match action {
            NoteSidebarAction::Select(id) => app.select_note(&id),
            NoteSidebarAction::Pin(id) => app.toggle_pin(&id),
            NoteSidebarAction::Archive(id) => app.archive_note_by_id(&id),
            NoteSidebarAction::Unarchive(id) => app.unarchive_note_by_id(&id),
            NoteSidebarAction::Sticky(id) => app.toggle_sticky_note(&id),
            NoteSidebarAction::ToggleArchiveView => {
                let archived = app.notes_view_archived;
                app.set_notes_view_archived(!archived);
            }
            NoteSidebarAction::Delete(id) => {
                if app.selected_note_id.as_deref() == Some(id.as_str()) {
                    app.delete_selected_note();
                } else {
                    let now = crate::domain::now_unix();
                    if let Err(e) = app.repo.trash_note(&id, now) {
                        app.toast(app.s.toast_delete_fail.replace("{e}", &e.to_string()), true);
                    } else {
                        app.reload_notes();
                        app.toast(app.s.note_moved_to_trash, false);
                    }
                }
            }
            NoteSidebarAction::New => app.new_note(),
            NoteSidebarAction::Sort(mode) => app.set_sort_mode(mode),
            NoteSidebarAction::Tag(tag) => app.set_tag_filter(tag),
        }
    }
}

fn chip_button(ui: &mut Ui, label: &str, selected: bool, p: &Palette) -> egui::Response {
    let text =
        RichText::new(label)
            .size(12.0)
            .color(if selected { p.accent } else { p.text_muted });
    ui.add(
        Button::new(text)
            .fill(if selected { p.accent_soft } else { p.bg })
            .stroke(Stroke::new(1.0, if selected { p.accent } else { p.border }))
            .corner_radius(CornerRadius::same(12)),
    )
}

// ---------------------------------------------------------------- daily

pub fn daily_sidebar(ui: &mut Ui, app: &mut AppState) {
    let p = app.palette;
    let s = app.s;
    let today = today_local();
    let today_key = crate::domain::calendar::date_key(today);
    let mut clicked_date: Option<chrono::NaiveDate> = None;
    let mut nav_prev = false;
    let mut nav_next = false;
    let mut go_today = false;

    ScrollArea::vertical()
        .id_salt("daily-sidebar-scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(RichText::new(s.calendar).size(17.0).strong().color(p.text));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let today_icon = app.icons.image(ui.ctx(), Icon::Today, p.text);
                    if ui
                        .add(
                            Button::image_and_text(today_icon, RichText::new(s.today).size(12.0))
                                .fill(p.bg)
                                .stroke(Stroke::new(1.0, p.border)),
                        )
                        .clicked()
                    {
                        go_today = true;
                    }
                });
            });
            ui.add_space(6.0);

            Frame::NONE
                .fill(p.card)
                .stroke(Stroke::new(1.0, p.border))
                .corner_radius(CornerRadius::same(12))
                .inner_margin(Margin::same(12))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        let prev = nav_button(ui, &mut app.icons, Icon::Prev, "«", &p);
                        if prev.clicked() {
                            nav_prev = true;
                        }
                        // Reserve exactly the width of the left button for the
                        // right one. The month label gets only the remainder,
                        // so nothing overflows past the sidebar edge.
                        let right_w = prev.rect.width();
                        let gap = ui.spacing().item_spacing.x;
                        let mid_w = (ui.available_width() - right_w - gap).max(0.0);
                        ui.allocate_ui_with_layout(
                            vec2(mid_w, 22.0),
                            Layout::top_down(Align::Center),
                            |ui| {
                                ui.centered_and_justified(|ui| {
                                    ui.add(
                                        Label::new(
                                            RichText::new(month_label(
                                                app.cal_year,
                                                app.cal_month,
                                                app.lang,
                                            ))
                                            .size(15.0)
                                            .strong()
                                            .color(p.text_strong),
                                        )
                                        .truncate(),
                                    );
                                });
                            },
                        );
                        if nav_button(ui, &mut app.icons, Icon::Next, "»", &p).clicked() {
                            nav_next = true;
                        }
                    });
                    ui.add_space(6.0);

                    let cell_w = ((ui.available_width() - 6.0 * 4.0) / 7.0)
                        .floor()
                        .clamp(24.0, 44.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        for (i, day) in s.weekdays.iter().enumerate() {
                            let (rect, _) =
                                ui.allocate_exact_size(vec2(cell_w, 20.0), Sense::hover());
                            ui.painter().text(
                                pos2(rect.center().x, rect.center().y),
                                Align2::CENTER_CENTER,
                                *day,
                                FontId::new(10.5, FontFamily::Proportional),
                                if i >= 5 { p.gold } else { p.text_muted },
                            );
                        }
                    });
                    ui.add_space(4.0);

                    let grid = month_grid(app.cal_year, app.cal_month);
                    for week in 0..6 {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 4.0;
                            for day in 0..7 {
                                let cell = grid[week * 7 + day];
                                match cell {
                                    None => {
                                        let _ = ui.allocate_exact_size(
                                            vec2(cell_w, 34.0),
                                            Sense::hover(),
                                        );
                                    }
                                    Some(date) => {
                                        let key = crate::domain::calendar::date_key(date);
                                        let selected = date == app.selected_date;
                                        let is_today = key == today_key;
                                        let marked = app.marked_dates.contains(&key);
                                        let (rect, resp) = ui.allocate_exact_size(
                                            vec2(cell_w, 34.0),
                                            Sense::click(),
                                        );
                                        let bg = if selected {
                                            p.accent
                                        } else if is_today {
                                            p.today_bg
                                        } else if resp.hovered() {
                                            p.accent_soft
                                        } else {
                                            Color32::TRANSPARENT
                                        };
                                        let painter = ui.painter();
                                        if bg != Color32::TRANSPARENT {
                                            painter.rect_filled(rect, CornerRadius::same(8), bg);
                                        }
                                        if is_today && !selected {
                                            painter.rect_stroke(
                                                rect,
                                                CornerRadius::same(8),
                                                Stroke::new(1.2, p.gold),
                                                StrokeKind::Inside,
                                            );
                                        }
                                        let text_color = if selected {
                                            if p.dark {
                                                p.bg
                                            } else {
                                                Color32::WHITE
                                            }
                                        } else if day >= 5 {
                                            p.gold
                                        } else {
                                            p.text
                                        };
                                        painter.text(
                                            pos2(
                                                rect.center().x,
                                                rect.center().y - if marked { 3.0 } else { 0.0 },
                                            ),
                                            Align2::CENTER_CENTER,
                                            date.day().to_string(),
                                            FontId::new(13.0, FontFamily::Proportional),
                                            text_color,
                                        );
                                        if marked {
                                            let dot_color = if selected {
                                                if p.dark {
                                                    p.bg
                                                } else {
                                                    Color32::WHITE
                                                }
                                            } else {
                                                p.gold
                                            };
                                            painter.circle_filled(
                                                pos2(rect.center().x, rect.bottom() - 6.5),
                                                2.2,
                                                dot_color,
                                            );
                                        }
                                        if resp.clicked() {
                                            clicked_date = Some(date);
                                        }
                                    }
                                }
                            }
                        });
                        ui.add_space(2.0);
                    }
                });

            ui.add_space(10.0);
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("•").size(8.0).color(p.gold));
                ui.label(RichText::new(s.has_note).size(11.5).color(p.text_muted));
            });
            ui.label(
                RichText::new(long_date_label(app.selected_date, app.lang))
                    .size(12.0)
                    .color(p.text_muted),
            );
            ui.add_space(6.0);
        });

    if nav_prev {
        let (y, m) = prev_month(app.cal_year, app.cal_month);
        app.cal_year = y;
        app.cal_month = m;
    }
    if nav_next {
        let (y, m) = next_month(app.cal_year, app.cal_month);
        app.cal_year = y;
        app.cal_month = m;
    }
    if go_today {
        app.open_date(today, true);
    } else if let Some(date) = clicked_date {
        app.open_date(date, true);
    }
}

fn nav_button(
    ui: &mut Ui,
    icons: &mut Icons,
    icon: Icon,
    label: &str,
    p: &Palette,
) -> egui::Response {
    let image = icons.image(ui.ctx(), icon, p.text);
    ui.add(
        Button::image_and_text(image, RichText::new(label).size(14.0).color(p.text))
            .fill(p.bg)
            .stroke(Stroke::new(1.0, p.border))
            .corner_radius(CornerRadius::same(8)),
    )
}

// -------------------------------------------------------------- editor

pub fn editor_pane(ui: &mut Ui, app: &mut AppState) {
    let p = app.palette;
    let s = app.s;
    if app.editor.note_id.is_none() && app.draft_date.is_none() {
        ui.vertical_centered(|ui| {
            ui.add_space(ui.available_height() * 0.28);
            ui.label(RichText::new(s.no_note_open).size(18.0).color(p.text_muted));
            ui.add_space(6.0);
            ui.label(RichText::new(s.no_note_hint).size(13.0).color(p.text_muted));
            ui.add_space(14.0);
            if ui
                .add(
                    Button::new(RichText::new(s.create_note).color(Color32::WHITE))
                        .fill(p.accent)
                        .stroke(Stroke::NONE),
                )
                .clicked()
            {
                app.mode = AppMode::Notes;
                app.new_note();
            }
        });
        return;
    }

    let is_daily = app.mode == AppMode::Daily;

    // Header: title or date.
    ui.horizontal(|ui| {
        if is_daily {
            let date = app.selected_date;
            ui.vertical(|ui| {
                ui.label(
                    RichText::new(long_date_label(date, app.lang))
                        .size(22.0)
                        .strong()
                        .color(p.text_strong),
                );
                ui.label(
                    RichText::new(format!(
                        "{}{}",
                        s.daily_prefix,
                        crate::domain::calendar::date_key(date)
                    ))
                    .size(11.5)
                    .color(p.text_muted),
                );
            });
            ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                if app.editor.note_id.is_some()
                    && ui
                        .add({
                            let icon = app.icons.image(ui.ctx(), Icon::Trash, p.danger);
                            Button::image_and_text(
                                icon,
                                RichText::new(s.delete).size(12.0).color(p.danger),
                            )
                            .fill(p.card)
                            .stroke(Stroke::new(1.0, p.border))
                        })
                        .on_hover_text(s.delete_daily_tooltip)
                        .clicked()
                {
                    app.delete_daily_note();
                }
            });
        } else {
            let mut title = app.title_edit.clone();
            let resp = ui.add(
                TextEdit::singleline(&mut title)
                    .frame(Frame::NONE)
                    .desired_width(ui.available_width())
                    .font(FontId::new(23.0, FontFamily::Proportional))
                    .text_color(p.text_strong)
                    .hint_text(RichText::new(s.title_hint).size(22.0).color(p.text_muted)),
            );
            if resp.changed() {
                app.set_title_from_field(title);
            }
            if resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                crate::editor::focus_editor(ui.ctx());
            }
        }
    });
    ui.add_space(4.0);

    // Formatting toolbar.
    let sel = current_selection_bytes(ui.ctx(), &app.editor);
    let active_marks = crate::editor::layout::marks_at_selection(
        &app.editor.buffer,
        sel.0.min(sel.1)..sel.1.max(sel.0),
    );
    let mut command: Option<EditorCommand> = None;
    let mut block_style: Option<BlockStyle> = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(3.0, 3.0);
        for ((label, tip), mark, active) in [
            (s.toolbar_marks[0], MarkKind::Bold, active_marks.bold),
            (s.toolbar_marks[1], MarkKind::Italic, active_marks.italic),
            (
                s.toolbar_marks[2],
                MarkKind::Underline,
                active_marks.underline,
            ),
            (
                s.toolbar_marks[3],
                MarkKind::Strike,
                active_marks.strikethrough,
            ),
            (s.toolbar_marks[4], MarkKind::Code, active_marks.code),
        ] {
            if tool_button(ui, label, &p, active)
                .on_hover_text(tip)
                .clicked()
            {
                command = Some(EditorCommand::ToggleMark(mark));
            }
        }
        ui.add_space(4.0);
        ui.separator();
        ui.add_space(4.0);
        for ((label, tip), style) in [
            (s.toolbar_blocks[0], BlockStyle::H1),
            (s.toolbar_blocks[1], BlockStyle::H2),
            (s.toolbar_blocks[2], BlockStyle::Bullet),
            (s.toolbar_blocks[3], BlockStyle::Numbered),
            (s.toolbar_blocks[4], BlockStyle::Task),
            (s.toolbar_blocks[5], BlockStyle::Quote),
            (s.toolbar_blocks[6], BlockStyle::Rule),
        ] {
            if tool_button(ui, label, &p, false)
                .on_hover_text(tip)
                .clicked()
            {
                block_style = Some(style);
            }
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui
                .add({
                    let icon = app.icons.image(ui.ctx(), Icon::Image, p.accent);
                    Button::image_and_text(
                        icon,
                        RichText::new(s.paste_image).size(12.0).color(p.accent),
                    )
                    .fill(p.accent_soft)
                    .stroke(Stroke::new(1.0, p.border))
                    .corner_radius(CornerRadius::same(6))
                })
                .on_hover_text(s.paste_image_hover)
                .clicked()
            {
                app.paste_image_from_clipboard(ui.ctx());
                crate::editor::focus_editor(ui.ctx());
            }
            ui.add_space(4.0);

            let backlinks_label = s
                .backlinks_fmt
                .replace("{n}", &app.backlinks.len().to_string());
            let selected = app.show_backlinks;
            let text = RichText::new(backlinks_label)
                .size(12.0)
                .color(if selected { p.accent } else { p.text_muted });
            if ui
                .add({
                    let icon = app.icons.image(
                        ui.ctx(),
                        Icon::Link,
                        if selected { p.accent } else { p.text_muted },
                    );
                    Button::image_and_text(icon, text)
                        .fill(if selected {
                            p.accent_soft
                        } else {
                            Color32::TRANSPARENT
                        })
                        .stroke(Stroke::NONE)
                })
                .clicked()
            {
                app.show_backlinks = !app.show_backlinks;
            }
        });
    });

    if let Some(cmd) = command {
        app.editor.apply_command(cmd, sel);
        crate::editor::focus_editor(ui.ctx());
    }
    if let Some(style) = block_style {
        let (new_buffer, new_sel) = apply_block_style(&app.editor.buffer, sel.0..sel.1, style);
        app.editor.apply_text_result(new_buffer, new_sel, sel);
        crate::editor::focus_editor(ui.ctx());
    }

    ui.add_space(2.0);

    // Footer / backlink heights.
    let footer_h = 28.0;
    let backlinks_h = if app.show_backlinks { 104.0 } else { 0.0 };
    let body_height = (ui.available_height() - footer_h - backlinks_h - 6.0).max(160.0);

    let mut events = EditorEvents::default();
    {
        let palette = app.palette;
        let font_size = app.settings.clamped_font_size();
        let AppState {
            editor,
            textures,
            repo,
            ..
        } = &mut *app;
        Frame::NONE
            .fill(palette.card)
            .stroke(Stroke::new(1.0, palette.border))
            .corner_radius(CornerRadius::same(12))
            .inner_margin(Margin::symmetric(22, 18))
            .show(ui, |ui| {
                ui.set_min_size(vec2(ui.available_width(), body_height - 36.0));
                ui.set_max_height(body_height - 36.0);
                events =
                    crate::editor::show_editor(ui, editor, &palette, font_size, textures, repo);
            });
    }

    // Process editor click events.
    if let Some(url) = events.open_url.take() {
        app.open_url(&url);
    }
    if let Some(target) = events.open_wiki.take() {
        app.open_wiki_target(&target);
    }
    if let Some(tag) = events.open_tag.take() {
        app.set_tag_filter(Some(tag));
    }

    // Backlinks panel.
    if app.show_backlinks {
        Frame::NONE
            .fill(p.panel)
            .stroke(Stroke::new(1.0, p.border))
            .corner_radius(CornerRadius::same(10))
            .inner_margin(Margin::symmetric(12, 8))
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.label(
                    RichText::new(s.linked_from)
                        .size(11.5)
                        .strong()
                        .color(p.text_muted),
                );
                if app.backlinks.is_empty() {
                    ui.label(
                        RichText::new(s.backlinks_empty)
                            .size(12.0)
                            .color(p.text_muted),
                    );
                } else {
                    let mut open_id: Option<String> = None;
                    let links = app.backlinks.clone();
                    ScrollArea::vertical()
                        .id_salt("backlinks-scroll")
                        .max_height(60.0)
                        .show(ui, |ui| {
                            ui.horizontal_wrapped(|ui| {
                                for note in &links {
                                    if ui
                                        .add(
                                            Button::new(
                                                RichText::new(note.display_title())
                                                    .size(12.5)
                                                    .color(p.accent),
                                            )
                                            .fill(p.accent_soft)
                                            .stroke(Stroke::NONE)
                                            .corner_radius(CornerRadius::same(6)),
                                        )
                                        .clicked()
                                    {
                                        open_id = Some(note.id.clone());
                                    }
                                }
                            });
                        });
                    if let Some(id) = open_id {
                        app.open_note_by_id(&id);
                    }
                }
            });
    }

    // Status footer.
    ui.horizontal(|ui| {
        ui.set_height(footer_h - 6.0);
        if app.editor.dirty || app.pending_image_jobs > 0 {
            ui.label(RichText::new("•").size(9.0).color(p.gold));
            ui.label(
                RichText::new(if app.pending_image_jobs > 0 {
                    s.processing_image
                } else {
                    s.saving
                })
                .size(12.0)
                .color(p.text_muted),
            );
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(200));
        } else {
            ui.label(RichText::new("•").size(9.0).color(p.accent));
            ui.label(RichText::new(s.saved).size(12.0).color(p.text_muted));
        }
        ui.add_space(10.0);
        if let Some(range) = &app.editor.selected_image {
            let _ = range;
            ui.label(
                RichText::new(s.image_selected)
                    .size(11.5)
                    .color(p.text_muted),
            );
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let plain = parse_document(&app.editor.buffer).plain_text(&app.editor.buffer);
            let words = plain.split_whitespace().count();
            ui.label(
                RichText::new(s.word_count_fmt.replace("{n}", &words.to_string()))
                    .size(11.5)
                    .color(p.text_muted),
            );
        });
    });
}

fn tool_button(ui: &mut Ui, label: &str, p: &Palette, active: bool) -> egui::Response {
    ui.add(
        Button::new(
            RichText::new(label)
                .size(12.5)
                .color(if active { p.accent } else { p.text }),
        )
        .fill(if active { p.accent_soft } else { p.bg })
        .stroke(Stroke::new(1.0, if active { p.accent } else { p.border }))
        .corner_radius(CornerRadius::same(6)),
    )
}

// --------------------------------------------------------------- tasks

pub fn tasks_view(ui: &mut Ui, app: &mut AppState) {
    let p = app.palette;
    let s = app.s;
    let mut toggled: Option<TaskEntry> = None;
    let mut open_source: Option<TaskEntry> = None;

    ui.horizontal(|ui| {
        ui.label(
            RichText::new(s.all_tasks)
                .size(21.0)
                .strong()
                .color(p.text_strong),
        );
        let open_count = app.tasks.iter().filter(|t| !t.checked).count();
        ui.label(
            RichText::new(s.open_count_fmt.replace("{n}", &open_count.to_string()))
                .size(12.5)
                .color(p.text_muted),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let mut show_completed = app.show_completed_tasks;
            if ui
                .checkbox(
                    &mut show_completed,
                    RichText::new(s.show_completed).size(12.5),
                )
                .changed()
            {
                app.show_completed_tasks = show_completed;
            }
        });
    });
    ui.add_space(4.0);
    ui.label(
        RichText::new(s.tasks_subtitle)
            .size(12.5)
            .color(p.text_muted),
    );
    ui.add_space(10.0);

    let tasks: Vec<TaskEntry> = app
        .tasks
        .iter()
        .filter(|t| app.show_completed_tasks || !t.checked)
        .cloned()
        .collect();

    if tasks.is_empty() {
        ui.add_space(40.0);
        ui.vertical_centered(|ui| {
            ui.label(
                RichText::new(s.no_open_tasks)
                    .size(14.0)
                    .color(p.text_muted),
            );
        });
        return;
    }

    ScrollArea::vertical()
        .id_salt("tasks-scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let mut current_group: Option<String> = None;
            for task in &tasks {
                if current_group.as_deref() != Some(task.note_id.as_str()) {
                    current_group = Some(task.note_id.clone());
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        let source_label = if task.kind == NoteKind::Daily {
                            format!("{}{}", s.daily_prefix, task.note_title)
                        } else {
                            task.note_title.clone()
                        };
                        if ui
                            .add(
                                Button::new(
                                    RichText::new(source_label)
                                        .size(13.5)
                                        .strong()
                                        .color(p.accent),
                                )
                                .frame(false),
                            )
                            .on_hover_text(s.open_source)
                            .clicked()
                        {
                            open_source = Some(task.clone());
                        }
                    });
                }
                Frame::NONE
                    .fill(p.card)
                    .stroke(Stroke::new(1.0, p.border))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(Margin::symmetric(12, 9))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            let mut checked = task.checked;
                            let text = if task.checked {
                                RichText::new(task.text.clone())
                                    .size(14.0)
                                    .strikethrough()
                                    .color(p.text_muted)
                            } else {
                                RichText::new(task.text.clone()).size(14.0).color(p.text)
                            };
                            if ui.checkbox(&mut checked, text).changed() {
                                toggled = Some(task.clone());
                            }
                        });
                    });
                ui.add_space(4.0);
            }
        });

    if let Some(task) = toggled {
        app.toggle_task_entry(&task);
    }
    if let Some(task) = open_source {
        app.open_task_source(&task);
    }
}

// --------------------------------------------------------------- trash

pub fn trash_view(ui: &mut Ui, app: &mut AppState) {
    let p = app.palette;
    let s = app.s;
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(s.trash)
                .size(21.0)
                .strong()
                .color(p.text_strong),
        );
        let count = app.trash.len();
        ui.label(
            RichText::new(s.trash_count_fmt.replace("{n}", &count.to_string()))
                .size(12.5)
                .color(p.text_muted),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui
                .add_enabled(!app.trash.is_empty(), {
                    let icon = app.icons.image(ui.ctx(), Icon::Trash, p.danger);
                    Button::image_and_text(
                        icon,
                        RichText::new(s.empty_trash).size(12.5).color(p.danger),
                    )
                    .fill(p.card)
                    .stroke(Stroke::new(1.0, p.border))
                })
                .clicked()
            {
                app.confirm = Some(ConfirmAction::EmptyTrash);
            }
        });
    });
    ui.add_space(4.0);
    ui.label(
        RichText::new(s.trash_subtitle)
            .size(12.5)
            .color(p.text_muted),
    );
    ui.add_space(12.0);

    if app.trash.is_empty() {
        ui.add_space(36.0);
        ui.vertical_centered(|ui| {
            ui.label(RichText::new(s.trash_empty).size(14.0).color(p.text_muted));
        });
        return;
    }

    let trash = app.trash.clone();
    let mut restore_id: Option<String> = None;
    let mut delete_id: Option<String> = None;
    ScrollArea::vertical()
        .id_salt("trash-scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            for note in &trash {
                Frame::NONE
                    .fill(p.card)
                    .stroke(Stroke::new(1.0, p.border))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(Margin::symmetric(14, 10))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                let title = if note.kind == NoteKind::Daily {
                                    format!(
                                        "{}{}",
                                        s.daily_prefix,
                                        note.daily_date.clone().unwrap_or_default()
                                    )
                                } else {
                                    note.display_title().to_string()
                                };
                                ui.label(
                                    RichText::new(title)
                                        .size(14.0)
                                        .strong()
                                        .color(p.text_strong),
                                );
                                ui.label(
                                    RichText::new(s.deleted_at_fmt.replace(
                                        "{t}",
                                        &note.deleted_at.map(fmt_timestamp).unwrap_or_default(),
                                    ))
                                    .size(11.5)
                                    .color(p.text_muted),
                                );
                            });
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if ui
                                    .add({
                                        let icon = app.icons.image(ui.ctx(), Icon::Trash, p.danger);
                                        Button::image_and_text(
                                            icon,
                                            RichText::new(s.permanent_delete)
                                                .size(12.0)
                                                .color(p.danger),
                                        )
                                        .fill(p.bg)
                                        .stroke(Stroke::new(1.0, p.border))
                                    })
                                    .clicked()
                                {
                                    delete_id = Some(note.id.clone());
                                }
                                if ui
                                    .add({
                                        let icon =
                                            app.icons.image(ui.ctx(), Icon::Restore, p.accent);
                                        Button::image_and_text(
                                            icon,
                                            RichText::new(s.restore).size(12.0).color(p.accent),
                                        )
                                        .fill(p.accent_soft)
                                        .stroke(Stroke::new(1.0, p.border))
                                    })
                                    .clicked()
                                {
                                    restore_id = Some(note.id.clone());
                                }
                            });
                        });
                    });
                ui.add_space(6.0);
            }
        });

    if let Some(id) = restore_id {
        app.restore_from_trash(&id);
    }
    if let Some(id) = delete_id {
        app.confirm = Some(ConfirmAction::PermanentDelete(id));
    }
}

// ------------------------------------------------------------ settings

pub fn settings_view(ui: &mut Ui, app: &mut AppState) {
    let p = app.palette;
    let s = app.s;
    ui.label(
        RichText::new(s.settings_title)
            .size(21.0)
            .strong()
            .color(p.text_strong),
    );
    ui.add_space(10.0);

    ScrollArea::vertical()
        .id_salt("settings-scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.set_width(ui.available_width().min(760.0));

            panel_card(&p).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new(s.appearance)
                        .size(14.5)
                        .strong()
                        .color(p.text_strong),
                );
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new(s.theme).size(13.0).color(p.text_muted));
                    let mut theme = app.settings.theme;
                    if ui
                        .selectable_label(
                            theme == ThemeMode::Dark,
                            RichText::new(s.dark).size(13.0),
                        )
                        .clicked()
                    {
                        theme = ThemeMode::Dark;
                    }
                    if ui
                        .selectable_label(
                            theme == ThemeMode::Light,
                            RichText::new(s.light).size(13.0),
                        )
                        .clicked()
                    {
                        theme = ThemeMode::Light;
                    }
                    if theme != app.settings.theme {
                        app.set_theme(theme, ui.ctx());
                    }
                });
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new(s.font_size).size(13.0).color(p.text_muted));
                    let mut size = app.settings.clamped_font_size();
                    if ui
                        .add(
                            Slider::new(&mut size, 12.0..=24.0)
                                .step_by(1.0)
                                .suffix(" pt"),
                        )
                        .changed()
                    {
                        app.set_font_size(size);
                    }
                });
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new(s.language).size(13.0).color(p.text_muted));
                    if ui
                        .selectable_label(
                            app.lang == crate::i18n::Language::Indonesian,
                            RichText::new(s.language_indonesian).size(13.0),
                        )
                        .clicked()
                        && app.lang != crate::i18n::Language::Indonesian
                    {
                        app.set_language(crate::i18n::Language::Indonesian);
                    }
                    if ui
                        .selectable_label(
                            app.lang == crate::i18n::Language::English,
                            RichText::new(s.language_english).size(13.0),
                        )
                        .clicked()
                        && app.lang != crate::i18n::Language::English
                    {
                        app.set_language(crate::i18n::Language::English);
                    }
                });
            });

            ui.add_space(10.0);
            panel_card(&p).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new(s.updates)
                        .size(14.5)
                        .strong()
                        .color(p.text_strong),
                );
                ui.add_space(4.0);

                let mut enabled = app.settings.update_check_enabled;
                if ui
                    .checkbox(&mut enabled, RichText::new(s.update_auto).size(13.0))
                    .changed()
                {
                    app.set_update_check_enabled(enabled);
                }
                let mut autostart = crate::autostart::is_enabled();
                if ui
                    .checkbox(&mut autostart, RichText::new(s.autostart).size(13.0))
                    .changed()
                {
                    app.set_autostart(autostart);
                }

                let status_text = match &app.update_status {
                    crate::updater::UpdateStatus::Idle => s.update_never.to_string(),
                    crate::updater::UpdateStatus::Checking => s.checking.to_string(),
                    crate::updater::UpdateStatus::UpToDate => s.update_uptodate.to_string(),
                    crate::updater::UpdateStatus::Available { version, .. } => {
                        s.update_available_fmt.replace("{v}", version)
                    }
                    crate::updater::UpdateStatus::Failed => s.update_failed.to_string(),
                };
                ui.label(RichText::new(status_text).size(12.5).color(p.text_muted));
                if let Some(ts) = app.settings.last_update_check {
                    ui.label(
                        RichText::new(s.update_last_checked_fmt.replace("{t}", &fmt_timestamp(ts)))
                            .size(11.5)
                            .color(p.text_muted),
                    );
                }

                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .add_enabled(!app.update_in_flight, {
                            let icon = app.icons.image(ui.ctx(), Icon::Refresh, p.text);
                            Button::image_and_text(icon, s.update_check_now)
                                .fill(p.bg)
                                .stroke(Stroke::new(1.0, p.border))
                        })
                        .on_hover_text(s.update_check_hover)
                        .clicked()
                    {
                        app.check_for_updates();
                    }
                    if let crate::updater::UpdateStatus::Available { url, .. } = &app.update_status
                    {
                        let url = url.clone();
                        if ui
                            .add({
                                let icon = app.icons.image(ui.ctx(), Icon::Link, p.accent);
                                Button::image_and_text(
                                    icon,
                                    RichText::new(s.update_open_release).color(p.accent),
                                )
                                .fill(p.accent_soft)
                                .stroke(Stroke::new(1.0, p.border))
                            })
                            .clicked()
                        {
                            app.open_url(&url);
                        }
                    }
                });
            });

            ui.add_space(10.0);
            panel_card(&p).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new(s.daily_journal)
                        .size(14.5)
                        .strong()
                        .color(p.text_strong),
                );
                ui.label(
                    RichText::new(s.template_hint)
                        .size(12.0)
                        .color(p.text_muted),
                );
                ui.add_space(4.0);
                let mut template = app.settings.daily_template.clone();
                let resp = ui.add(
                    TextEdit::multiline(&mut template)
                        .desired_rows(3)
                        .desired_width(f32::INFINITY)
                        .font(FontId::new(13.0, FontFamily::Monospace))
                        .frame(
                            Frame::NONE
                                .fill(p.bg)
                                .stroke(Stroke::new(1.0, p.border))
                                .corner_radius(CornerRadius::same(8))
                                .inner_margin(Margin::same(8)),
                        ),
                );
                if resp.changed() {
                    app.set_daily_template(template);
                }
            });

            ui.add_space(10.0);
            panel_card(&p).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new(s.export_import)
                        .size(14.5)
                        .strong()
                        .color(p.text_strong),
                );
                ui.add_space(2.0);
                ui.label(RichText::new(s.bundle_hint).size(12.0).color(p.text_muted));
                ui.add_space(6.0);
                if app.busy() {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(
                            RichText::new(
                                app.job_progress
                                    .clone()
                                    .unwrap_or_else(|| s.processing_image.into()),
                            )
                            .size(12.5)
                            .color(p.text_muted),
                        );
                    });
                }
                let enabled = !app.busy();
                let mut export_json_path: Option<PathBuf> = None;
                let mut export_md_path: Option<PathBuf> = None;
                let mut import_merge_path: Option<PathBuf> = None;
                let mut import_replace_path: Option<PathBuf> = None;

                ui.horizontal_wrapped(|ui| {
                    if ui
                        .add_enabled(enabled, {
                            let icon = app.icons.image(ui.ctx(), Icon::Export, p.text);
                            Button::image_and_text(icon, s.export_json)
                        })
                        .clicked()
                    {
                        if let Some(path) = rfd::FileDialog::new()
                            .add_filter("JSON", &["json"])
                            .set_file_name("chillnote-backup.json")
                            .save_file()
                        {
                            export_json_path = Some(path);
                        }
                    }
                    if ui
                        .add_enabled(enabled, {
                            let icon = app.icons.image(ui.ctx(), Icon::Export, p.text);
                            Button::image_and_text(icon, s.export_markdown)
                        })
                        .clicked()
                    {
                        if let Some(path) = rfd::FileDialog::new()
                            .add_filter("ZIP", &["zip"])
                            .set_file_name("chillnote-export.zip")
                            .save_file()
                        {
                            export_md_path = Some(path);
                        }
                    }
                    if ui
                        .add_enabled(enabled, {
                            let icon = app.icons.image(ui.ctx(), Icon::Import, p.text);
                            Button::image_and_text(icon, s.import_merge)
                        })
                        .clicked()
                    {
                        if let Some(path) = rfd::FileDialog::new()
                            .add_filter("JSON", &["json"])
                            .pick_file()
                        {
                            import_merge_path = Some(path);
                        }
                    }
                    if ui
                        .add_enabled(enabled, {
                            let icon = app.icons.image(ui.ctx(), Icon::Import, p.text);
                            Button::image_and_text(icon, s.import_replace)
                        })
                        .clicked()
                    {
                        if let Some(path) = rfd::FileDialog::new()
                            .add_filter("JSON", &["json"])
                            .pick_file()
                        {
                            import_replace_path = Some(path);
                        }
                    }
                });

                if let Some(path) = export_json_path {
                    app.start_export_json(path);
                }
                if let Some(path) = export_md_path {
                    app.start_export_markdown(path);
                }
                if let Some(path) = import_merge_path {
                    app.start_import(path, ImportMode::Merge);
                }
                if let Some(path) = import_replace_path {
                    app.confirm = Some(ConfirmAction::ReplaceImport(path));
                }
            });

            ui.add_space(10.0);
            panel_card(&p).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new(s.shortcuts)
                        .size(14.5)
                        .strong()
                        .color(p.text_strong),
                );
                ui.add_space(4.0);
                for (keys, action) in s.shortcut_rows {
                    ui.horizontal(|ui| {
                        ui.add_sized(
                            [190.0, 20.0],
                            Label::new(RichText::new(keys).size(12.5).strong().color(p.text)),
                        );
                        ui.label(RichText::new(action).size(12.5).color(p.text_muted));
                    });
                }
            });

            ui.add_space(10.0);
            panel_card(&p).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new(s.data_location)
                        .size(14.5)
                        .strong()
                        .color(p.text_strong),
                );
                ui.add_space(4.0);
                let path = app
                    .db_path
                    .as_ref()
                    .map(|p| p.display().to_string())
                    .unwrap_or_else(|| s.in_memory.to_string());
                ui.label(RichText::new(path).size(12.0).color(p.text_muted));
            });
            ui.add_space(16.0);
        });
}

// ------------------------------------------------------- overlays/toasts

pub fn overlays(ctx: &Context, app: &mut AppState) {
    if app.search_open {
        search_overlay(ctx, app);
    }
    if app.confirm.is_some() {
        confirm_modal(ctx, app);
    }
}

fn search_overlay(ctx: &Context, app: &mut AppState) {
    let p = app.palette;
    let strings = app.s;

    let mut navigate: i32 = 0;
    let mut open_selected = false;
    let mut close = false;
    ctx.input_mut(|i| {
        if i.consume_key(Modifiers::NONE, Key::Escape) {
            close = true;
        }
        if i.consume_key(Modifiers::NONE, Key::ArrowDown) {
            navigate = 1;
        }
        if i.consume_key(Modifiers::NONE, Key::ArrowUp) {
            navigate = -1;
        }
        if i.consume_key(Modifiers::NONE, Key::Enter) {
            open_selected = true;
        }
    });
    if close {
        app.close_search();
        return;
    }
    if navigate != 0 && !app.search_results.is_empty() {
        let len = app.search_results.len();
        app.search_selected =
            (app.search_selected as i32 + navigate).rem_euclid(len as i32) as usize;
    }

    let mut clicked_result: Option<usize> = None;
    egui::Window::new("search-window")
        .title_bar(false)
        .collapsible(false)
        .resizable(false)
        .movable(false)
        .anchor(Align2::CENTER_TOP, vec2(0.0, 74.0))
        .fixed_size(vec2(620.0, 460.0))
        .order(Order::Foreground)
        .frame(
            Frame::NONE
                .fill(p.panel)
                .stroke(Stroke::new(1.0, p.border))
                .corner_radius(CornerRadius::same(14))
                .inner_margin(Margin::same(14)),
        )
        .show(ctx, |ui| {
            ui.set_width(610.0);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(strings.search)
                        .size(13.0)
                        .strong()
                        .color(p.text_muted),
                );
                let resp = ui.add(
                    TextEdit::singleline(&mut app.search_query)
                        .frame(Frame::NONE)
                        .desired_width(ui.available_width())
                        .font(FontId::new(17.0, FontFamily::Proportional))
                        .text_color(p.text_strong)
                        .hint_text(strings.search_hint),
                );
                if app.search_focus_pending {
                    resp.request_focus();
                    app.search_focus_pending = false;
                }
                if resp.changed() {
                    app.update_search_results();
                }
            });
            ui.separator();
            let results = app.search_results.clone();
            if results.is_empty() {
                ui.add_space(30.0);
                ui.vertical_centered(|ui| {
                    ui.label(
                        RichText::new(if app.search_query.trim().is_empty() {
                            strings.search_empty
                        } else {
                            strings.no_results
                        })
                        .size(13.5)
                        .color(p.text_muted),
                    );
                });
            } else {
                ScrollArea::vertical()
                    .id_salt("search-results-scroll")
                    .max_height(350.0)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        for (idx, hit) in results.iter().enumerate() {
                            let selected = idx == app.search_selected;
                            let bg = if selected {
                                p.accent_soft
                            } else {
                                Color32::TRANSPARENT
                            };
                            let frame_resp = Frame::NONE
                                .fill(bg)
                                .corner_radius(CornerRadius::same(8))
                                .inner_margin(Margin::symmetric(10, 7))
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.horizontal(|ui| {
                                        ui.label(
                                            RichText::new(&hit.title)
                                                .size(14.0)
                                                .strong()
                                                .color(p.text_strong),
                                        );
                                        let badge = match (&hit.kind, &hit.daily_date) {
                                            (NoteKind::Daily, Some(d)) => {
                                                strings.badge_daily_fmt.replace("{d}", d)
                                            }
                                            (NoteKind::Daily, None) => {
                                                strings.badge_daily.to_string()
                                            }
                                            _ => strings.badge_note.to_string(),
                                        };
                                        ui.label(
                                            RichText::new(badge)
                                                .size(11.0)
                                                .color(p.gold)
                                                .background_color(p.gold_soft),
                                        );
                                    });
                                    ui.add(
                                        Label::new(
                                            RichText::new(&hit.snippet)
                                                .size(12.0)
                                                .color(p.text_muted),
                                        )
                                        .truncate(),
                                    );
                                })
                                .response;
                            let resp = ui.interact(
                                frame_resp.rect,
                                ui.scope_id().with(("search-hit", idx)),
                                Sense::click(),
                            );
                            if resp.clicked() {
                                clicked_result = Some(idx);
                            }
                        }
                    });
            }
            ui.separator();
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(strings.search_nav_hint)
                        .size(11.5)
                        .color(p.text_muted),
                );
            });
        });

    if let Some(idx) = clicked_result {
        app.open_search_result(idx);
        return;
    }
    if open_selected {
        let idx = app
            .search_selected
            .min(app.search_results.len().saturating_sub(1));
        if !app.search_results.is_empty() {
            app.open_search_result(idx);
        }
    }
}

fn confirm_modal(ctx: &Context, app: &mut AppState) {
    let Some(action) = app.confirm.clone() else {
        return;
    };
    let p = app.palette;
    let s = app.s;
    let (title, body, confirm_label, destructive) = match &action {
        ConfirmAction::PermanentDelete(_) => (
            s.confirm_delete,
            s.confirm_delete_msg,
            s.permanent_delete,
            true,
        ),
        ConfirmAction::EmptyTrash => (
            s.confirm_empty_trash,
            s.confirm_empty_trash_msg,
            s.empty_trash,
            true,
        ),
        ConfirmAction::ReplaceImport(_) => (
            s.confirm_replace,
            s.confirm_replace_msg,
            s.import_replace,
            true,
        ),
        ConfirmAction::CreateWikiNote(_title) => (
            s.confirm_new_note,
            s.confirm_new_note_msg,
            s.create_note,
            false,
        ),
    };
    let mut cancelled = false;
    let mut confirmed = false;
    let body = if let ConfirmAction::CreateWikiNote(title) = &action {
        s.confirm_new_note_named_fmt.replace("{title}", title)
    } else {
        body.to_string()
    };

    egui::Window::new("confirm-window")
        .title_bar(false)
        .collapsible(false)
        .resizable(false)
        .movable(false)
        .anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0))
        .fixed_size(vec2(440.0, 190.0))
        .order(Order::Foreground)
        .frame(
            Frame::NONE
                .fill(p.panel)
                .stroke(Stroke::new(1.0, p.border))
                .corner_radius(CornerRadius::same(14))
                .inner_margin(Margin::same(18)),
        )
        .show(ctx, |ui| {
            ui.set_width(404.0);
            ui.label(
                RichText::new(title)
                    .size(16.0)
                    .strong()
                    .color(p.text_strong),
            );
            ui.add_space(6.0);
            ui.label(RichText::new(body).size(13.0).color(p.text_muted));
            ui.add_space(14.0);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui
                    .add({
                        let icon = app.icons.image(ui.ctx(), Icon::Check, Color32::WHITE);
                        Button::image_and_text(
                            icon,
                            RichText::new(confirm_label)
                                .color(Color32::WHITE)
                                .size(13.0),
                        )
                        .fill(if destructive { p.danger } else { p.accent })
                        .stroke(Stroke::NONE)
                    })
                    .clicked()
                {
                    confirmed = true;
                }
                if ui
                    .add({
                        let icon = app.icons.image(ui.ctx(), Icon::Close, p.text);
                        Button::image_and_text(icon, RichText::new(s.cancel).size(13.0))
                            .fill(p.bg)
                            .stroke(Stroke::new(1.0, p.border))
                    })
                    .clicked()
                {
                    cancelled = true;
                }
            });
        });

    if cancelled {
        app.confirm = None;
    } else if confirmed {
        app.handle_confirm_action(ctx, action);
    }
}

pub fn toasts(ctx: &Context, app: &mut AppState) {
    let now = std::time::Instant::now();
    app.toasts
        .retain(|t| now.duration_since(t.at) < std::time::Duration::from_secs(4));
    if app.toasts.is_empty() {
        return;
    }
    let screen = ctx.content_rect();
    let p = app.palette;
    egui::Area::new(egui::Id::unique("toasts-area"))
        .order(Order::Foreground)
        .fixed_pos(pos2(
            screen.right() - 332.0,
            screen.bottom() - 70.0 - 42.0 * app.toasts.len() as f32,
        ))
        .show(ctx, |ui| {
            ui.set_width(312.0);
            for toast in &app.toasts {
                let fill = if toast.error { p.danger } else { p.panel };
                let text_color = if toast.error { Color32::WHITE } else { p.text };
                Frame::NONE
                    .fill(fill)
                    .stroke(Stroke::new(
                        1.0,
                        if toast.error { p.danger } else { p.border },
                    ))
                    .corner_radius(CornerRadius::same(10))
                    .inner_margin(Margin::symmetric(12, 9))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(RichText::new(&toast.text).size(12.5).color(text_color));
                    });
                ui.add_space(6.0);
            }
        });
    ctx.request_repaint_after(std::time::Duration::from_millis(500));
}

// -------------------------------------------------------------- sticky note

pub fn sticky_view(ui: &mut Ui, app: &mut AppState) {
    let ctx = ui.ctx().clone();
    let p = app.palette;
    let s = app.s;

    if ctx.input(|i| i.viewport().close_requested()) {
        app.sticky_close_pending = true;
    }

    // Track sticky window position/size for restore after restart.
    let info = ctx.input(|i| i.viewport().clone());
    if let Some(rect) = info.inner_rect {
        let geom = crate::domain::WindowGeometry {
            x: rect.min.x,
            y: rect.min.y,
            width: rect.width(),
            height: rect.height(),
        };
        let changed = app
            .settings
            .sticky_window
            .as_ref()
            .map(|old| {
                (old.x - geom.x).abs() > 1.0
                    || (old.y - geom.y).abs() > 1.0
                    || (old.width - geom.width).abs() > 1.0
                    || (old.height - geom.height).abs() > 1.0
            })
            .unwrap_or(true);
        if changed && !info.maximized.unwrap_or(false) {
            app.settings.sticky_window = Some(geom);
            if app.last_sticky_save.elapsed() > Duration::from_millis(800) {
                app.save_settings_now();
                app.last_sticky_save = Instant::now();
            }
        }
    }

    Frame::NONE
        .fill(p.gold_soft)
        .stroke(Stroke::new(1.0, p.border))
        .inner_margin(Margin::symmetric(12, 10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let title = app
                    .settings
                    .sticky_note_id
                    .as_ref()
                    .and_then(|id| app.repo.get_note(id).ok().flatten())
                    .map(|n| n.display_title().to_string())
                    .unwrap_or_else(|| s.sticky.to_string());
                ui.label(RichText::new(title).size(13.0).strong().color(p.gold));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let close_icon = app.icons.image(ui.ctx(), Icon::Close, p.text_muted);
                    if ui
                        .add(Button::image_and_text(close_icon, s.close).frame(false))
                        .on_hover_text(s.unsticky)
                        .clicked()
                    {
                        app.set_sticky_note(None);
                    }
                    ui.add_space(4.0);
                    let open_icon = app.icons.image(ui.ctx(), Icon::Notes, p.gold);
                    if ui
                        .add(Button::image_and_text(open_icon, s.sticky_open).frame(false))
                        .on_hover_text(s.sticky_open)
                        .clicked()
                    {
                        if let Some(id) = app.settings.sticky_note_id.clone() {
                            app.selected_note_id = Some(id.clone());
                            app.switch_mode(AppMode::Notes);
                            app.select_note(&id);
                        }
                        ctx.send_viewport_cmd_to(
                            egui::ViewportId::ROOT,
                            egui::ViewportCommand::Visible(true),
                        );
                        ctx.send_viewport_cmd_to(
                            egui::ViewportId::ROOT,
                            egui::ViewportCommand::Focus,
                        );
                    }
                });
            });
            ui.add_space(4.0);
            let resp = ui.add(
                TextEdit::multiline(&mut app.sticky_buffer)
                    .id(egui::Id::unique("chillnote-sticky-editor"))
                    .frame(Frame::NONE)
                    .desired_width(f32::INFINITY)
                    .desired_rows(8)
                    .font(FontId::new(13.0, FontFamily::Proportional))
                    .text_color(p.text),
            );
            if resp.changed() {
                app.sticky_dirty = true;
            }
        });

    app.save_sticky_now();
}
