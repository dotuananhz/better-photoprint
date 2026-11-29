//! Loads photos and makes thumbnails on background threads.

use bpp_core::PhotoId;
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};

pub const THUMB_SIDE: u32 = 512;

pub enum Loaded {
    Ok { id: PhotoId, width: u32, height: u32, thumb: egui::ColorImage },
    Failed { id: PhotoId, error: String },
    /// Sharper copy for drawing on the page (long side `side` px), only loaded for visible photos.
    Preview { id: PhotoId, side: u32, image: egui::ColorImage },
}

pub struct Loader {
    tx: Sender<Loaded>,
    rx: Receiver<Loaded>,
    /// Dedicated pool that leaves one CPU core for the UI while loading many large photos.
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

    /// Reload the photo with a long side of `side` px so the page preview is not blurry.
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

/// Collect image files from a list of paths (files or folders, one level deep).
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
