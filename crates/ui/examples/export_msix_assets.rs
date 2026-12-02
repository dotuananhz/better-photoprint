//! Writes the image assets of the Microsoft Store (MSIX) package from the same
//! drawing code the app uses. `installer/msix/build-msix.ps1` runs it, so the
//! files are not committed:
//!
//! `cargo run -p bpp-ui --example export_msix_assets -- <out-dir>`
//!
//! Each logo is written at scale 100/200/400; the 44 px app icon also gets the
//! `targetsize-*` variants (plain and `altform-unplated`) that the taskbar and
//! Start menu use, so Windows never upscales a small bitmap. `makepri` indexes
//! them into resources.pri.

use bpp_ui::icons::{app_logo_rgba, logo_colors};
use image::{imageops, RgbaImage};
use std::path::{Path, PathBuf};

const SCALES: [u32; 3] = [100, 200, 400];
const TARGET_SIZES: [u32; 7] = [16, 24, 32, 48, 64, 96, 256];

fn logo(px: u32) -> RgbaImage {
    let rgba = app_logo_rgba(px, logo_colors()).expect("render logo");
    RgbaImage::from_raw(px, px, rgba).expect("logo buffer size")
}

/// The logo centered on a transparent canvas, `fill` = logo height / canvas height.
fn centered(w: u32, h: u32, fill: f32) -> RgbaImage {
    let side = ((h as f32) * fill).round() as u32;
    let mut canvas = RgbaImage::new(w, h);
    imageops::overlay(&mut canvas, &logo(side), ((w - side) / 2) as i64, ((h - side) / 2) as i64);
    canvas
}

fn save(dir: &Path, name: &str, img: &RgbaImage) {
    img.save(dir.join(name)).unwrap_or_else(|e| panic!("write {name}: {e}"));
}

fn main() {
    let dir = PathBuf::from(std::env::args().nth(1).unwrap_or_else(|| "target/msix-assets".into()));
    std::fs::create_dir_all(&dir).expect("create output folder");

    for s in SCALES {
        let k = |px: u32| px * s / 100;
        // App list, taskbar, title bar.
        save(&dir, &format!("Square44x44Logo.scale-{s}.png"), &logo(k(44)));
        // Store listing / installer.
        save(&dir, &format!("StoreLogo.scale-{s}.png"), &logo(k(50)));
        // Start menu tiles: the logo sits with some space around it, like other apps.
        save(&dir, &format!("Square150x150Logo.scale-{s}.png"), &centered(k(150), k(150), 0.6));
        save(&dir, &format!("Square71x71Logo.scale-{s}.png"), &centered(k(71), k(71), 0.7));
        save(&dir, &format!("Wide310x150Logo.scale-{s}.png"), &centered(k(310), k(150), 0.6));
    }
    for t in TARGET_SIZES {
        let img = logo(t);
        save(&dir, &format!("Square44x44Logo.targetsize-{t}.png"), &img);
        save(&dir, &format!("Square44x44Logo.targetsize-{t}_altform-unplated.png"), &img);
        save(&dir, &format!("Square44x44Logo.targetsize-{t}_altform-lightunplated.png"), &img);
    }
    println!("wrote MSIX assets to {}", dir.display());
}
