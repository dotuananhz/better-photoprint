//! Simulated printer for other systems (Linux): writes each page as a PNG at
//! 150 DPI in the temp folder, to check layouts during development.

use crate::{Capabilities, PageMetrics, PrintError, PrintPage, PrintSettings, PrinterInfo};
use bpp_core::{PageSetup, RectMm};
use image::{imageops, Rgb, RgbImage};
use std::sync::atomic::{AtomicBool, Ordering};

const NAME: &str = "Simulated printer (PNG)";
const DPI: f32 = 150.0;
const MARGIN_MM: f32 = 4.0;

pub fn show_error_box(title: &str, text: &str) {
    eprintln!("{title}: {text}");
}

pub fn suppress_crash_dialog() {}

pub fn list_printers() -> Result<Vec<PrinterInfo>, PrintError> {
    Ok(vec![PrinterInfo { name: NAME.into(), label: NAME.into(), is_default: true }])
}

pub fn capabilities(_s: &PrintSettings) -> Capabilities {
    Capabilities { duplex: true, ..Default::default() }
}

pub fn page_metrics(s: &PrintSettings) -> Result<PageMetrics, PrintError> {
    let setup = PageSetup { paper: s.paper, orientation: s.orientation, ..Default::default() };
    let (w, h) = setup.page_size_mm();
    Ok(PageMetrics {
        dpi_x: DPI,
        dpi_y: DPI,
        paper_w_mm: w,
        paper_h_mm: h,
        printable: RectMm::new(0.0, 0.0, w, h).shrink(MARGIN_MM),
    })
}

pub fn edit_driver_settings(_hwnd: isize, _s: &mut PrintSettings) -> Result<bool, PrintError> {
    Ok(false)
}

pub fn print(
    s: &PrintSettings,
    job_name: &str,
    pages: Vec<PrintPage>,
    on_page: &mut dyn FnMut(usize, usize),
    cancel: &AtomicBool,
) -> Result<(), PrintError> {
    let m = page_metrics(s)?;
    let dir = std::env::temp_dir().join("better-photoprint");
    std::fs::create_dir_all(&dir).map_err(|e| PrintError::Other(e.to_string()))?;
    let px = |mm: f32| ((mm / 25.4) * DPI).round() as i64;
    let n = pages.len();
    for (i, page) in pages.into_iter().enumerate() {
        if cancel.load(Ordering::Relaxed) {
            return Err(PrintError::Cancelled);
        }
        on_page(i, n);
        let mut canvas = RgbImage::from_pixel(px(m.paper_w_mm) as u32, px(m.paper_h_mm) as u32, Rgb([255, 255, 255]));
        for item in page {
            // Only the part inside the printable area reaches the paper.
            let Some(vis) = item.dst.intersect(&m.printable) else { continue };
            let (w, h) = (px(item.dst.w) as u32, px(item.dst.h) as u32);
            if let Some(bmp) = (item.render)(w.max(1), h.max(1)) {
                let cx = px(vis.x - item.dst.x) as u32;
                let cy = px(vis.y - item.dst.y) as u32;
                let part = imageops::crop_imm(&bmp, cx, cy, px(vis.w) as u32, px(vis.h) as u32).to_image();
                imageops::overlay(&mut canvas, &part, px(vis.x), px(vis.y));
            }
        }
        let path = dir.join(format!("{}-trang-{}.png", sanitize(job_name), i + 1));
        canvas.save(&path).map_err(|e| PrintError::Other(e.to_string()))?;
        log::info!("Đã ghi {}", path.display());
    }
    Ok(())
}

fn sanitize(s: &str) -> String {
    s.chars().map(|c| if c.is_alphanumeric() { c } else { '-' }).collect()
}
