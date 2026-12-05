//! Startup safety net, so the app never fails silently (release builds have no console).
//!
//! A normal launch is a small *launcher* process that starts the real app as a child
//! process with one renderer, wgpu (DirectX 12 / Vulkan) or OpenGL, and waits for it:
//!
//! - if the child dies before it has run steadily for a couple of seconds, for any
//!   reason, including a crash inside the graphics driver that no Rust code can catch,
//!   the launcher tries the other renderer;
//! - the renderer that runs steadily is remembered (`renderer.txt`) and tried first
//!   next time, so a PC where DirectX 12 crashes goes straight to OpenGL;
//! - if every renderer fails, or the app crashes later on, a message box says so.
//!
//! Every step is appended to `%TEMP%\better-photoprint\startup.log`.
//! The launcher only runs on Windows; elsewhere the app starts directly with wgpu.
//! `BPP_RENDERER=glow|wgpu` runs the app directly with that renderer (no launcher).

use bpp_core::{tr, trf};
use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const ENV_RENDERER: &str = "BPP_RENDERER";
/// Set on the child process started by the launcher.
const ENV_CHILD: &str = "BPP_CHILD";
/// Testing only, see `mark_running`.
const ENV_TEST_CRASH: &str = "BPP_TEST_CRASH";
/// How long the app must keep drawing before its renderer counts as working.
const STABLE_AFTER: Duration = Duration::from_secs(2);

static IS_CHILD: AtomicBool = AtomicBool::new(false);
/// This process is the launcher (only for labelling the log).
static SUPERVISING: AtomicBool = AtomicBool::new(false);
static RENDERER: OnceLock<&'static str> = OnceLock::new();
static FIRST_FRAME: OnceLock<Instant> = OnceLock::new();
static STABLE: AtomicBool = AtomicBool::new(false);

pub fn log_path() -> PathBuf {
    std::env::temp_dir().join("better-photoprint").join("startup.log")
}

/// The remembered renderer, kept with the user's app data (not in %TEMP%).
fn pref_path() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    base.join("better-photoprint").join("renderer.txt")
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
        let who = if SUPERVISING.load(Ordering::Relaxed) { "launcher" } else { "app" };
        let _ = writeln!(f, "[{secs}] {who} {}: {msg}", std::process::id());
    }
}

fn to_renderer(name: &str) -> eframe::Renderer {
    if name == "glow" {
        eframe::Renderer::Glow
    } else {
        eframe::Renderer::Wgpu
    }
}

/// What `main` should do.
pub enum Launch {
    /// Run the app in this process with this renderer.
    Run(eframe::Renderer),
    /// This was the launcher; exit with this code.
    Exit(i32),
}

pub fn launch() -> Launch {
    let child = std::env::var_os(ENV_CHILD).is_some();
    IS_CHILD.store(child, Ordering::Relaxed);
    install_panic_hook();
    if child {
        bpp_print_win::suppress_crash_dialog();
    }
    if let Ok(forced) = std::env::var(ENV_RENDERER) {
        let name = if forced == "glow" { "glow" } else { "wgpu" };
        let _ = RENDERER.set(name);
        return Launch::Run(to_renderer(name));
    }
    // The launcher guards against Windows graphics drivers that crash. On macOS
    // wgpu runs on Metal, which every supported Mac has: run the app directly
    // (a second process would also confuse the Dock and window activation).
    if !cfg!(windows) {
        let _ = RENDERER.set("wgpu");
        return Launch::Run(eframe::Renderer::Wgpu);
    }
    Launch::Exit(supervise())
}

/// The launcher: run the app with each renderer in turn until one works.
fn supervise() -> i32 {
    SUPERVISING.store(true, Ordering::Relaxed);
    let pref = std::fs::read_to_string(pref_path()).unwrap_or_default();
    let order = if pref.trim() == "glow" { ["glow", "wgpu"] } else { ["wgpu", "glow"] };
    let Ok(exe) = std::env::current_exe() else {
        fatal(tr("Không tìm thấy đường dẫn của chương trình.", "Could not find the program's path."));
        return 1;
    };
    for name in order {
        let started = SystemTime::now();
        log(&format!("starting the app with {name}"));
        let status = std::process::Command::new(&exe)
            .args(std::env::args_os().skip(1))
            .env(ENV_RENDERER, name)
            .env(ENV_CHILD, "1")
            .status();
        let status = match status {
            Ok(s) => s,
            Err(e) => {
                log(&format!("could not start the app: {e}"));
                continue;
            }
        };
        if status.success() {
            return 0;
        }
        let code = status.code().map(|c| format!("{:#010x}", c as u32)).unwrap_or_else(|| "?".into());
        if became_stable(name, started) {
            // It ran fine and then died: an app bug, not a renderer problem.
            log(&format!("the app stopped unexpectedly (exit code {code})"));
            fatal(&trf!("Better PhotoPrint đã dừng đột ngột (mã lỗi {code}).", "Better PhotoPrint stopped unexpectedly (exit code {code})."));
            return 1;
        }
        log(&format!("{name} failed during startup (exit code {code}), trying the next renderer"));
    }
    fatal(tr(
        "Không khởi động được giao diện với cả DirectX 12 / Vulkan và OpenGL.\nHãy thử cập nhật driver card đồ hoạ.",
        "Could not start the interface with DirectX 12 / Vulkan or OpenGL.\nTry updating your graphics driver.",
    ));
    1
}

/// Whether the child marked `name` as working after `since`.
fn became_stable(name: &str, since: SystemTime) -> bool {
    let path = pref_path();
    let fresh = std::fs::metadata(&path).and_then(|m| m.modified()).is_ok_and(|t| t >= since);
    fresh && std::fs::read_to_string(&path).is_ok_and(|s| s.trim() == name)
}

/// Called after every frame. The first frame is logged; after a couple of seconds of
/// drawing, the renderer is remembered as working.
pub fn mark_running() {
    let first = *FIRST_FRAME.get_or_init(|| {
        let name = RENDERER.get().copied().unwrap_or("?");
        log(&format!("first frame drawn ({name})"));
        // Testing only: BPP_TEST_CRASH=wgpu, glow or "wgpu,glow" kills the app right after its first
        // frame, like a graphics-driver crash, to exercise the launcher's fallback.
        if std::env::var(ENV_TEST_CRASH).is_ok_and(|v| v.split(',').any(|r| r.trim() == name)) {
            log("test crash");
            std::process::abort();
        }
        Instant::now()
    });
    if !STABLE.load(Ordering::Relaxed) && first.elapsed() >= STABLE_AFTER {
        STABLE.store(true, Ordering::Relaxed);
        let name = RENDERER.get().copied().unwrap_or("wgpu");
        let path = pref_path();
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = std::fs::write(&path, name);
        log(&format!("{name} works, remembered for next time"));
    }
}

/// Tell the user the app could not run, with the error and where the log is.
pub fn fatal(error: &str) {
    log(&format!("fatal: {error}"));
    let log_file = log_path();
    let log_file = log_file.display();
    let text = trf!(
        "Better PhotoPrint gặp lỗi và không thể tiếp tục.\n\n{error}\n\nChi tiết được ghi trong:\n{log_file}\n\nHãy gửi file này khi báo lỗi.",
        "Better PhotoPrint ran into an error and cannot continue.\n\n{error}\n\nDetails are in:\n{log_file}\n\nPlease send this file when reporting the problem."
    );
    bpp_print_win::show_error_box("Better PhotoPrint", &text);
}

/// eframe returned an error. Under the launcher it decides what to do next;
/// when run directly, tell the user.
pub fn on_run_error(error: &str) {
    log(&format!("eframe error: {error}"));
    if !IS_CHILD.load(Ordering::Relaxed) {
        fatal(error);
    }
}

/// Log every panic. When run directly (not under the launcher), a panic on the UI
/// thread also shows a message box; under the launcher, the launcher reports it.
fn install_panic_hook() {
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
        if name == "main" && !IS_CHILD.load(Ordering::Relaxed) {
            fatal(&format!("{msg}{at}"));
        }
    }));
}
