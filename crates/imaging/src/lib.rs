//! Image processing: reading files, EXIF rotation, downscaling, cropping and rendering
//! bitmaps at the printer's exact pixel size.

use bpp_core::{Rotation, UvRect};
use image::imageops::FilterType;
use image::{DynamicImage, ImageDecoder, ImageReader, RgbImage, RgbaImage};
use std::path::Path;

pub use image;

/// File extensions the app accepts.
pub const EXTENSIONS: [&str; 9] = ["jpg", "jpeg", "png", "webp", "bmp", "tif", "tiff", "gif", "jfif"];

pub fn is_supported(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| EXTENSIONS.iter().any(|x| x.eq_ignore_ascii_case(e)))
}

#[derive(Debug)]
pub struct ImagingError(pub String);

impl std::fmt::Display for ImagingError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ImagingError {}

impl From<image::ImageError> for ImagingError {
    fn from(e: image::ImageError) -> Self {
        ImagingError(e.to_string())
    }
}

impl From<std::io::Error> for ImagingError {
    fn from(e: std::io::Error) -> Self {
        ImagingError(e.to_string())
    }
}

/// Read a photo and apply its EXIF Orientation tag (phone photos).
pub fn load_oriented(path: &Path) -> Result<DynamicImage, ImagingError> {
    let reader = ImageReader::open(path)?.with_guessed_format()?;
    let mut decoder = reader.into_decoder()?;
    let orientation = decoder.orientation().unwrap_or(image::metadata::Orientation::NoTransforms);
    let mut img = DynamicImage::from_decoder(decoder)?;
    img.apply_orientation(orientation);
    Ok(img)
}

/// RGBA thumbnail with a long side of at most `max_side` pixels.
pub fn thumbnail(img: &DynamicImage, max_side: u32) -> RgbaImage {
    let (w, h) = (img.width(), img.height());
    if w.max(h) <= max_side {
        return img.to_rgba8();
    }
    img.resize(max_side, max_side, FilterType::Triangle).to_rgba8()
}

/// A loaded photo with its original size (after EXIF) and a thumbnail.
pub struct LoadedPhoto {
    pub width: u32,
    pub height: u32,
    pub thumb: RgbaImage,
}

pub fn load_with_thumbnail(path: &Path, max_side: u32) -> Result<LoadedPhoto, ImagingError> {
    let img = load_oriented(path)?;
    Ok(LoadedPhoto { width: img.width(), height: img.height(), thumb: thumbnail(&img, max_side) })
}

/// Render an RGB bitmap of exactly `out_w` x `out_h` pixels for one cell:
/// rotate by `rotation`, crop region `src` (rotated photo coordinates), then resize.
pub fn render_region(img: &DynamicImage, rotation: Rotation, src: UvRect, out_w: u32, out_h: u32) -> RgbImage {
    let rotated = match rotation.quarter_turns() {
        0 => None,
        1 => Some(img.rotate90()),
        2 => Some(img.rotate180()),
        _ => Some(img.rotate270()),
    };
    let img = rotated.as_ref().unwrap_or(img);
    let (w, h) = (img.width() as f32, img.height() as f32);
    let x0 = (src.u0.clamp(0.0, 1.0) * w).floor() as u32;
    let y0 = (src.v0.clamp(0.0, 1.0) * h).floor() as u32;
    let x1 = ((src.u1.clamp(0.0, 1.0) * w).ceil() as u32).max(x0 + 1).min(img.width());
    let y1 = ((src.v1.clamp(0.0, 1.0) * h).ceil() as u32).max(y0 + 1).min(img.height());
    let cropped = img.crop_imm(x0, y0, x1 - x0, y1 - y0);
    let out_w = out_w.max(1);
    let out_h = out_h.max(1);
    // Lanczos3 for sharp prints; CatmullRom is faster when upscaling a lot.
    let filter = if cropped.width() >= out_w { FilterType::Lanczos3 } else { FilterType::CatmullRom };
    cropped.resize_exact(out_w, out_h, filter).to_rgb8()
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgb;

    #[test]
    fn region_rotates_then_crops() {
        // 4x2 image: left half red, right half blue.
        let mut src = RgbImage::new(4, 2);
        for (x, _, p) in src.enumerate_pixels_mut() {
            *p = if x < 2 { Rgb([255, 0, 0]) } else { Rgb([0, 0, 255]) };
        }
        let img = DynamicImage::ImageRgb8(src);
        // Rotate 90° cw: the left half (red) ends up on top.
        let out = render_region(&img, Rotation(1), UvRect { u0: 0.0, v0: 0.0, u1: 1.0, v1: 0.5 }, 2, 2);
        assert_eq!(out.get_pixel(0, 0), &Rgb([255, 0, 0]));
        assert_eq!(out.get_pixel(1, 1), &Rgb([255, 0, 0]));
    }

    #[test]
    fn supported_extensions() {
        assert!(is_supported(Path::new("a/IMG_1.JPG")));
        assert!(!is_supported(Path::new("a/notes.txt")));
    }
}
