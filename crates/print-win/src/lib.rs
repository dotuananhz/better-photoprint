//! In ra máy in.
//!
//! Trên Windows dùng Win32 GDI (xem `gdi.rs`). Trên hệ khác có một máy in
//! giả lập để phát triển: mỗi trang được ghi thành file PNG.

use bpp_core::{Orientation, PaperSize, RectMm};
use image::RgbImage;
use std::sync::atomic::AtomicBool;

#[cfg(windows)]
#[allow(unsafe_code)]
mod gdi;
#[cfg(windows)]
use gdi as backend;

#[cfg(not(windows))]
mod simulated;
#[cfg(not(windows))]
use simulated as backend;

/// Độ phân giải tối đa app tự dựng ảnh; trên mức này để GDI phóng tiếp.
pub const MAX_RENDER_DPI: f32 = 600.0;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PrinterInfo {
    pub name: String,
    pub is_default: bool,
}

/// Thiết lập một lần in.
#[derive(Clone, Debug, PartialEq)]
pub struct PrintSettings {
    pub printer: String,
    pub paper: PaperSize,
    pub orientation: Orientation,
    pub copies: u16,
    pub duplex: bool,
    pub high_quality: bool,
    /// In màu (`false`: đen trắng).
    pub color: bool,
    /// DEVMODE do hộp thoại của driver trả về (loại giấy, không viền...).
    pub driver_devmode: Option<Vec<u8>>,
    /// Giữ mã khổ giấy của driver (ví dụ "A4 không viền") thay vì mã chuẩn.
    pub keep_driver_paper: bool,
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
        }
    }
}

/// Hình học trang thật của máy in với thiết lập hiện tại.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PageMetrics {
    pub dpi_x: f32,
    pub dpi_y: f32,
    /// Kích thước cả tờ giấy, mm.
    pub paper_w_mm: f32,
    pub paper_h_mm: f32,
    /// Vùng máy in in được, mm, tính từ góc trên trái tờ giấy.
    pub printable: RectMm,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Capabilities {
    pub duplex: bool,
}

/// Một ảnh cần in: vị trí trên trang (mm) và hàm dựng bitmap RGB đúng số
/// pixel được yêu cầu. Hàm được gọi lúc in, lần lượt từng ảnh, để không
/// giữ mọi ảnh trong bộ nhớ cùng lúc.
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
    Other(String),
}

impl std::fmt::Display for PrintError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PrintError::NoPrinter => f.write_str("Không tìm thấy máy in"),
            PrintError::Cancelled => f.write_str("Đã huỷ lệnh in"),
            PrintError::Win32(s) => write!(f, "Lỗi Windows: {s}"),
            PrintError::Other(s) => f.write_str(s),
        }
    }
}

impl std::error::Error for PrintError {}

/// Danh sách máy in đã cài, máy mặc định đứng đầu.
pub fn list_printers() -> Result<Vec<PrinterInfo>, PrintError> {
    let mut list = backend::list_printers()?;
    list.sort_by_key(|p| !p.is_default);
    Ok(list)
}

pub fn capabilities(printer: &str) -> Capabilities {
    backend::capabilities(printer)
}

pub fn page_metrics(settings: &PrintSettings) -> Result<PageMetrics, PrintError> {
    backend::page_metrics(settings)
}

/// Mở hộp thoại thuộc tính riêng của driver. Trả về `true` nếu người dùng
/// bấm OK. `hwnd` là cửa sổ cha (0 nếu không có).
pub fn edit_driver_settings(hwnd: isize, settings: &mut PrintSettings) -> Result<bool, PrintError> {
    backend::edit_driver_settings(hwnd, settings)
}

/// In các trang. `on_page(i, n)` được gọi trước khi in trang thứ `i`.
/// Đặt `cancel` thành true để dừng giữa chừng.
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

/// Số pixel cần dựng cho một ô rộng `mm` ở `dpi`, giới hạn ở [`MAX_RENDER_DPI`].
pub fn render_pixels(mm: f32, dpi: f32) -> u32 {
    ((mm / 25.4) * dpi.min(MAX_RENDER_DPI)).round().max(1.0) as u32
}

/// Đổi mm sang pixel thiết bị, tính từ góc vùng in được.
pub fn mm_to_device(mm: f32, dpi: f32, offset_px: f32) -> i32 {
    ((mm / 25.4) * dpi - offset_px).round() as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn device_coordinates() {
        // 148.5 mm ở 600 DPI = 3508 px; lề vật lý 100 px.
        assert_eq!(mm_to_device(148.5, 600.0, 100.0), 3408);
        assert_eq!(render_pixels(210.0, 1200.0), 4961);
    }
}
