//! Better PhotoPrint: lay out several photos on one sheet and print them at their true size.

// Release builds on Windows do not open a console window.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod about;
mod app;
mod canvas;
mod library;
mod loader;
mod print_dialog;
mod printing;
mod settings;
mod startup;
mod toolbar;
mod watchdog;

fn main() -> eframe::Result {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();

    startup::install_panic_hook();
    // wgpu (DirectX 12 / Vulkan) by default; OpenGL when forced with BPP_RENDERER=glow
    // or after wgpu failed (see startup.rs).
    let renderer = startup::renderer();
    startup::log(&format!("starting Better PhotoPrint {} with {renderer:?}", about::version()));
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Better PhotoPrint")
            .with_inner_size([1280.0, 800.0])
            .with_min_inner_size([1240.0, 640.0])
            .with_drag_and_drop(true)
            // No Windows title bar: the toolbar sits at the top edge
            // and has its own minimize / maximize / close buttons.
            .with_decorations(false)
            .with_resizable(true)
            .with_icon(std::sync::Arc::new(bpp_ui::icons::app_icon_data(256).unwrap_or_default())),
        renderer,
        ..Default::default()
    };
    match eframe::run_native("Better PhotoPrint", options, Box::new(|cc| Ok(Box::new(app::App::new(cc))))) {
        Ok(()) => Ok(()),
        // A fallback copy of the app with OpenGL took over.
        Err(e) if startup::on_run_error(&e.to_string()) => Ok(()),
        Err(e) => Err(e),
    }
}
