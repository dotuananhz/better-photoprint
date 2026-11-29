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
mod toolbar;
mod watchdog;

fn main() -> eframe::Result {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();

    // BPP_RENDERER=glow uses OpenGL (useful in VMs without a GPU).
    let renderer = match std::env::var("BPP_RENDERER").as_deref() {
        Ok("glow") => eframe::Renderer::Glow,
        _ => eframe::Renderer::Wgpu,
    };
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
            .with_icon(std::sync::Arc::new(
                bpp_ui::icons::logo_icon_data(&bpp_ui::icons::PRINTER, 256, [24, 24, 27]).unwrap_or_default(),
            )),
        renderer,
        ..Default::default()
    };
    eframe::run_native("Better PhotoPrint", options, Box::new(|cc| Ok(Box::new(app::App::new(cc)))))
}
