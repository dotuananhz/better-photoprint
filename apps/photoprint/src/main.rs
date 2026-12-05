//! Better PhotoPrint: lay out several photos on one sheet and print them at their true size.

// Release builds on Windows do not open a console window.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod about;
mod app;
mod canvas;
mod library;
mod license;
mod loader;
#[cfg(target_os = "macos")]
mod macos;
mod print_dialog;
mod printing;
mod purchase;
mod settings;
mod startup;
#[cfg(windows)]
mod store;
mod toolbar;
mod watchdog;

fn main() -> eframe::Result {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();
    // Until the saved settings are read (in App::new), messages follow the system language.
    bpp_core::set_lang(settings::system_lang());

    // A normal launch only supervises: it runs the app as a child process with a
    // renderer that works on this PC (see startup.rs).
    let renderer = match startup::launch() {
        startup::Launch::Run(r) => r,
        startup::Launch::Exit(code) => std::process::exit(code),
    };
    startup::log(&format!("Better PhotoPrint {} running with {renderer:?}", about::version()));
    let viewport = egui::ViewportBuilder::default()
        .with_title("Better PhotoPrint")
        .with_inner_size([1280.0, 800.0])
        .with_min_inner_size([1240.0, 640.0])
        .with_drag_and_drop(true)
        .with_resizable(true)
        .with_icon(std::sync::Arc::new(bpp_ui::icons::app_icon_data(256).unwrap_or_default()));
    // No system title bar: the toolbar sits at the top edge. On Windows it has its
    // own minimize / maximize / close buttons; on macOS the window keeps its native
    // traffic-light buttons, drawn over the left end of the toolbar.
    let viewport = if cfg!(target_os = "macos") {
        viewport.with_fullsize_content_view(true).with_titlebar_shown(false).with_title_shown(false)
    } else {
        viewport.with_decorations(false)
    };
    let options = eframe::NativeOptions {
        viewport,
        renderer,
        ..Default::default()
    };
    let result = eframe::run_native("Better PhotoPrint", options, Box::new(|cc| Ok(Box::new(app::App::new(cc)))));
    if let Err(e) = &result {
        startup::on_run_error(&e.to_string());
    }
    result
}
