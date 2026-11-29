//! Better PhotoPrint: xếp nhiều ảnh lên một tờ giấy và in đúng kích thước.

// Bản release trên Windows không mở cửa sổ console.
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

    // BPP_RENDERER=glow dùng OpenGL (hữu ích trên máy ảo không có GPU).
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
            // Không dùng thanh tiêu đề của Windows: thanh công cụ nằm sát mép trên
            // và có sẵn nút thu nhỏ / phóng to / đóng.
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
