//! Writes the app icon files from the same drawing code the app uses:
//! `app.ico` (16–256 px, embedded in the .exe) and `icon-512.png`.
//!
//! Run after changing the logo:
//! `cargo run -p bpp-ui --example export_logo -- apps/photoprint/assets`

use bpp_ui::icons::{app_logo_rgba, logo_colors};
use std::io::Cursor;
use std::path::PathBuf;

const TILE: [u8; 3] = [24, 24, 27];
const ICO_SIZES: [u32; 7] = [16, 24, 32, 48, 64, 128, 256];

fn png(px: u32) -> Vec<u8> {
    let rgba = app_logo_rgba(px, logo_colors(TILE)).expect("render logo");
    let img = image::RgbaImage::from_raw(px, px, rgba).expect("logo buffer size");
    let mut out = Cursor::new(Vec::new());
    img.write_to(&mut out, image::ImageFormat::Png).expect("encode png");
    out.into_inner()
}

/// ICO file with PNG-compressed entries (supported since Windows Vista).
fn ico(sizes: &[u32]) -> Vec<u8> {
    let images: Vec<Vec<u8>> = sizes.iter().map(|&s| png(s)).collect();
    let mut out = Vec::new();
    out.extend_from_slice(&0u16.to_le_bytes()); // reserved
    out.extend_from_slice(&1u16.to_le_bytes()); // type: icon
    out.extend_from_slice(&(sizes.len() as u16).to_le_bytes());
    let mut offset = 6 + 16 * sizes.len() as u32;
    for (&s, data) in sizes.iter().zip(&images) {
        let dim = if s >= 256 { 0u8 } else { s as u8 }; // 0 means 256
        out.extend_from_slice(&[dim, dim, 0, 0]); // width, height, palette, reserved
        out.extend_from_slice(&1u16.to_le_bytes()); // color planes
        out.extend_from_slice(&32u16.to_le_bytes()); // bits per pixel
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&offset.to_le_bytes());
        offset += data.len() as u32;
    }
    for data in images {
        out.extend_from_slice(&data);
    }
    out
}

fn main() {
    let dir = PathBuf::from(std::env::args().nth(1).unwrap_or_else(|| "apps/photoprint/assets".into()));
    std::fs::create_dir_all(&dir).expect("create output folder");
    std::fs::write(dir.join("app.ico"), ico(&ICO_SIZES)).expect("write app.ico");
    std::fs::write(dir.join("icon-512.png"), png(512)).expect("write icon-512.png");
    println!("wrote {} and {}", dir.join("app.ico").display(), dir.join("icon-512.png").display());
}
