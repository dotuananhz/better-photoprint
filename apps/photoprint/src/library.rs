//! Cột phải: danh sách ảnh cần in, kéo ảnh sang trang bên trái.

use crate::app::{Action, App, DragPayload};
use bpp_ui::widgets::{drop_hint, paint_photo_tile};
use bpp_ui::{icons, theme, Badge, BadgeVariant, Button, ButtonVariant, Tabs};
use egui::{vec2, Sense, Ui};

pub const WIDTH: f32 = 380.0;

pub fn show(app: &mut App, ui: &mut Ui) {
    let p = theme::palette(ui.ctx());
    egui::Panel::right("library")
        .exact_size(WIDTH)
        .resizable(false)
        .frame(
            egui::Frame::new()
                .fill(p.background)
                .inner_margin(egui::Margin::same(16))
                .stroke(egui::Stroke::new(1.0, p.border)),
        )
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.heading(egui::RichText::new("Ảnh cần in").size(16.0).strong());
                ui.add(Badge::new(format!("{} ảnh", app.doc.photos.len())).variant(BadgeVariant::Secondary));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add(Button::new("Thêm ảnh").icon(icons::IMAGE_PLUS).variant(ButtonVariant::Outline))
                        .clicked()
                    {
                        app.push(Action::PickFiles);
                    }
                });
            });
            ui.add_space(10.0);

            let total = app.doc.photos.len();
            let unplaced = app.doc.unplaced_count();
            let labels = [
                format!("Tất cả ({total})"),
                format!("Chưa xếp ({unplaced})"),
                format!("Đã xếp ({})", total - unplaced),
            ];
            let refs: Vec<&str> = labels.iter().map(|s| s.as_str()).collect();
            ui.add(Tabs::new(&mut app.library_tab, &refs).width(ui.available_width()));
            ui.add_space(10.0);

            let bottom_h = 116.0;
            let list_h = (ui.available_height() - bottom_h).max(80.0);
            egui::ScrollArea::vertical()
                .max_height(list_h)
                .min_scrolled_height(list_h)
                .auto_shrink([false, false])
                .show(ui, |ui| photo_grid(app, ui));

            ui.add_space(8.0);
            ui.add_enabled_ui(unplaced > 0, |ui| {
                let b = Button::new("Tự xếp ảnh chưa xếp vào các ô trống").icon(icons::SPARKLES).variant(ButtonVariant::Secondary);
                if ui.add_sized([ui.available_width(), 34.0], b).clicked() {
                    app.push(Action::AutoFill);
                }
            });
            ui.add_space(8.0);
            let hovering_files = ui.ctx().input(|i| !i.raw.hovered_files.is_empty());
            let hint = if hovering_files {
                "Thả để thêm ảnh"
            } else {
                "Kéo ảnh hoặc thư mục vào đây, hoặc bấm để chọn (Ctrl+O)"
            };
            if drop_hint(ui, hint, hovering_files).clicked() {
                app.push(Action::PickFiles);
            }
        });
}

fn photo_grid(app: &mut App, ui: &mut Ui) {
    let cols = 3;
    let gap = 10.0;
    let size = ((ui.available_width() - gap * (cols as f32 - 1.0)) / cols as f32).floor();
    let photos: Vec<_> = app
        .doc
        .photos
        .iter()
        .filter(|ph| match app.library_tab {
            1 => !app.doc.is_placed(ph.id),
            2 => app.doc.is_placed(ph.id),
            _ => true,
        })
        .cloned()
        .collect();
    if photos.is_empty() {
        ui.add_space(24.0);
        ui.vertical_centered(|ui| {
            let msg = if app.doc.photos.is_empty() { "Chưa có ảnh nào" } else { "Không có ảnh trong mục này" };
            bpp_ui::widgets::muted_text(ui, msg);
        });
        return;
    }
    let dragging = egui::DragAndDrop::payload::<DragPayload>(ui.ctx()).map(|p| *p);
    for row in photos.chunks(cols) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for ph in row {
                let (rect, resp) = ui.allocate_exact_size(vec2(size, size), Sense::click_and_drag());
                let pages = app.doc.pages_using(ph.id);
                let badge = match pages.as_slice() {
                    [] => None,
                    [one] => Some(format!("✓ Trang {}", one + 1)),
                    many => Some(format!("✓ {} trang", many.len())),
                };
                let failed = app.failed.contains_key(&ph.id);
                let name = if failed { format!("⚠ {}", ph.name) } else { ph.name.clone() };
                let being_dragged = dragging == Some(DragPayload::Photo(ph.id));
                paint_photo_tile(ui, rect, app.thumbs.get(&ph.id), &name, badge.as_deref(), being_dragged, resp.hovered());

                if resp.drag_started() && !failed {
                    egui::DragAndDrop::set_payload(ui.ctx(), DragPayload::Photo(ph.id));
                }
                if resp.double_clicked() && !failed {
                    app.push(Action::PlaceNext(ph.id));
                }
                let resp = if let Some(err) = app.failed.get(&ph.id) {
                    resp.on_hover_text(format!("Không đọc được ảnh: {err}"))
                } else {
                    resp.on_hover_text(format!(
                        "{}\n{} × {} px\nKéo vào một ô, hoặc bấm đúp để đặt vào ô trống kế tiếp",
                        ph.name, ph.width, ph.height
                    ))
                };
                resp.context_menu(|ui| {
                    if ui.button("Đặt vào ô trống kế tiếp").clicked() {
                        app.push(Action::PlaceNext(ph.id));
                        ui.close();
                    }
                    if ui.button("Xoá khỏi danh sách").clicked() {
                        app.push(Action::RemovePhoto(ph.id));
                        ui.close();
                    }
                });
            }
        });
        ui.add_space(gap);
    }
}

/// Ảnh nhỏ đi theo con trỏ khi đang kéo.
pub fn draw_drag_preview(app: &App, ctx: &egui::Context) {
    let Some(payload) = egui::DragAndDrop::payload::<DragPayload>(ctx) else { return };
    let Some(pos) = ctx.pointer_interact_pos() else { return };
    let id = match *payload {
        DragPayload::Photo(id) => Some(id),
        DragPayload::Cell(r) => app.doc.cell(r).map(|c| c.photo),
    };
    let Some(tex) = id.and_then(|id| app.thumbs.get(&id)) else { return };
    ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
    egui::Area::new(egui::Id::unique("drag-preview"))
        .fixed_pos(pos + vec2(12.0, 12.0))
        .order(egui::Order::Tooltip)
        .interactable(false)
        .show(ctx, |ui| {
            let size = 96.0;
            let (rect, _) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
            ui.painter().rect_filled(rect.expand(3.0).translate(vec2(0.0, 3.0)), 10, egui::Color32::from_black_alpha(40));
            let uv = bpp_ui::widgets::cover_uv(tex.size_vec2(), rect.size());
            egui::Image::from_texture(tex).uv(uv).corner_radius(8).paint_at(ui, rect);
            ui.painter().rect_stroke(rect, 8, egui::Stroke::new(2.0, egui::Color32::WHITE), egui::StrokeKind::Inside);
        });
}
