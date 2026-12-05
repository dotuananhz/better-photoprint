//! Printing.
//!
//! On Windows this uses Win32 GDI (see `gdi.rs`). On macOS it sends a PDF of
//! the pages to CUPS, the macOS printing system (see `cups.rs`). Elsewhere there
//! is a simulated printer for development: each page is written as a PNG file.

use bpp_core::{Orientation, PaperSize, RectMm};
use image::RgbImage;
use std::sync::atomic::AtomicBool;

#[cfg(windows)]
#[allow(unsafe_code)]
mod gdi;
#[cfg(windows)]
use gdi as backend;

#[cfg(target_os = "macos")]
#[allow(unsafe_code)]
mod cups;
#[cfg(target_os = "macos")]
use cups as backend;

#[cfg(any(target_os = "macos", test))]
mod pdf;

#[cfg(not(any(windows, target_os = "macos")))]
mod simulated;
#[cfg(not(any(windows, target_os = "macos")))]
use simulated as backend;

/// The printer driver has its own settings dialog ([`edit_driver_settings`]).
/// On macOS the dialog's useful parts (paper type, borderless) are in the app instead.
pub const HAS_DRIVER_DIALOG: bool = cfg!(windows);

/// Printing only writes PNG files (no real printing on this platform).
pub const SIMULATED: bool = cfg!(not(any(windows, target_os = "macos")));

/// Highest resolution the app renders itself; above it, GDI does the scaling.
pub const MAX_RENDER_DPI: f32 = 600.0;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PrinterInfo {
    /// The name the system knows the printer by (the CUPS queue name on macOS).
    pub name: String,
    /// The name to show the user.
    pub label: String,
    pub is_default: bool,
}

/// Settings for one print job.
#[derive(Clone, Debug, PartialEq)]
pub struct PrintSettings {
    pub printer: String,
    pub paper: PaperSize,
    pub orientation: Orientation,
    pub copies: u16,
    pub duplex: bool,
    pub high_quality: bool,
    /// Print in color (`false`: black and white).
    pub color: bool,
    /// DEVMODE returned by the driver's dialog (paper type, borderless...).
    pub driver_devmode: Option<Vec<u8>>,
    /// Keep the driver's paper code (e.g. "A4 borderless") instead of the standard one.
    pub keep_driver_paper: bool,
    /// Print to the edge of the paper, when the printer can (macOS; on Windows
    /// borderless is chosen in the driver dialog).
    pub borderless: bool,
    /// Paper type, one of [`Capabilities::media_types`] (macOS).
    pub media_type: Option<String>,
}

impl PrintSettings {
    pub fn new(printer: impl Into<String>, paper: PaperSize, orientation: Orientation) -> Self {
        Self {
            printer: printer.into(),
            paper,
            orientation,
            copies: 1,
            duplex: false,
            high_quality: true,
            color: true,
            driver_devmode: None,
            keep_driver_paper: false,
            borderless: false,
            media_type: None,
        }
    }
}

/// The printer's real page geometry with the current settings.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PageMetrics {
    pub dpi_x: f32,
    pub dpi_y: f32,
    /// Size of the whole sheet, mm.
    pub paper_w_mm: f32,
    pub paper_h_mm: f32,
    /// Area the printer can print, mm, from the top-left corner of the sheet.
    pub printable: RectMm,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Capabilities {
    pub duplex: bool,
    /// Can print without margins on this paper size (only reported on macOS).
    pub borderless: bool,
    /// Paper types the printer offers: (value, name to show). Only on macOS.
    pub media_types: Vec<(String, String)>,
}

/// A photo to print: its position on the page (mm) and a function that renders an
/// RGB bitmap at the requested pixel size. It is called while printing, one photo
/// at a time, so not every photo is held in memory at once.
pub struct PrintItem {
    pub dst: RectMm,
    pub render: Box<dyn Fn(u32, u32) -> Option<RgbImage> + Send>,
}

pub type PrintPage = Vec<PrintItem>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PrintError {
    NoPrinter,
    Cancelled,
    Win32(String),
    /// An error from CUPS, the macOS printing system.
    Cups(String),
    Other(String),
}

use bpp_core::tr;

impl std::fmt::Display for PrintError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PrintError::NoPrinter => f.write_str(tr("Không tìm thấy máy in", "No printer found")),
            PrintError::Cancelled => f.write_str(tr("Đã huỷ lệnh in", "Print job cancelled")),
            PrintError::Win32(s) => write!(f, "{}: {s}", tr("Lỗi Windows", "Windows error")),
            PrintError::Cups(s) => write!(f, "{}: {s}", tr("Lỗi hệ thống in", "Printing system error")),
            PrintError::Other(s) => f.write_str(s),
        }
    }
}

impl std::error::Error for PrintError {}

/// Show a blocking error message (a message box on Windows and macOS; stderr elsewhere).
/// Works before the app window exists, e.g. when the app cannot start.
pub fn show_error_box(title: &str, text: &str) {
    backend::show_error_box(title, text)
}

/// Turn off Windows' crash dialog for this process (no-op elsewhere).
pub fn suppress_crash_dialog() {
    backend::suppress_crash_dialog()
}

/// Installed printers, the default one first.
pub fn list_printers() -> Result<Vec<PrinterInfo>, PrintError> {
    let mut list = backend::list_printers()?;
    list.sort_by_key(|p| !p.is_default);
    Ok(list)
}

/// What the printer can do with these settings (paper size matters for borderless).
pub fn capabilities(settings: &PrintSettings) -> Capabilities {
    backend::capabilities(settings)
}

pub fn page_metrics(settings: &PrintSettings) -> Result<PageMetrics, PrintError> {
    backend::page_metrics(settings)
}

/// Open the driver's own properties dialog. Returns `true` if the user
/// clicked OK. `hwnd` is the parent window (0 if none).
pub fn edit_driver_settings(hwnd: isize, settings: &mut PrintSettings) -> Result<bool, PrintError> {
    backend::edit_driver_settings(hwnd, settings)
}

/// Print the pages. `on_page(i, n)` is called before page `i` is printed.
/// Set `cancel` to true to stop part way through.
pub fn print(
    settings: &PrintSettings,
    job_name: &str,
    pages: Vec<PrintPage>,
    on_page: &mut dyn FnMut(usize, usize),
    cancel: &AtomicBool,
) -> Result<(), PrintError> {
    if settings.printer.is_empty() {
        return Err(PrintError::NoPrinter);
    }
    backend::print(settings, job_name, pages, on_page, cancel)
}

/// Pixels to render for a cell `mm` wide at `dpi`, capped at [`MAX_RENDER_DPI`].
pub fn render_pixels(mm: f32, dpi: f32) -> u32 {
    ((mm / 25.4) * dpi.min(MAX_RENDER_DPI)).round().max(1.0) as u32
}

/// Convert mm to device pixels, measured from the corner of the printable area.
pub fn mm_to_device(mm: f32, dpi: f32, offset_px: f32) -> i32 {
    ((mm / 25.4) * dpi - offset_px).round() as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn device_coordinates() {
        // 148.5 mm at 600 DPI = 3508 px; physical margin 100 px.
        assert_eq!(mm_to_device(148.5, 600.0, 100.0), 3408);
        assert_eq!(render_pixels(210.0, 1200.0), 4961);
    }
}
