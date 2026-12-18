//! Clipboard image processing: orientation, downscale to fit 512x512, re-encode.

use std::io::Cursor;

use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader, RgbaImage};
use sha2::{Digest, Sha256};

pub const MAX_IMAGE_DIMENSION: u32 = 512;

#[derive(Clone, Debug, PartialEq)]
pub struct ProcessedImage {
    pub bytes: Vec<u8>,
    pub mime: String,
    pub width: u32,
    pub height: u32,
    pub sha256: String,
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Compute target dimensions so neither side exceeds `max`, never upscaling.
pub fn fit_dimensions(width: u32, height: u32, max: u32) -> (u32, u32) {
    if width == 0 || height == 0 {
        return (1, 1);
    }
    if width <= max && height <= max {
        return (width, height);
    }
    let scale = (max as f64 / width as f64).min(max as f64 / height as f64);
    let new_w = ((width as f64 * scale).round() as u32).max(1).min(max);
    let new_h = ((height as f64 * scale).round() as u32).max(1).min(max);
    (new_w, new_h)
}

fn finalize(mut img: DynamicImage) -> Result<ProcessedImage, String> {
    let (w, h) = (img.width(), img.height());
    let (nw, nh) = fit_dimensions(w, h, MAX_IMAGE_DIMENSION);
    if (nw, nh) != (w, h) {
        img = img.resize_exact(nw, nh, FilterType::Lanczos3);
    }

    let has_transparency = img.to_rgba8().pixels().any(|p| p.0[3] < 255);

    let mut bytes = Vec::new();
    let mime = if has_transparency {
        img.write_to(&mut Cursor::new(&mut bytes), ImageFormat::Png)
            .map_err(|e| format!("gagal meng-encode PNG: {e}"))?;
        "image/png".to_string()
    } else {
        // Convert properly to RGB. Passing RGBA bytes to `RgbImage::from_raw`
        // would silently misread them as RGB (buffer length is only checked
        // as a minimum), producing scrambled colors in the JPEG.
        let rgb = img.to_rgb8();
        let mut encoder = JpegEncoder::new_with_quality(&mut bytes, 82);
        encoder
            .encode_image(&rgb)
            .map_err(|e| format!("gagal meng-encode JPEG: {e}"))?;
        "image/jpeg".to_string()
    };

    let width = img.width();
    let height = img.height();
    let sha256 = sha256_hex(&bytes);
    Ok(ProcessedImage {
        bytes,
        mime,
        width,
        height,
        sha256,
    })
}

/// Decode encoded image bytes (PNG/JPEG/WebP/GIF/BMP), apply EXIF orientation,
/// fit within 512x512 and re-encode.
pub fn process_bytes(bytes: &[u8]) -> Result<ProcessedImage, String> {
    let reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|e| format!("format gambar tidak dikenali: {e}"))?;
    let mut decoder = reader
        .into_decoder()
        .map_err(|e| format!("gambar tidak dapat didekode: {e}"))?;
    let orientation = decoder
        .orientation()
        .map_err(|e| format!("orientasi gambar tidak terbaca: {e}"))?;
    let mut img = DynamicImage::from_decoder(decoder)
        .map_err(|e| format!("gambar tidak dapat didekode: {e}"))?;
    img.apply_orientation(orientation);
    finalize(img)
}

/// Process raw RGBA pixels (e.g. from the clipboard).
pub fn process_rgba(bytes: &[u8], width: u32, height: u32) -> Result<ProcessedImage, String> {
    if width == 0 || height == 0 {
        return Err("gambar kosong".to_string());
    }
    let expected = width as usize * height as usize * 4;
    if bytes.len() != expected {
        return Err("ukuran data gambar tidak sesuai".to_string());
    }
    let rgba = RgbaImage::from_raw(width, height, bytes.to_vec())
        .ok_or_else(|| "gagal membaca piksel gambar".to_string())?;
    finalize(DynamicImage::ImageRgba8(rgba))
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{ImageBuffer, Rgb, RgbImage, Rgba};

    fn png_bytes_rgba(w: u32, h: u32, alpha: u8) -> Vec<u8> {
        let img: RgbaImage = ImageBuffer::from_fn(w, h, |x, y| {
            Rgba([(x % 255) as u8, (y % 255) as u8, 128, alpha])
        });
        let mut out = Vec::new();
        DynamicImage::ImageRgba8(img)
            .write_to(&mut Cursor::new(&mut out), ImageFormat::Png)
            .unwrap();
        out
    }

    fn jpeg_bytes_rgb(w: u32, h: u32) -> Vec<u8> {
        let img: RgbImage =
            ImageBuffer::from_fn(w, h, |x, y| Rgb([(x % 255) as u8, (y % 255) as u8, 64]));
        let mut out = Vec::new();
        DynamicImage::ImageRgb8(img)
            .write_to(&mut Cursor::new(&mut out), ImageFormat::Jpeg)
            .unwrap();
        out
    }

    #[test]
    fn fit_dimensions_rules() {
        assert_eq!(fit_dimensions(1024, 512, 512), (512, 256));
        assert_eq!(fit_dimensions(600, 1200, 512), (256, 512));
        assert_eq!(fit_dimensions(200, 100, 512), (200, 100));
        assert_eq!(fit_dimensions(512, 512, 512), (512, 512));
        assert_eq!(fit_dimensions(513, 513, 512), (512, 512));
    }

    #[test]
    fn large_landscape_png_is_downscaled_and_jpeg() {
        let src = png_bytes_rgba(1024, 512, 255);
        let out = process_bytes(&src).unwrap();
        assert_eq!((out.width, out.height), (512, 256));
        assert_eq!(out.mime, "image/jpeg");
        assert!(!out.bytes.is_empty());
        assert_eq!(out.sha256, sha256_hex(&out.bytes));
    }

    #[test]
    fn large_portrait_is_downscaled() {
        let src = png_bytes_rgba(600, 1200, 255);
        let out = process_bytes(&src).unwrap();
        assert_eq!((out.width, out.height), (256, 512));
    }

    #[test]
    fn small_image_is_not_upscaled() {
        let src = png_bytes_rgba(200, 100, 255);
        let out = process_bytes(&src).unwrap();
        assert_eq!((out.width, out.height), (200, 100));
        assert_eq!(out.mime, "image/jpeg");
    }

    #[test]
    fn opaque_rgba_colors_are_preserved_in_jpeg() {
        // Regression: RGBA bytes must not be handed to RgbImage::from_raw,
        // which used to scramble colors by reading them as RGB.
        let img: RgbaImage = ImageBuffer::from_fn(8, 8, |_, _| Rgba([220, 40, 70, 255]));
        let mut src = Vec::new();
        DynamicImage::ImageRgba8(img)
            .write_to(&mut Cursor::new(&mut src), ImageFormat::Png)
            .unwrap();
        let out = process_bytes(&src).unwrap();
        assert_eq!(out.mime, "image/jpeg");
        let decoded = image::load_from_memory(&out.bytes).unwrap().to_rgba8();
        let px = decoded.get_pixel(4, 4).0;
        assert!(px[0] > 190, "red channel wrong: {px:?}");
        assert!(px[1] < 90, "green channel wrong: {px:?}");
        assert!(px[2] < 120, "blue channel wrong: {px:?}");
    }

    #[test]
    fn transparent_image_stays_png_and_keeps_alpha() {
        let src = png_bytes_rgba(64, 32, 100);
        let out = process_bytes(&src).unwrap();
        assert_eq!(out.mime, "image/png");
        let decoded = image::load_from_memory(&out.bytes).unwrap().to_rgba8();
        assert!(decoded.pixels().any(|p| p.0[3] == 100));
    }

    #[test]
    fn corrupt_bytes_fail_cleanly() {
        assert!(process_bytes(b"not an image").is_err());
        assert!(process_rgba(&[1, 2, 3], 10, 10).is_err());
        assert!(process_rgba(&[], 0, 0).is_err());
    }

    /// Build a tiny JPEG with EXIF orientation=6 (rotate 90 CW) by injecting an APP1
    /// segment after SOI. Decoders that read orientation swap the dimensions.
    fn jpeg_with_orientation(w: u32, h: u32, orientation: u16) -> Vec<u8> {
        let base = jpeg_bytes_rgb(w, h);
        // APP1 payload: "Exif\0\0" + TIFF little endian with one IFD entry (0x0112).
        let mut payload: Vec<u8> = Vec::new();
        payload.extend_from_slice(b"Exif\0\0");
        payload.extend_from_slice(b"II\x2a\x00\x08\x00\x00\x00"); // TIFF header, IFD at 8
        payload.extend_from_slice(&1u16.to_le_bytes()); // 1 entry
        payload.extend_from_slice(&0x0112u16.to_le_bytes()); // orientation tag
        payload.extend_from_slice(&3u16.to_le_bytes()); // SHORT
        payload.extend_from_slice(&1u32.to_le_bytes()); // count
        payload.extend_from_slice(&orientation.to_le_bytes());
        payload.extend_from_slice(&0u16.to_le_bytes());
        payload.extend_from_slice(&0u32.to_le_bytes()); // next IFD
        let len = payload.len() + 2;
        let mut out = Vec::new();
        out.extend_from_slice(&base[..2]); // SOI
        out.extend_from_slice(&[0xFF, 0xE1]);
        out.extend_from_slice(&(len as u16).to_be_bytes());
        out.extend_from_slice(&payload);
        out.extend_from_slice(&base[2..]);
        out
    }

    #[test]
    fn exif_orientation_is_applied_before_resize() {
        // 400x200 stored; orientation 6 rotates to 200x400 (portrait) before fitting.
        let src = jpeg_with_orientation(400, 200, 6);
        let out = process_bytes(&src).unwrap();
        assert_eq!((out.width, out.height), (200, 400));
    }
}
