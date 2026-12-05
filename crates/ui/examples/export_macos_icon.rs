//! Writes the 1024 px macOS app icon (`icon-macos-1024.png`): on Apple's icon grid, a
//! dark green rounded square (824 px of 1024) with a soft shadow and the logo in its
//! middle. `installer/macos/build-dmg.sh` and `build-mas.sh` scale it down for the .icns.
//!
//! Run after changing the logo:
//! `cargo run -p bpp-ui --example export_macos_icon -- apps/photoprint/assets`

use bpp_ui::icons::macos_icon_rgba;
use std::path::PathBuf;

fn main() {
    let dir = PathBuf::from(std::env::args().nth(1).unwrap_or_else(|| "apps/photoprint/assets".into()));
    let rgba = macos_icon_rgba(1024).expect("render icon");
    let img = image::RgbaImage::from_raw(1024, 1024, rgba).expect("icon buffer size");
    let path = dir.join("icon-macos-1024.png");
    img.save(&path).expect("write icon");
    println!("wrote {}", path.display());
}
