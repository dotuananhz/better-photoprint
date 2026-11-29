//! Chạy các việc liên quan máy in trên thread nền: lấy danh sách máy in,
//! đo vùng in được, và in.

use bpp_core::{Document, PhotoId};
use bpp_print_win::{Capabilities, PageMetrics, PrintError, PrintItem, PrintPage, PrintSettings, PrinterInfo};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};

pub enum PrintMsg {
    Printers(Result<Vec<PrinterInfo>, PrintError>),
    Metrics { key: MetricsKey, result: Result<(PageMetrics, Capabilities), PrintError> },
    Progress { page: usize, total: usize },
    Done(Result<usize, PrintError>),
}

/// Thiết lập mà vùng in được phụ thuộc vào.
#[derive(Clone, Debug, PartialEq)]
pub struct MetricsKey {
    pub printer: String,
    pub paper: bpp_core::PaperSize,
    pub orientation: bpp_core::Orientation,
    pub driver: Option<Vec<u8>>,
    pub keep_driver_paper: bool,
}

impl MetricsKey {
    pub fn of(s: &PrintSettings) -> Self {
        Self {
            printer: s.printer.clone(),
            paper: s.paper,
            orientation: s.orientation,
            driver: s.driver_devmode.clone(),
            keep_driver_paper: s.keep_driver_paper,
        }
    }
}

pub struct PrintWorker {
    tx: Sender<PrintMsg>,
    rx: Receiver<PrintMsg>,
    pub cancel: Arc<AtomicBool>,
}

impl PrintWorker {
    pub fn new() -> Self {
        let (tx, rx) = channel();
        Self { tx, rx, cancel: Arc::new(AtomicBool::new(false)) }
    }

    pub fn drain(&self) -> Vec<PrintMsg> {
        self.rx.try_iter().collect()
    }

    pub fn load_printers(&self, ctx: &egui::Context) {
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(PrintMsg::Printers(bpp_print_win::list_printers()));
            ctx.request_repaint();
        });
    }

    pub fn query_metrics(&self, ctx: &egui::Context, settings: PrintSettings) {
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let key = MetricsKey::of(&settings);
            let result = bpp_print_win::page_metrics(&settings)
                .map(|m| (m, bpp_print_win::capabilities(&settings.printer)));
            let _ = tx.send(PrintMsg::Metrics { key, result });
            ctx.request_repaint();
        });
    }

    pub fn print(&self, ctx: &egui::Context, settings: PrintSettings, doc: &Document, page_list: &[usize]) {
        let pages = build_pages(doc, page_list, !settings.color);
        let n = pages.len();
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        let cancel = self.cancel.clone();
        cancel.store(false, Ordering::Relaxed);
        std::thread::spawn(move || {
            let tx2 = tx.clone();
            let ctx2 = ctx.clone();
            let mut on_page = move |page: usize, total: usize| {
                let _ = tx2.send(PrintMsg::Progress { page, total });
                ctx2.request_repaint();
            };
            let r = bpp_print_win::print(&settings, "Better PhotoPrint", pages, &mut on_page, &cancel).map(|_| n);
            let _ = tx.send(PrintMsg::Done(r));
            ctx.request_repaint();
        });
    }
}

/// Dựng các trang cần in (`page_list`, chỉ số từ 0): mỗi ô có ảnh thành một
/// `PrintItem` tự đọc và dựng ảnh khi được gọi.
/// `grayscale`: chuyển ảnh sang đen trắng trước khi gửi máy in (không phải
/// driver nào cũng tôn trọng thiết lập đen trắng trong DEVMODE).
pub fn build_pages(doc: &Document, page_list: &[usize], grayscale: bool) -> Vec<PrintPage> {
    // Ảnh dùng ở nhiều ô chỉ đọc một lần cho mỗi lần in.
    let cache: Arc<Mutex<HashMap<PhotoId, Arc<bpp_imaging::image::DynamicImage>>>> = Arc::default();
    let mut pages = Vec::new();
    for &page in page_list.iter().filter(|&&p| p < doc.pages.len()) {
        let mut items = Vec::new();
        for cell in 0..doc.pages[page].cells.len() {
            let r = bpp_core::CellRef { page, cell };
            let Some((placement, content, photo)) = doc.placement(r) else { continue };
            let path: PathBuf = photo.path.clone();
            let id = photo.id;
            let rotation = content.rotation;
            let src = placement.src;
            let cache = cache.clone();
            items.push(PrintItem {
                dst: placement.dst,
                render: Box::new(move |w, h| {
                    let img = {
                        let mut c = cache.lock().ok()?;
                        if let Some(img) = c.get(&id) {
                            img.clone()
                        } else {
                            // Chỉ giữ một ảnh gốc trong bộ nhớ tại một thời điểm.
                            c.clear();
                            let img = Arc::new(bpp_imaging::load_oriented(&path).ok()?);
                            c.insert(id, img.clone());
                            img
                        }
                    };
                    let mut out = bpp_imaging::render_region(&img, rotation, src, w, h);
                    if grayscale {
                        to_grayscale(&mut out);
                    }
                    Some(out)
                }),
            });
        }
        pages.push(items);
    }
    pages
}

/// Đổi ảnh RGB sang đen trắng tại chỗ (độ sáng theo Rec. 709).
fn to_grayscale(img: &mut bpp_imaging::image::RgbImage) {
    for px in img.pixels_mut() {
        let [r, g, b] = px.0;
        let y = (0.2126 * r as f32 + 0.7152 * g as f32 + 0.0722 * b as f32).round().clamp(0.0, 255.0) as u8;
        px.0 = [y, y, y];
    }
}

/// Đọc chuỗi chọn trang kiểu "1-3, 5" (đánh số từ 1) thành chỉ số trang từ 0,
/// đã sắp xếp, không trùng. Trang ngoài `1..=total` bị bỏ qua.
pub fn parse_page_range(text: &str, total: usize) -> Result<Vec<usize>, String> {
    let mut out = Vec::new();
    for part in text.split([',', ';']).map(str::trim).filter(|p| !p.is_empty()) {
        let num = |x: &str| x.trim().parse::<usize>().map_err(|_| format!("\"{part}\" không phải số trang"));
        let (a, b) = match part.split_once(['-', '–']) {
            Some((a, b)) => (num(a)?, if b.trim().is_empty() { total } else { num(b)? }),
            None => {
                let n = num(part)?;
                (n, n)
            }
        };
        let (a, b) = (a.min(b), a.max(b));
        out.extend((a.max(1)..=b.min(total)).map(|n| n - 1));
    }
    out.sort_unstable();
    out.dedup();
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::parse_page_range;

    #[test]
    fn page_range() {
        assert_eq!(parse_page_range("1-3, 5", 6).unwrap(), vec![0, 1, 2, 4]);
        assert_eq!(parse_page_range("4-", 6).unwrap(), vec![3, 4, 5]);
        assert_eq!(parse_page_range("3,1,3, 9", 4).unwrap(), vec![0, 2]);
        assert_eq!(parse_page_range("5-2", 6).unwrap(), vec![1, 2, 3, 4]);
        assert!(parse_page_range("a", 3).is_err());
        assert!(parse_page_range("", 3).unwrap().is_empty());
    }
}
