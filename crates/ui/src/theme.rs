//! Giao diện sáng/tối và bảng màu.

pub use shadcn_egui::Palette;
use shadcn_egui::Theme;

/// Cài theme cho app. Gọi một lần khi khởi động.
pub fn install(ctx: &egui::Context) {
    Theme::vega().apply(ctx);
}

/// Bảng màu đang dùng (theo chế độ sáng/tối hiện tại).
pub fn palette(ctx: &egui::Context) -> Palette {
    *Theme::current(ctx).palette()
}

/// Bán kính bo góc chuẩn của theme.
pub fn radius(ctx: &egui::Context) -> f32 {
    Theme::current(ctx).radius_md()
}
