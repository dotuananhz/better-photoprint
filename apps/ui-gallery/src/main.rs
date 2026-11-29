//! Showcase of the bpp-ui components. Run: `cargo run -p ui-gallery`.
//! Used to try each widget while replacing shadcn-egui with our own components.

use bpp_ui::widgets::{button, dashed_rect, drop_hint, icon_button, layout_thumbnail, muted_text, paint_photo_tile};
use bpp_ui::{card_header, icons, theme, Badge, BadgeVariant, Button, ButtonVariant, Card, Select, Separator, Switch, Tabs};
use egui::{pos2, vec2, Rect, Stroke};

struct Gallery {
    tab: usize,
    sel: usize,
    on: bool,
    dark: bool,
    zoom: f32,
}

impl eframe::App for Gallery {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        ctx.set_theme(if self.dark { egui::Theme::Dark } else { egui::Theme::Light });
        egui::CentralPanel::default().show(ui, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.heading("bpp-ui");
                    muted_text(ui, "các component app đang dùng");
                    ui.add(Switch::new(&mut self.dark));
                    ui.label("Tối");
                });
                ui.add(Separator::default());

                section(ui, "Button", |ui| {
                    ui.horizontal(|ui| {
                        ui.add(Button::new("Mặc định"));
                        ui.add(Button::new("Outline").variant(ButtonVariant::Outline));
                        ui.add(Button::new("Secondary").variant(ButtonVariant::Secondary));
                        ui.add(Button::new("Ghost").variant(ButtonVariant::Ghost));
                        ui.add(Button::new("Xoá").variant(ButtonVariant::Destructive));
                        button(ui, icons::PRINTER, "In 2 trang", ButtonVariant::Default);
                        icon_button(ui, icons::ROTATE_CW, "Xoay phải");
                        icon_button(ui, icons::UNDO_2, "Hoàn tác");
                    });
                });
                section(ui, "Tabs, Select, Switch, Badge", |ui| {
                    ui.horizontal(|ui| {
                        ui.add(Tabs::new(&mut self.tab, &["Dọc", "Ngang"]));
                        ui.add(Select::new("g-sel", &mut self.sel, &["A4 · 210 × 297 mm", "A5 · 148 × 210 mm", "10 × 15 cm"]).width(200.0));
                        ui.add(Switch::new(&mut self.on));
                        ui.add(Badge::new("8 ảnh").variant(BadgeVariant::Secondary));
                        ui.add(Badge::new("55 DPI").variant(BadgeVariant::Destructive));
                    });
                });
                section(ui, "Icon (Lucide, vẽ bằng bộ đọc SVG riêng)", |ui| {
                    ui.horizontal_wrapped(|ui| {
                        for icon in icons::ALL {
                            ui.add(icons::IconView::new(*icon).size(20.0)).on_hover_text(icon.name);
                        }
                    });
                });
                section(ui, "Thanh trượt", |ui| {
                    ui.set_max_width(300.0);
                    ui.add(bpp_ui::Slider::new(&mut self.zoom, 0.0..=1.0));
                });
                section(ui, "Bố cục chia ô", |ui| {
                    ui.horizontal(|ui| {
                        for (i, preset) in bpp_core_presets().into_iter().enumerate() {
                            layout_thumbnail(ui, &preset.1, 0.7, i == 1, preset.0);
                        }
                    });
                });
                section(ui, "Thẻ ảnh, vùng thả, viền đứt nét", |ui| {
                    ui.horizontal(|ui| {
                        for (i, badge) in [None, Some("✓ Trang 1")].into_iter().enumerate() {
                            let (rect, resp) = ui.allocate_exact_size(vec2(110.0, 110.0), egui::Sense::hover());
                            paint_photo_tile(ui, rect, None, "mot-ten-file-rat-dai.jpg", badge, i == 1, resp.hovered());
                        }
                        let (rect, _) = ui.allocate_exact_size(vec2(150.0, 110.0), egui::Sense::hover());
                        dashed_rect(ui.painter(), rect, Stroke::new(1.0, theme::palette(ui.ctx()).border), 5.0, 4.0);
                    });
                    drop_hint(ui, "Kéo ảnh hoặc thư mục vào đây", false);
                    drop_hint(ui, "Thả để thêm ảnh", true);
                });
                Card::new().show(ui, |ui| {
                    card_header(ui, "Card", "Khung nội dung có tiêu đề và mô tả");
                    muted_text(ui, "Nội dung card.");
                });
            });
        });
    }
}

fn section(ui: &mut egui::Ui, title: &str, add: impl FnOnce(&mut egui::Ui)) {
    ui.add_space(12.0);
    ui.strong(title);
    ui.add_space(6.0);
    add(ui);
}

/// A few sample layouts (0..1 coordinates), independent of bpp-core.
fn bpp_core_presets() -> Vec<(&'static str, Vec<Rect>)> {
    let r = |x0: f32, y0: f32, x1: f32, y1: f32| Rect::from_min_max(pos2(x0, y0), pos2(x1, y1));
    vec![
        ("1 ô", vec![r(0.0, 0.0, 1.0, 1.0)]),
        ("2 hàng", vec![r(0.0, 0.0, 1.0, 0.5), r(0.0, 0.5, 1.0, 1.0)]),
        ("2 cột", vec![r(0.0, 0.0, 0.5, 1.0), r(0.5, 0.0, 1.0, 1.0)]),
        ("4 ô", vec![r(0.0, 0.0, 0.5, 0.5), r(0.5, 0.0, 1.0, 0.5), r(0.0, 0.5, 0.5, 1.0), r(0.5, 0.5, 1.0, 1.0)]),
    ]
}

fn main() -> eframe::Result {
    let opts = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([900.0, 680.0]),
        ..Default::default()
    };
    eframe::run_native(
        "bpp-ui gallery",
        opts,
        Box::new(|cc| {
            theme::install(&cc.egui_ctx);
            Ok(Box::new(Gallery { tab: 0, sel: 0, on: true, dark: false, zoom: 0.4 }))
        }),
    )
}
