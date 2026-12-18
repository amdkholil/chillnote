//! Visual theme: Swiss-modern, calm palette for a note-taking workspace.

use egui::{Color32, Context, CornerRadius, FontFamily, FontId, Stroke, TextStyle, Visuals};

use crate::domain::ThemeMode;

#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub dark: bool,
    pub bg: Color32,
    pub panel: Color32,
    pub card: Color32,
    pub text: Color32,
    pub text_strong: Color32,
    pub text_muted: Color32,
    pub accent: Color32,
    pub accent_soft: Color32,
    pub gold: Color32,
    pub gold_soft: Color32,
    pub border: Color32,
    pub code_bg: Color32,
    pub code_text: Color32,
    pub link: Color32,
    pub marker: Color32,
    pub danger: Color32,
    pub selection: Color32,
    pub today_bg: Color32,
}

fn c(hex: u32) -> Color32 {
    Color32::from_rgb(
        ((hex >> 16) & 0xFF) as u8,
        ((hex >> 8) & 0xFF) as u8,
        (hex & 0xFF) as u8,
    )
}

pub fn palette(mode: ThemeMode) -> Palette {
    match mode {
        ThemeMode::Light => Palette {
            dark: false,
            bg: c(0xF4F6FA),
            panel: c(0xFFFFFF),
            card: c(0xFFFFFF),
            text: c(0x0F172A),
            text_strong: c(0x020617),
            text_muted: c(0x526075),
            accent: c(0x1E3A5F),
            accent_soft: c(0xE3EAF3),
            gold: c(0xA8500B),
            gold_soft: c(0xFBF0DF),
            border: c(0xD5DDE8),
            code_bg: c(0xE9EEF5),
            code_text: c(0x1E3A5F),
            link: c(0x1D4ED8),
            marker: c(0x8796AA),
            danger: c(0xDC2626),
            selection: c(0xBFD4EE),
            today_bg: c(0xFBF0DF),
        },
        ThemeMode::Dark => Palette {
            dark: true,
            bg: c(0x0C1424),
            panel: c(0x111B2F),
            card: c(0x15213A),
            text: c(0xE8EEF7),
            text_strong: c(0xFFFFFF),
            text_muted: c(0x94A3B8),
            accent: c(0x8FB4E8),
            accent_soft: c(0x1C2C47),
            gold: c(0xF0B04A),
            gold_soft: c(0x2C2418),
            border: c(0x263551),
            code_bg: c(0x1B2942),
            code_text: c(0xBFD6F6),
            link: c(0x7DB3FF),
            marker: c(0x6B7D97),
            danger: c(0xF87171),
            selection: c(0x2B4B78),
            today_bg: c(0x2C2418),
        },
    }
}

pub fn apply_theme(ctx: &Context, mode: ThemeMode) {
    let p = palette(mode);
    let egui_theme = if p.dark {
        egui::Theme::Dark
    } else {
        egui::Theme::Light
    };
    let mut style = (*ctx.style_of(egui_theme)).clone();

    let mut visuals = if p.dark {
        Visuals::dark()
    } else {
        Visuals::light()
    };
    visuals.override_text_color = Some(p.text);
    visuals.panel_fill = p.bg;
    visuals.window_fill = p.panel;
    visuals.faint_bg_color = p.panel;
    visuals.extreme_bg_color = p.card;
    visuals.window_stroke = Stroke::new(1.0, p.border);
    visuals.selection.bg_fill = p.selection;
    visuals.selection.stroke = Stroke::new(1.0, p.accent);
    visuals.hyperlink_color = p.link;

    let corner = CornerRadius::same(8);
    visuals.widgets.noninteractive.bg_fill = p.panel;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, p.border);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, p.text);
    visuals.widgets.noninteractive.corner_radius = corner;

    visuals.widgets.inactive.bg_fill = if p.dark { c(0x1A2842) } else { c(0xEEF2F8) };
    visuals.widgets.inactive.weak_bg_fill = visuals.widgets.inactive.bg_fill;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, p.border);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, p.text);
    visuals.widgets.inactive.corner_radius = corner;

    visuals.widgets.hovered.bg_fill = p.accent_soft;
    visuals.widgets.hovered.weak_bg_fill = p.accent_soft;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, p.accent);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.2, p.text_strong);
    visuals.widgets.hovered.corner_radius = corner;

    visuals.widgets.active.bg_fill = p.accent_soft;
    visuals.widgets.active.weak_bg_fill = p.accent_soft;
    visuals.widgets.active.bg_stroke = Stroke::new(1.2, p.accent);
    visuals.widgets.active.fg_stroke = Stroke::new(1.4, p.text_strong);
    visuals.widgets.active.corner_radius = corner;

    visuals.widgets.open.bg_fill = p.card;
    visuals.widgets.open.bg_stroke = Stroke::new(1.0, p.border);
    visuals.widgets.open.fg_stroke = Stroke::new(1.0, p.text);
    visuals.widgets.open.corner_radius = corner;

    visuals.window_corner_radius = CornerRadius::same(12);
    visuals.menu_corner_radius = CornerRadius::same(10);
    style.visuals = visuals;

    style.spacing.item_spacing = egui::vec2(8.0, 8.0);
    style.spacing.button_padding = egui::vec2(10.0, 6.0);
    style.spacing.scroll.bar_width = 8.0;
    style.spacing.scroll.floating = true;

    style.text_styles.insert(
        TextStyle::Heading,
        FontId::new(23.0, FontFamily::Proportional),
    );
    style
        .text_styles
        .insert(TextStyle::Body, FontId::new(14.5, FontFamily::Proportional));
    style.text_styles.insert(
        TextStyle::Button,
        FontId::new(14.0, FontFamily::Proportional),
    );
    style.text_styles.insert(
        TextStyle::Small,
        FontId::new(12.0, FontFamily::Proportional),
    );
    style.text_styles.insert(
        TextStyle::Monospace,
        FontId::new(13.5, FontFamily::Monospace),
    );

    ctx.set_style_of(egui_theme, style);
    ctx.set_theme(egui_theme);
}

/// Visual tokens for the editor layout (passed into the custom layouter).
#[derive(Clone, Copy)]
pub struct EditorColors {
    pub palette: Palette,
}

impl EditorColors {
    pub fn new(palette: Palette) -> Self {
        Self { palette }
    }
}

pub fn format_mark(
    palette: &Palette,
    text_format: egui::TextFormat,
    marks: crate::domain::markdown::Marks,
    is_link: bool,
) -> egui::TextFormat {
    let mut f = text_format;
    if marks.bold {
        f.font_id.size *= 1.04;
        f.color = palette.text_strong;
    }
    if marks.italic {
        f.italics = true;
    }
    if marks.underline {
        f.underline = Stroke::new(1.2, f.color);
    }
    if marks.strikethrough {
        f.strikethrough = Stroke::new(1.3, palette.text_muted);
    }
    if marks.code {
        f.font_id = FontId::new(f.font_id.size * 0.94, FontFamily::Monospace);
        f.color = palette.code_text;
        f.background = palette.code_bg;
        f.background_corner_radius = CornerRadius::same(3);
        f.background_margin = egui::Margin::symmetric(3, 1);
    }
    if is_link {
        f.color = palette.link;
        f.underline = Stroke::new(1.0, palette.link);
    }
    f
}
