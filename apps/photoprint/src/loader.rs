//! Đọc ảnh và tạo thumbnail trên thread nền.

use bpp_core::PhotoId;
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};

pub const THUMB_SIDE: u32 = 512;

pub enum Loaded {
    Ok { id: PhotoId, width: u32, height: u32, thumb: egui::ColorImage },
    Failed { id: PhotoId, error: String },
    /// Bản nét hơn để vẽ trên trang (cạnh dài `side` px), chỉ đọc cho ảnh đang hiện.
    Preview { id: PhotoId, side: u32, image: egui::ColorImage },
}

pub struct Loader {
    tx: Sender<Loaded>,
    rx: Receiver<Loaded>,
    /// Pool riêng, chừa một nhân CPU cho giao diện khi đọc nhiều ảnh lớn cùng lúc.
    pool: rayon::ThreadPool,
}

impl Loader {
    pub fn new() -> Self {
        let (tx, rx) = channel();
        let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(2).saturating_sub(1).clamp(1, 6);
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .thread_name(|i| format!("doc-anh-{i}"))
            .build()
            .expect("tạo thread đọc ảnh");
        Self { tx, rx, pool }
    }

    pub fn request(&self, ctx: &egui::Context, id: PhotoId, path: PathBuf) {
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        self.pool.spawn(move || {
            let msg = match bpp_imaging::load_with_thumbnail(&path, THUMB_SIDE) {
                Ok(p) => {
                    let size = [p.thumb.width() as usize, p.thumb.height() as usize];
                    let thumb = egui::ColorImage::from_rgba_unmultiplied(size, p.thumb.as_raw());
                    Loaded::Ok { id, width: p.width, height: p.height, thumb }
                }
                Err(e) => Loaded::Failed { id, error: e.to_string() },
            };
            let _ = tx.send(msg);
            ctx.request_repaint();
        });
    }

    /// Đọc lại ảnh ở cạnh dài `side` px để preview trên trang không bị mờ.
    pub fn request_preview(&self, ctx: &egui::Context, id: PhotoId, path: PathBuf, side: u32) {
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        self.pool.spawn(move || {
            match bpp_imaging::load_oriented(&path) {
                Ok(img) => {
                    let p = bpp_imaging::thumbnail(&img, side);
                    let size = [p.width() as usize, p.height() as usize];
                    let image = egui::ColorImage::from_rgba_unmultiplied(size, p.as_raw());
                    let _ = tx.send(Loaded::Preview { id, side, image });
                    ctx.request_repaint();
                }
                Err(e) => log::warn!("Không đọc được bản preview {}: {e}", path.display()),
            }
        });
    }

    pub fn drain(&self) -> Vec<Loaded> {
        self.rx.try_iter().collect()
    }
}

/// Gom file ảnh từ danh sách đường dẫn (file hoặc thư mục, đi sâu 1 cấp).
pub fn collect_images(paths: &[PathBuf]) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for p in paths {
        if p.is_dir() {
            let mut files: Vec<PathBuf> = std::fs::read_dir(p)
                .into_iter()
                .flatten()
                .flatten()
                .map(|e| e.path())
                .filter(|p| p.is_file() && bpp_imaging::is_supported(p))
                .collect();
            files.sort();
            out.extend(files);
        } else if bpp_imaging::is_supported(p) {
            out.push(p.clone());
        }
    }
    out
}
