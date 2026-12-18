//! Brand assets: the launcher/window icon and the in-app wordmark.
//!
//! PNG files are embedded at compile time so the binary stays self-contained.

use egui::{ColorImage, Context, IconData, TextureHandle};

const ICON_PNG: &[u8] = include_bytes!("../assets/icon.png");
const LOGO_DARK_PNG: &[u8] = include_bytes!("../assets/logo-dark.png");
const LOGO_LIGHT_PNG: &[u8] = include_bytes!("../assets/logo-light.png");

fn decode(png: &[u8]) -> Option<(Vec<u8>, usize, usize)> {
    let image = image::load_from_memory(png).ok()?.to_rgba8();
    let (w, h) = image.dimensions();
    Some((image.into_raw(), w as usize, h as usize))
}

/// Icon shown in the window title bar, taskbar and alt-tab switcher.
pub fn window_icon() -> IconData {
    let (rgba, width, height) = decode(ICON_PNG).expect("bundled icon is a valid PNG");
    IconData {
        rgba,
        width: width as u32,
        height: height as u32,
    }
}

/// Mark-only texture for the top bar (no wordmark).
pub fn mark(ctx: &Context) -> TextureHandle {
    let id = egui::Id::unique("chillnote-mark");
    if let Some(handle) = ctx.data_mut(|d| d.get_persisted::<TextureHandle>(id)) {
        return handle;
    }
    let (rgba, w, h) = decode(ICON_PNG).expect("bundled icon is a valid PNG");
    let image = ColorImage::from_rgba_unmultiplied([w, h], &rgba);
    let handle = ctx.load_texture("chillnote-mark", image, egui::TextureOptions::LINEAR);
    ctx.data_mut(|d| d.insert_persisted(id, handle.clone()));
    handle
}

/// Wordmark texture for the top bar. Two variants keep contrast in both themes.
pub fn logo(ctx: &Context, dark: bool) -> TextureHandle {
    let salt = if dark {
        "chillnote-logo-dark"
    } else {
        "chillnote-logo-light"
    };
    let id = egui::Id::unique(salt);
    if let Some(handle) = ctx.data_mut(|d| d.get_persisted::<TextureHandle>(id)) {
        return handle;
    }

    let png = if dark { LOGO_DARK_PNG } else { LOGO_LIGHT_PNG };
    let (rgba, w, h) = decode(png).expect("bundled logo is a valid PNG");
    let image = ColorImage::from_rgba_unmultiplied([w, h], &rgba);
    let handle = ctx.load_texture(salt, image, egui::TextureOptions::LINEAR);
    ctx.data_mut(|d| d.insert_persisted(id, handle.clone()));
    handle
}
