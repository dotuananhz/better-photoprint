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

    pub fn print(&self, ctx: &egui::Context, settings: PrintSettings, doc: &Document) {
        let pages = build_pages(doc);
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

/// Dựng danh sách trang cần in từ tài liệu: bỏ qua trang trống, mỗi ô có
/// ảnh thành một `PrintItem` tự đọc và dựng ảnh khi được gọi.
pub fn build_pages(doc: &Document) -> Vec<PrintPage> {
    // Ảnh dùng ở nhiều ô chỉ đọc một lần cho mỗi lần in.
    let cache: Arc<Mutex<HashMap<PhotoId, Arc<bpp_imaging::image::DynamicImage>>>> = Arc::default();
    let mut pages = Vec::new();
    for page in doc.printable_pages() {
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
                    Some(bpp_imaging::render_region(&img, rotation, src, w, h))
                }),
            });
        }
        pages.push(items);
    }
    pages
}
