//! Startup safety net, so the app never fails silently (release builds have no console):
//!
//! - every start, the renderer in use and any error are appended to
//!   `%TEMP%\better-photoprint\startup.log`;
//! - if the default renderer (wgpu: DirectX 12 / Vulkan) fails before the first frame,
//!   by returning an error or by panicking, the app restarts itself once with the
//!   OpenGL renderer (winit cannot create a second event loop in the same process);
//! - if that fails too, or the UI thread panics later, a message box explains what happened.

use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

/// `BPP_RENDERER=glow` forces OpenGL.
const ENV_RENDERER: &str = "BPP_RENDERER";
/// Set on the process restarted with OpenGL, so it never restarts again.
const ENV_FALLBACK: &str = "BPP_RENDERER_FALLBACK";

/// The first frame has been drawn: the renderer works.
static RUNNING: AtomicBool = AtomicBool::new(false);
static USING_GLOW: AtomicBool = AtomicBool::new(false);

pub fn log_path() -> PathBuf {
    std::env::temp_dir().join("better-photoprint").join("startup.log")
}

/// Append a line to the startup log (and the normal log).
pub fn log(msg: &str) {
    log::info!("{msg}");
    let path = log_path();
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&path) {
        let secs = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let _ = writeln!(f, "[{secs}] {msg}");
    }
}

/// The renderer to start with: wgpu unless OpenGL is forced or this is the fallback run.
pub fn renderer() -> eframe::Renderer {
    let glow = std::env::var(ENV_RENDERER).as_deref() == Ok("glow") || std::env::var_os(ENV_FALLBACK).is_some();
    USING_GLOW.store(glow, Ordering::Relaxed);
    if glow {
        eframe::Renderer::Glow
    } else {
        eframe::Renderer::Wgpu
    }
}

/// Called after every frame; the first call records that startup succeeded.
pub fn mark_running() {
    if !RUNNING.swap(true, Ordering::Relaxed) {
        let r = if USING_GLOW.load(Ordering::Relaxed) { "OpenGL" } else { "wgpu" };
        log(&format!("first frame drawn ({r})"));
    }
}

/// Whether a failure now should be retried with OpenGL.
fn can_fall_back() -> bool {
    !RUNNING.load(Ordering::Relaxed) && !USING_GLOW.load(Ordering::Relaxed)
}

/// Start a new copy of the app with OpenGL. Returns `true` if it was started.
fn relaunch_with_glow(reason: &str) -> bool {
    log(&format!("wgpu failed before the first frame ({reason}); restarting with OpenGL"));
    let Ok(exe) = std::env::current_exe() else { return false };
    std::process::Command::new(exe)
        .args(std::env::args_os().skip(1))
        .env(ENV_RENDERER, "glow")
        .env(ENV_FALLBACK, "1")
        .spawn()
        .is_ok()
}

/// Tell the user the app could not run, with the error and where the log is.
pub fn fatal(error: &str) {
    log(&format!("fatal: {error}"));
    let text = format!(
        "Better PhotoPrint gặp lỗi và không thể tiếp tục.\n\n{error}\n\nChi tiết được ghi trong:\n{}\n\nHãy gửi file này khi báo lỗi.",
        log_path().display()
    );
    bpp_print_win::show_error_box("Better PhotoPrint", &text);
}

/// Handle the error eframe returned. Returns `true` if a fallback copy took over.
pub fn on_run_error(error: &str) -> bool {
    log(&format!("eframe error: {error}"));
    if can_fall_back() && relaunch_with_glow(error) {
        return true;
    }
    fatal(error);
    false
}

/// Log every panic; a panic on the UI thread falls back to OpenGL before the first
/// frame, and otherwise shows a message box. Background-thread panics are only logged.
pub fn install_panic_hook() {
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let thread = std::thread::current();
        let name = thread.name().unwrap_or("?").to_string();
        let msg = info
            .payload()
            .downcast_ref::<&str>()
            .map(|s| s.to_string())
            .or_else(|| info.payload().downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "unknown panic".into());
        let at = info.location().map(|l| format!(" at {}:{}", l.file(), l.line())).unwrap_or_default();
        log(&format!("panic on thread '{name}': {msg}{at}"));
        default(info);
        if name == "main" {
            if can_fall_back() && relaunch_with_glow(&msg) {
                std::process::exit(1);
            }
            fatal(&format!("{msg}{at}"));
        }
    }));
}
