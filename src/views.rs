//! UI views: Swiss-modern, calm and functional workspace.

use std::path::PathBuf;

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
    ui.horizontal_centered(|ui| {
        let mark = crate::brand::mark(ui.ctx());
        ui.add(
            egui::Image::new((mark.id(), mark.resolution_vec2()))
                .fit_to_exact_size(vec2(30.0, 30.0))
                .alt_text("ChillNote"),
        );
        ui.add_space(14.0);
        let tabs = [
            (AppMode::Notes, "Catatan"),
            (AppMode::Daily, "Harian"),
            (AppMode::Tasks, "Tugas"),
            (AppMode::Trash, "Sampah"),
        ];
        let mut switch_to = None;
        for (mode, label) in tabs {
            let active = app.mode == mode;
            if tab_button(ui, label, active, &p).clicked() && !active {
                switch_to = Some(mode);
            }
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if app.update_badge_visible {
                if let crate::updater::UpdateStatus::Available { version, url } = &app.update_status
                {
                    let (version, url) = (version.clone(), url.clone());
                    if ui
                        .add(
                            Button::new(RichText::new("×").size(13.0).color(p.text_muted))
                                .frame(false),
                        )
                        .on_hover_text("Abaikan pembaruan ini")
                        .clicked()
                    {
                        app.dismiss_update_badge();
                    }
                    ui.add_space(4.0);
                    if ui
                        .add(
                            Button::new(
                                RichText::new(format!("Pembaruan {version}"))
                                    .size(12.0)
                                    .color(p.accent),
                            )
                            .fill(p.accent_soft)
                            .stroke(Stroke::new(1.0, p.border))
                            .corner_radius(CornerRadius::same(8)),
                        )
                        .on_hover_text("Buka halaman rilis")
                        .clicked()
                    {
                        app.open_url(&url);
                    }
                    ui.add_space(8.0);
                }
            }

            let settings_active = app.mode == AppMode::Settings;
            if tab_button(ui, "Pengaturan", settings_active, &p).clicked() && !settings_active {
                switch_to = Some(AppMode::Settings);
            }
            ui.add_space(4.0);
            let search_btn =
                Button::new(RichText::new("Cari  Ctrl+K").size(13.0).color(p.text_muted))
                    .fill(p.bg)
                    .stroke(Stroke::new(1.0, p.border))
                    .corner_radius(CornerRadius::same(8));
            if ui.add(search_btn).clicked() {
                app.open_search();
            }
        });
        if let Some(mode) = switch_to {
            app.switch_mode(mode);
        }
    });
}

fn tab_button(ui: &mut Ui, label: &str, active: bool, p: &Palette) -> egui::Response {
    let text = RichText::new(label)
        .size(14.0)
        .color(if active { p.accent } else { p.text_muted });
    let btn = Button::new(text).frame(false).fill(if active {
        p.accent_soft
    } else {
        Color32::TRANSPARENT
    });
    let resp = ui.add(btn);
    if active {
        let r = resp.rect;
        ui.painter().rect_filled(
            egui::Rect::from_min_size(
                pos2(r.left() + 7.0, r.bottom() - 2.2),
                vec2((r.width() - 14.0).max(4.0), 2.0),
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
    Delete(String),
    New,
    Sort(SortMode),
    Tag(Option<String>),
}

pub fn notes_sidebar(ui: &mut Ui, app: &mut AppState) {
    let p = app.palette;
    let mut actions: Vec<NoteSidebarAction> = Vec::new();

    ui.horizontal(|ui| {
        ui.label(RichText::new("Catatan").size(17.0).strong().color(p.text));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let add_btn = Button::new(RichText::new("+ Baru").size(13.0).color(Color32::WHITE))
                .fill(p.accent)
                .stroke(Stroke::NONE)
                .corner_radius(CornerRadius::same(8));
            if ui.add(add_btn).clicked() {
                actions.push(NoteSidebarAction::New);
            }
        });
    });
    ui.add_space(2.0);

    // Sort picker.
    ui.horizontal(|ui| {
        ui.label(RichText::new("Urutkan").size(12.0).color(p.text_muted));
        let current = app.settings.sort_mode;
        ComboBox::from_id_salt("notes-sort")
            .selected_text(
                RichText::new(match current {
                    SortMode::Updated => "Diperbarui",
                    SortMode::Created => "Dibuat",
                    SortMode::Title => "Judul",
                })
                .size(12.5),
            )
            .width(128.0)
            .show_ui(ui, |ui| {
                for (mode, label) in [
                    (SortMode::Updated, "Diperbarui"),
                    (SortMode::Created, "Dibuat"),
                    (SortMode::Title, "Judul"),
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
            if chip_button(ui, "Semua", app.tag_filter.is_none(), &p).clicked()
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

    ui.add_space(6.0);
    ui.separator();
    ui.add_space(4.0);

    if app.notes.is_empty() {
        ui.add_space(24.0);
        ui.vertical_centered(|ui| {
            ui.label(
                RichText::new(if app.tag_filter.is_some() {
                    "Tidak ada catatan dengan tag ini."
                } else {
                    "Belum ada catatan."
                })
                .size(13.5)
                .color(p.text_muted),
            );
            ui.add_space(6.0);
            ui.label(
                RichText::new("Tekan Ctrl+N untuk mulai menulis.")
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
                                let pin_label = if note.pinned { "Lepas" } else { "Pin" };
                                if ui
                                    .add(
                                        Button::new(
                                            RichText::new(pin_label).size(11.0).color(p.text_muted),
                                        )
                                        .frame(false),
                                    )
                                    .on_hover_text(if note.pinned {
                                        "Lepas sematan"
                                    } else {
                                        "Sematkan di atas"
                                    })
                                    .clicked()
                                {
                                    actions.push(NoteSidebarAction::Pin(note.id.clone()));
                                }
                                if note.pinned {
                                    ui.label(RichText::new("•").size(9.0).color(p.gold));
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
                                if ui
                                    .add(
                                        Button::new(
                                            RichText::new("Hapus").size(11.0).color(p.danger),
                                        )
                                        .frame(false),
                                    )
                                    .on_hover_text("Pindahkan ke sampah")
                                    .clicked()
                                {
                                    actions.push(NoteSidebarAction::Delete(note.id.clone()));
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
            NoteSidebarAction::Delete(id) => {
                if app.selected_note_id.as_deref() == Some(id.as_str()) {
                    app.delete_selected_note();
                } else {
                    let now = crate::domain::now_unix();
                    if let Err(e) = app.repo.trash_note(&id, now) {
                        app.toast(format!("Gagal menghapus: {e}"), true);
                    } else {
                        app.reload_notes();
                        app.toast("Catatan dipindahkan ke sampah", false);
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
                ui.label(RichText::new("Kalender").size(17.0).strong().color(p.text));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui
                        .add(
                            Button::new(RichText::new("Hari ini").size(12.0))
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
                        let prev = nav_button(ui, "«", &p);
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
                                            RichText::new(month_label(app.cal_year, app.cal_month))
                                                .size(15.0)
                                                .strong()
                                                .color(p.text_strong),
                                        )
                                        .truncate(),
                                    );
                                });
                            },
                        );
                        if nav_button(ui, "»", &p).clicked() {
                            nav_next = true;
                        }
                    });
                    ui.add_space(6.0);

                    let cell_w = ((ui.available_width() - 6.0 * 4.0) / 7.0)
                        .floor()
                        .clamp(24.0, 44.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        for (i, day) in ["Sen", "Sel", "Rab", "Kam", "Jum", "Sab", "Min"]
                            .iter()
                            .enumerate()
                        {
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
                ui.label(RichText::new("ada catatan").size(11.5).color(p.text_muted));
            });
            ui.label(
                RichText::new(long_date_label(app.selected_date))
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

fn nav_button(ui: &mut Ui, label: &str, p: &Palette) -> egui::Response {
    ui.add(
        Button::new(RichText::new(label).size(17.0).color(p.text))
            .fill(p.bg)
            .stroke(Stroke::new(1.0, p.border))
            .corner_radius(CornerRadius::same(8)),
    )
}

// -------------------------------------------------------------- editor

pub fn editor_pane(ui: &mut Ui, app: &mut AppState) {
    let p = app.palette;
    if app.editor.note_id.is_none() && app.draft_date.is_none() {
        ui.vertical_centered(|ui| {
            ui.add_space(ui.available_height() * 0.28);
            ui.label(
                RichText::new("Tidak ada catatan yang terbuka")
                    .size(18.0)
                    .color(p.text_muted),
            );
            ui.add_space(6.0);
            ui.label(
                RichText::new("Buat catatan baru dengan Ctrl+N atau tombol + Baru.")
                    .size(13.0)
                    .color(p.text_muted),
            );
            ui.add_space(14.0);
            if ui
                .add(
                    Button::new(RichText::new("Buat catatan").color(Color32::WHITE))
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
                    RichText::new(long_date_label(date))
                        .size(22.0)
                        .strong()
                        .color(p.text_strong),
                );
                ui.label(
                    RichText::new(format!(
                        "Catatan harian - {}",
                        crate::domain::calendar::date_key(date)
                    ))
                    .size(11.5)
                    .color(p.text_muted),
                );
            });
            ui.with_layout(Layout::right_to_left(Align::Min), |ui| {
                if app.editor.note_id.is_some()
                    && ui
                        .add(
                            Button::new(RichText::new("Hapus").size(12.0).color(p.danger))
                                .fill(p.card)
                                .stroke(Stroke::new(1.0, p.border)),
                        )
                        .on_hover_text("Pindahkan catatan harian ini ke sampah")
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
                    .hint_text(
                        RichText::new("Judul catatan")
                            .size(22.0)
                            .color(p.text_muted),
                    ),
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
        for (label, tip, mark, active) in [
            ("B", "Tebal (Ctrl+B)", MarkKind::Bold, active_marks.bold),
            (
                "I",
                "Miring (Ctrl+I)",
                MarkKind::Italic,
                active_marks.italic,
            ),
            (
                "U",
                "Garis bawah (Ctrl+U)",
                MarkKind::Underline,
                active_marks.underline,
            ),
            (
                "S",
                "Coret (Ctrl+Shift+X)",
                MarkKind::Strike,
                active_marks.strikethrough,
            ),
            (
                "</>",
                "Kode inline (Ctrl+E)",
                MarkKind::Code,
                active_marks.code,
            ),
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
        for (label, tip, style) in [
            ("H1", "Judul 1", BlockStyle::H1),
            ("H2", "Judul 2", BlockStyle::H2),
            ("•", "Daftar butir", BlockStyle::Bullet),
            ("1.", "Daftar bernomor", BlockStyle::Numbered),
            ("[ ]", "Daftar tugas", BlockStyle::Task),
            (">", "Kutipan", BlockStyle::Quote),
            ("---", "Garis pemisah", BlockStyle::Rule),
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
                .add(
                    Button::new(RichText::new("Tempel Gambar").size(12.0).color(p.accent))
                        .fill(p.accent_soft)
                        .stroke(Stroke::new(1.0, p.border))
                        .corner_radius(CornerRadius::same(6)),
                )
                .on_hover_text("Tempel gambar dari clipboard")
                .clicked()
            {
                app.paste_image_from_clipboard(ui.ctx());
                crate::editor::focus_editor(ui.ctx());
            }
            ui.add_space(4.0);

            let backlinks_label = format!("Tautan balik ({})", app.backlinks.len());
            let selected = app.show_backlinks;
            let text = RichText::new(backlinks_label)
                .size(12.0)
                .color(if selected { p.accent } else { p.text_muted });
            if ui
                .add(
                    Button::new(text)
                        .fill(if selected {
                            p.accent_soft
                        } else {
                            Color32::TRANSPARENT
                        })
                        .stroke(Stroke::NONE),
                )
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
                    RichText::new("Ditautkan dari")
                        .size(11.5)
                        .strong()
                        .color(p.text_muted),
                );
                if app.backlinks.is_empty() {
                    ui.label(
                        RichText::new("Belum ada catatan lain yang menautkan ke catatan ini.")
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
                    "Memproses gambar..."
                } else {
                    "Menyimpan..."
                })
                .size(12.0)
                .color(p.text_muted),
            );
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_millis(200));
        } else {
            ui.label(RichText::new("•").size(9.0).color(p.accent));
            ui.label(RichText::new("Tersimpan").size(12.0).color(p.text_muted));
        }
        ui.add_space(10.0);
        if let Some(range) = &app.editor.selected_image {
            let _ = range;
            ui.label(
                RichText::new(
                    "Gambar dipilih - seret sudut untuk mengubah ukuran, Delete untuk menghapus",
                )
                .size(11.5)
                .color(p.text_muted),
            );
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let plain = parse_document(&app.editor.buffer).plain_text(&app.editor.buffer);
            let words = plain.split_whitespace().count();
            ui.label(
                RichText::new(format!("{words} kata"))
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
    let mut toggled: Option<TaskEntry> = None;
    let mut open_source: Option<TaskEntry> = None;

    ui.horizontal(|ui| {
        ui.label(
            RichText::new("Semua Tugas")
                .size(21.0)
                .strong()
                .color(p.text_strong),
        );
        let open_count = app.tasks.iter().filter(|t| !t.checked).count();
        ui.label(
            RichText::new(format!("{open_count} terbuka"))
                .size(12.5)
                .color(p.text_muted),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let mut show_completed = app.show_completed_tasks;
            if ui
                .checkbox(
                    &mut show_completed,
                    RichText::new("Tampilkan selesai").size(12.5),
                )
                .changed()
            {
                app.show_completed_tasks = show_completed;
            }
        });
    });
    ui.add_space(4.0);
    ui.label(
        RichText::new("Checklist dari seluruh catatan dan catatan harian aktif.")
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
                RichText::new("Tidak ada tugas terbuka. Nikmati harimu.")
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
                            format!("Harian - {}", task.note_title)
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
                            .on_hover_text("Buka catatan sumber")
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
    ui.horizontal(|ui| {
        ui.label(
            RichText::new("Sampah")
                .size(21.0)
                .strong()
                .color(p.text_strong),
        );
        let count = app.trash.len();
        ui.label(
            RichText::new(format!("{count} catatan"))
                .size(12.5)
                .color(p.text_muted),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if ui
                .add_enabled(
                    !app.trash.is_empty(),
                    Button::new(RichText::new("Kosongkan sampah").size(12.5).color(p.danger))
                        .fill(p.card)
                        .stroke(Stroke::new(1.0, p.border)),
                )
                .clicked()
            {
                app.confirm = Some(ConfirmAction::EmptyTrash);
            }
        });
    });
    ui.add_space(4.0);
    ui.label(
        RichText::new("Catatan di sampah tidak muncul dalam pencarian, tag, atau daftar tugas.")
            .size(12.5)
            .color(p.text_muted),
    );
    ui.add_space(12.0);

    if app.trash.is_empty() {
        ui.add_space(36.0);
        ui.vertical_centered(|ui| {
            ui.label(
                RichText::new("Sampah kosong.")
                    .size(14.0)
                    .color(p.text_muted),
            );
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
                                        "Harian - {}",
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
                                    RichText::new(format!(
                                        "Dihapus {}",
                                        note.deleted_at.map(fmt_timestamp).unwrap_or_default()
                                    ))
                                    .size(11.5)
                                    .color(p.text_muted),
                                );
                            });
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if ui
                                    .add(
                                        Button::new(
                                            RichText::new("Hapus permanen")
                                                .size(12.0)
                                                .color(p.danger),
                                        )
                                        .fill(p.bg)
                                        .stroke(Stroke::new(1.0, p.border)),
                                    )
                                    .clicked()
                                {
                                    delete_id = Some(note.id.clone());
                                }
                                if ui
                                    .add(
                                        Button::new(
                                            RichText::new("Pulihkan").size(12.0).color(p.accent),
                                        )
                                        .fill(p.accent_soft)
                                        .stroke(Stroke::new(1.0, p.border)),
                                    )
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
    ui.label(
        RichText::new("Pengaturan")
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
                    RichText::new("Tampilan")
                        .size(14.5)
                        .strong()
                        .color(p.text_strong),
                );
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Tema").size(13.0).color(p.text_muted));
                    let mut theme = app.settings.theme;
                    if ui
                        .selectable_label(
                            theme == ThemeMode::Dark,
                            RichText::new("Gelap").size(13.0),
                        )
                        .clicked()
                    {
                        theme = ThemeMode::Dark;
                    }
                    if ui
                        .selectable_label(
                            theme == ThemeMode::Light,
                            RichText::new("Terang").size(13.0),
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
                    ui.label(
                        RichText::new("Ukuran huruf editor")
                            .size(13.0)
                            .color(p.text_muted),
                    );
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
            });

            ui.add_space(10.0);
            panel_card(&p).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new("Pembaruan")
                        .size(14.5)
                        .strong()
                        .color(p.text_strong),
                );
                ui.add_space(4.0);

                let mut enabled = app.settings.update_check_enabled;
                if ui
                    .checkbox(
                        &mut enabled,
                        RichText::new("Cek versi baru saat aplikasi dibuka").size(13.0),
                    )
                    .changed()
                {
                    app.set_update_check_enabled(enabled);
                }

                let status_text = match &app.update_status {
                    crate::updater::UpdateStatus::Idle => "Belum pernah dicek.".to_string(),
                    crate::updater::UpdateStatus::Checking => "Memeriksa...".to_string(),
                    crate::updater::UpdateStatus::UpToDate => {
                        "Versi Anda sudah terbaru.".to_string()
                    }
                    crate::updater::UpdateStatus::Available { version, .. } => {
                        format!("Versi baru tersedia: {version}")
                    }
                    crate::updater::UpdateStatus::Failed => {
                        "Pengecekan gagal (perangkat mungkin offline).".to_string()
                    }
                };
                ui.label(RichText::new(status_text).size(12.5).color(p.text_muted));
                if let Some(ts) = app.settings.last_update_check {
                    ui.label(
                        RichText::new(format!("Terakhir dicek {}", fmt_timestamp(ts)))
                            .size(11.5)
                            .color(p.text_muted),
                    );
                }

                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    if ui
                        .add_enabled(
                            !app.update_in_flight,
                            Button::new("Periksa sekarang")
                                .fill(p.bg)
                                .stroke(Stroke::new(1.0, p.border)),
                        )
                        .on_hover_text("Cek rilis terbaru di GitHub")
                        .clicked()
                    {
                        app.check_for_updates();
                    }
                    if let crate::updater::UpdateStatus::Available { url, .. } = &app.update_status
                    {
                        let url = url.clone();
                        if ui
                            .add(
                                Button::new(RichText::new("Buka halaman rilis").color(p.accent))
                                    .fill(p.accent_soft)
                                    .stroke(Stroke::new(1.0, p.border)),
                            )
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
                    RichText::new("Jurnal Harian")
                        .size(14.5)
                        .strong()
                        .color(p.text_strong),
                );
                ui.label(
                    RichText::new("Gunakan {{date}} untuk tanggal (YYYY-MM-DD).")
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
                    RichText::new("Ekspor & Impor")
                        .size(14.5)
                        .strong()
                        .color(p.text_strong),
                );
                ui.add_space(2.0);
                ui.label(
                    RichText::new(
                        "Bundle JSON berisi catatan aktif, catatan harian, dan gambar (base64).",
                    )
                    .size(12.0)
                    .color(p.text_muted),
                );
                ui.add_space(6.0);
                if app.busy() {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(
                            RichText::new(
                                app.job_progress
                                    .clone()
                                    .unwrap_or_else(|| "Memproses...".into()),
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
                        .add_enabled(enabled, Button::new("Ekspor JSON"))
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
                        .add_enabled(enabled, Button::new("Ekspor Markdown (.zip)"))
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
                        .add_enabled(enabled, Button::new("Impor (Gabung)"))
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
                        .add_enabled(enabled, Button::new("Impor (Ganti semua)"))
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
                    RichText::new("Pintasan Keyboard")
                        .size(14.5)
                        .strong()
                        .color(p.text_strong),
                );
                ui.add_space(4.0);
                for (keys, action) in [
                    ("Ctrl+N", "Catatan baru"),
                    ("Ctrl+K", "Cari catatan"),
                    ("Ctrl+1 / Ctrl+2", "Mode Catatan / Harian"),
                    ("Ctrl+S", "Simpan sekarang"),
                    ("Ctrl+B / I / U / E", "Tebal / miring / garis bawah / kode"),
                    ("Ctrl+Shift+X", "Coret"),
                    ("Ctrl+Z / Ctrl+Shift+Z", "Urungkan / ulangi"),
                    ("Enter", "Lanjutkan daftar / baris baru"),
                    ("Tab / Shift+Tab", "Indentasi / outdentasi daftar"),
                    ("Ctrl+V", "Tempel gambar atau teks"),
                    ("Esc", "Tutup pencarian/dialog"),
                ] {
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
                    RichText::new("Lokasi Data")
                        .size(14.5)
                        .strong()
                        .color(p.text_strong),
                );
                ui.add_space(4.0);
                let path = app
                    .db_path
                    .as_ref()
                    .map(|p| p.display().to_string())
                    .unwrap_or_else(|| "(database di memori)".to_string());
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
                    RichText::new("Cari")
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
                        .hint_text("Cari judul atau isi catatan..."),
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
                            "Belum ada catatan."
                        } else {
                            "Tidak ada hasil untuk pencarian ini."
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
                                            (NoteKind::Daily, Some(d)) => format!("Harian - {d}"),
                                            (NoteKind::Daily, None) => "Harian".to_string(),
                                            _ => "Catatan".to_string(),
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
                    RichText::new("Panah atas/bawah pilih | Enter buka | Esc tutup")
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
    let (title, body, confirm_label, destructive) = match &action {
        ConfirmAction::PermanentDelete(_) => (
            "Hapus permanen catatan?",
            "Catatan ini akan dihapus selamanya beserta gambar yang tidak dipakai catatan lain. Tindakan ini tidak dapat dibatalkan.",
            "Hapus permanen",
            true,
        ),
        ConfirmAction::EmptyTrash => (
            "Kosongkan sampah?",
            "Semua catatan di sampah akan dihapus permanen. Tindakan ini tidak dapat dibatalkan.",
            "Kosongkan",
            true,
        ),
        ConfirmAction::ReplaceImport(_) => (
            "Ganti semua data?",
            "Seluruh catatan, catatan harian, sampah, dan lampiran saat ini akan dihapus lalu diganti dengan isi file cadangan. Pengaturan tidak berubah.",
            "Ganti semua",
            true,
        ),
        ConfirmAction::CreateWikiNote(_title) => (
            "Buat catatan baru?",
            "Belum ada catatan aktif dengan judul tersebut. Buat catatan baru sekarang?",
            "Buat catatan",
            false,
        ),
    };
    let mut cancelled = false;
    let mut confirmed = false;
    let body = if let ConfirmAction::CreateWikiNote(title) = &action {
        format!("Belum ada catatan aktif berjudul \"{title}\". Buat catatan baru sekarang?")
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
                    .add(
                        Button::new(
                            RichText::new(confirm_label)
                                .color(Color32::WHITE)
                                .size(13.0),
                        )
                        .fill(if destructive { p.danger } else { p.accent })
                        .stroke(Stroke::NONE),
                    )
                    .clicked()
                {
                    confirmed = true;
                }
                if ui
                    .add(
                        Button::new(RichText::new("Batal").size(13.0))
                            .fill(p.bg)
                            .stroke(Stroke::new(1.0, p.border)),
                    )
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
