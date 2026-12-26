//! Tiny procedural icons for buttons. Each icon is a 16x16 RGBA texture
//! generated at runtime from simple pixel shapes - no image files, no decoder.

use std::collections::HashMap;

use egui::{ColorImage, Context, TextureHandle, TextureId, TextureOptions};

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub enum Icon {
    Plus,
    Search,
    Settings,
    Pin,
    Trash,
    Prev,
    Next,
    Today,
    Image,
    Export,
    Import,
    Restore,
    Refresh,
    Check,
    Close,
    Notes,
    Calendar,
    Tasks,
    Link,
    Archive,
    Sticky,
}

#[derive(Default)]
pub struct Icons {
    handles: HashMap<Icon, TextureHandle>,
}

const S: usize = 16;

struct Canvas {
    px: Vec<u8>,
}

impl Canvas {
    fn new() -> Self {
        Self {
            px: vec![0; S * S * 4],
        }
    }

    fn put(&mut self, x: i32, y: i32) {
        if x < 0 || y < 0 || x >= S as i32 || y >= S as i32 {
            return;
        }
        let i = ((y as usize * S) + x as usize) * 4;
        self.px[i] = 255;
        self.px[i + 1] = 255;
        self.px[i + 2] = 255;
        self.px[i + 3] = 255;
    }

    fn rect(&mut self, x0: i32, y0: i32, x1: i32, y1: i32) {
        for x in x0..=x1 {
            self.put(x, y0);
            self.put(x, y1);
        }
        for y in y0..=y1 {
            self.put(x0, y);
            self.put(x1, y);
        }
    }

    fn line(&mut self, x0: i32, y0: i32, x1: i32, y1: i32) {
        let dx = (x1 - x0).abs();
        let dy = (y1 - y0).abs();
        let sx = if x0 < x1 { 1 } else { -1 };
        let sy = if y0 < y1 { 1 } else { -1 };
        let mut err = dx - dy;
        let (mut x, mut y) = (x0, y0);
        loop {
            self.put(x, y);
            if x == x1 && y == y1 {
                break;
            }
            let e2 = 2 * err;
            if e2 > -dy {
                err -= dy;
                x += sx;
            }
            if e2 < dx {
                err += dx;
                y += sy;
            }
        }
    }

    fn circle(&mut self, cx: i32, cy: i32, r: i32) {
        for y in cy - r..=cy + r {
            for x in cx - r..=cx + r {
                let d = (x - cx) * (x - cx) + (y - cy) * (y - cy);
                if (d - r * r).abs() <= r {
                    self.put(x, y);
                }
            }
        }
    }

    fn dot(&mut self, cx: i32, cy: i32, r: i32) {
        for y in cy - r..=cy + r {
            for x in cx - r..=cx + r {
                if (x - cx) * (x - cx) + (y - cy) * (y - cy) <= r * r {
                    self.put(x, y);
                }
            }
        }
    }
}

fn pixels(icon: Icon) -> Vec<u8> {
    let mut c = Canvas::new();
    match icon {
        Icon::Plus => {
            c.line(8, 3, 8, 13);
            c.line(3, 8, 13, 8);
        }
        Icon::Search => {
            c.circle(6, 6, 4);
            c.line(9, 9, 13, 13);
        }
        Icon::Settings => {
            c.circle(8, 8, 3);
            for (x, y) in [(8, 2), (8, 14), (2, 8), (14, 8)] {
                c.line(8, 8, x, y);
            }
        }
        Icon::Pin => {
            c.circle(8, 5, 3);
            c.line(8, 8, 8, 13);
        }
        Icon::Trash => {
            c.rect(3, 4, 13, 14);
            c.line(5, 2, 11, 2);
            c.line(6, 6, 6, 12);
            c.line(8, 6, 8, 12);
            c.line(10, 6, 10, 12);
        }
        Icon::Prev => {
            c.line(11, 3, 5, 8);
            c.line(5, 8, 11, 13);
        }
        Icon::Next => {
            c.line(5, 3, 11, 8);
            c.line(11, 8, 5, 13);
        }
        Icon::Today => {
            c.circle(8, 8, 5);
            c.dot(8, 8, 2);
        }
        Icon::Image => {
            c.rect(2, 3, 14, 13);
            c.dot(5, 6, 1);
            c.line(3, 12, 7, 8);
            c.line(7, 8, 10, 11);
            c.line(10, 11, 13, 8);
        }
        Icon::Export => {
            c.line(8, 2, 8, 11);
            c.line(4, 8, 8, 12);
            c.line(8, 12, 12, 8);
            c.line(3, 14, 13, 14);
        }
        Icon::Import => {
            c.line(8, 12, 8, 3);
            c.line(4, 7, 8, 3);
            c.line(8, 3, 12, 7);
            c.line(3, 14, 13, 14);
        }
        Icon::Restore => {
            c.circle(8, 8, 5);
            c.line(8, 3, 11, 5);
            c.line(8, 8, 8, 5);
            c.line(8, 5, 11, 5);
        }
        Icon::Refresh => {
            c.circle(8, 8, 5);
            c.line(8, 3, 12, 4);
            c.line(8, 8, 8, 4);
            c.line(8, 4, 12, 4);
        }
        Icon::Check => {
            c.line(3, 8, 7, 12);
            c.line(7, 12, 13, 4);
        }
        Icon::Close => {
            c.line(4, 4, 12, 12);
            c.line(12, 4, 4, 12);
        }
        Icon::Notes => {
            c.rect(3, 2, 13, 14);
            c.line(5, 6, 11, 6);
            c.line(5, 9, 11, 9);
            c.line(5, 12, 9, 12);
        }
        Icon::Calendar => {
            c.rect(2, 4, 14, 14);
            c.line(2, 7, 14, 7);
            c.line(5, 2, 5, 5);
            c.line(11, 2, 11, 5);
            c.dot(5, 10, 1);
            c.dot(9, 10, 1);
            c.dot(12, 10, 1);
        }
        Icon::Tasks => {
            c.rect(3, 2, 13, 14);
            c.line(5, 6, 6, 7);
            c.line(6, 7, 8, 5);
            c.line(9, 6, 11, 6);
            c.line(5, 11, 6, 12);
            c.line(6, 12, 8, 10);
            c.line(9, 11, 11, 11);
        }
        Icon::Link => {
            c.circle(5, 8, 3);
            c.circle(11, 8, 3);
            c.line(6, 8, 10, 8);
        }
        Icon::Archive => {
            c.rect(2, 3, 14, 6);
            c.rect(3, 6, 13, 14);
            c.line(6, 9, 10, 9);
            c.line(6, 11, 10, 11);
        }
        Icon::Sticky => {
            c.rect(2, 2, 13, 13);
            c.line(13, 13, 14, 9);
            c.line(13, 13, 9, 14);
            c.line(4, 5, 11, 5);
            c.line(4, 8, 10, 8);
            c.line(4, 11, 8, 11);
        }
    }
    c.px
}

impl Icons {
    pub fn image(
        &mut self,
        ctx: &Context,
        icon: Icon,
        color: egui::Color32,
    ) -> egui::Image<'static> {
        let handle = self
            .handles
            .entry(icon)
            .or_insert_with(|| {
                let image = ColorImage::from_rgba_unmultiplied([S, S], &pixels(icon));
                ctx.load_texture(
                    format!("chillnote-icon-{icon:?}"),
                    image,
                    TextureOptions::LINEAR,
                )
            })
            .clone();
        let id: TextureId = handle.id();
        egui::Image::new((id, handle.resolution_vec2()))
            .fit_to_exact_size(egui::vec2(13.0, 13.0))
            .tint(color)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_icon_has_visible_pixels() {
        let icons = [
            Icon::Plus,
            Icon::Search,
            Icon::Settings,
            Icon::Pin,
            Icon::Trash,
            Icon::Prev,
            Icon::Next,
            Icon::Today,
            Icon::Image,
            Icon::Export,
            Icon::Import,
            Icon::Restore,
            Icon::Refresh,
            Icon::Check,
            Icon::Close,
            Icon::Notes,
            Icon::Calendar,
            Icon::Tasks,
            Icon::Link,
        ];
        for icon in icons {
            let px = pixels(icon);
            assert_eq!(px.len(), S * S * 4);
            assert!(
                px.iter().skip(3).step_by(4).any(|&a| a == 255),
                "{icon:?} is empty"
            );
        }
    }
}
