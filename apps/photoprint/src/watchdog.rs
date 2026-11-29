//! Hang detection: a background thread requests a repaint every second and logs
//! when a frame does not finish within a few seconds, with the step in progress.
//! The log is `%TEMP%\better-photoprint\treo.log`; attach it when reporting a hang.

use std::io::Write;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

static LAST_FRAME_MS: AtomicU64 = AtomicU64::new(0);
static FRAME_START_MS: AtomicU64 = AtomicU64::new(0);
/// Slowest frame since the app started (ms), for testing.
pub static SLOWEST_FRAME_MS: AtomicU64 = AtomicU64::new(0);
static IN_FRAME: AtomicBool = AtomicBool::new(false);
static PHASE: Mutex<&'static str> = Mutex::new("khởi động");

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

/// Record the step in progress (to know where a hang happens).
pub fn phase(name: &'static str) {
    if let Ok(mut p) = PHASE.lock() {
        *p = name;
    }
}

pub fn frame_start() {
    IN_FRAME.store(true, Ordering::Relaxed);
    FRAME_START_MS.store(now_ms(), Ordering::Relaxed);
    phase("đầu khung hình");
}

pub fn frame_end() {
    IN_FRAME.store(false, Ordering::Relaxed);
    let took = now_ms().saturating_sub(FRAME_START_MS.load(Ordering::Relaxed));
    SLOWEST_FRAME_MS.fetch_max(took, Ordering::Relaxed);
    if took > 500 {
        log::warn!("Khung hình chậm: {took} ms");
    }
    phase("ngoài mã của app (egui / wgpu / Windows)");
    LAST_FRAME_MS.store(now_ms(), Ordering::Relaxed);
}

pub fn log_path() -> std::path::PathBuf {
    std::env::temp_dir().join("better-photoprint").join("treo.log")
}

pub fn start(ctx: egui::Context) {
    LAST_FRAME_MS.store(now_ms(), Ordering::Relaxed);
    let _ = std::thread::Builder::new().name("watchdog".into()).spawn(move || {
        let mut reported = false;
        loop {
            std::thread::sleep(Duration::from_millis(1000));
            // Request a repaint so "no frame" only happens when the UI is really stuck.
            ctx.request_repaint();
            let stalled_ms = now_ms().saturating_sub(LAST_FRAME_MS.load(Ordering::Relaxed));
            if stalled_ms > 4000 && !reported {
                reported = true;
                let phase = PHASE.lock().map(|p| *p).unwrap_or("?");
                let inside = IN_FRAME.load(Ordering::Relaxed);
                let msg = format!(
                    "[{}] Giao diện không phản hồi {} giây. Bước cuối: {phase} (trong mã app: {inside})\n",
                    now_ms() / 1000,
                    stalled_ms / 1000
                );
                log::error!("{msg}");
                let path = log_path();
                if let Some(dir) = path.parent() {
                    let _ = std::fs::create_dir_all(dir);
                }
                if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&path) {
                    let _ = f.write_all(msg.as_bytes());
                }
            } else if stalled_ms < 2000 && reported {
                reported = false;
                log::warn!("Giao diện đã phản hồi lại");
            }
        }
    });
}
