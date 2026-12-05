//! Right column: the photos to print, dragged onto the page on the left.

use crate::app::{Action, App, DragPayload};
use bpp_core::{tr, trf, trn};
use bpp_ui::widgets::{paint_photo_tile, paint_tile_selection};
use bpp_ui::{icons, theme, Badge, BadgeVariant, Button, ButtonSize, ButtonVariant, Tabs};
use egui::{vec2, Sense, Ui};

pub const WIDTH: f32 = 380.0;

pub fn show(app: &mut App, ui: &mut Ui) {
    let p = theme::palette(ui.ctx());
    // The photo column is a card floating on the gray page area, like the page bar below.
    egui::Panel::right("library")
        .exact_size(WIDTH + 12.0)
        .resizable(false)
        .show_separator_line(false)
        .frame(egui::Frame::new().fill(p.muted).inner_margin(egui::Margin { left: 0, right: 12, top: 12, bottom: 12 }))
        .show(ui, |ui| {
            egui::Frame::new()
                .fill(p.background)
                .stroke(egui::Stroke::new(1.0, p.border))
                .corner_radius(theme::RADIUS_LG)
                .shadow(egui::Shadow { offset: [0, 4], blur: 16, spread: 0, color: egui::Color32::from_black_alpha(18) })
                .inner_margin(egui::Margin::same(16))
                .show(ui, |ui| {
                    ui.set_min_size(ui.available_size());
                    library_body(app, ui);
                });
        });
}

fn library_body(app: &mut App, ui: &mut Ui) {
    ui.horizontal(|ui| {
        ui.heading(egui::RichText::new(tr("Ảnh cần in", "Photos to print")).size(16.0).strong());
        ui.add(Badge::new(trn!(app.doc.photos.len(), "{} ảnh", "{} photo", "{} photos", app.doc.photos.len())).variant(BadgeVariant::Secondary));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui
                .add(Button::new(tr("Thêm ảnh", "Add photos")).icon(icons::IMAGE_PLUS).variant(ButtonVariant::Outline))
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
        trf!("Tất cả ({total})", "All ({total})"),
        trf!("Chưa xếp ({unplaced})", "Unplaced ({unplaced})"),
        trf!("Đã xếp ({})", "Placed ({})", total - unplaced),
    ];
    let refs: Vec<&str> = labels.iter().map(|s| s.as_str()).collect();
    ui.add(Tabs::new(&mut app.library_tab, &refs).width(ui.available_width()));
    ui.add_space(10.0);
    app.photo_sel.retain(|id| app.doc.photo(*id).is_some());
    if !app.doc.photos.is_empty() {
        // The selection bar sits at the bottom of the column, the photo list fills the rest.
        egui::Panel::bottom("library-selection")
            .resizable(false)
            .show_separator_line(false)
            .frame(egui::Frame::new().inner_margin(egui::Margin { top: 10, ..Default::default() }))
            .show(ui, |ui| selection_bar(app, ui));
    }

    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| photo_grid(app, ui));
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
            let msg = if app.doc.photos.is_empty() {
                tr("Chưa có ảnh nào", "No photos yet")
            } else {
                tr("Không có ảnh trong mục này", "No photos in this tab")
            };
            bpp_ui::widgets::muted_text(ui, msg);
        });
        return;
    }
    let dragging = egui::DragAndDrop::payload::<DragPayload>(ui.ctx()).map(|p| *p);
    let visible: Vec<_> = photos.iter().map(|p| p.id).collect();
    for row in photos.chunks(cols) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = gap;
            for ph in row {
                let (rect, resp) = ui.allocate_exact_size(vec2(size, size), Sense::click_and_drag());
                let pages = app.doc.pages_using(ph.id);
                let badge = match pages.as_slice() {
                    [] => None,
                    [one] => Some(trf!("✓ Trang {}", "✓ Page {}", one + 1)),
                    many => Some(trf!("✓ {} trang", "✓ {} pages", many.len())),
                };
                let failed = app.failed.contains_key(&ph.id);
                let name = if failed { format!("⚠ {}", ph.name) } else { ph.name.clone() };
                let being_dragged = dragging == Some(DragPayload::Photo(ph.id));
                paint_photo_tile(ui, rect, app.thumbs.get(&ph.id), &name, badge.as_deref(), being_dragged, resp.hovered());
                paint_tile_selection(ui, rect, app.photo_sel.contains(&ph.id), resp.hovered());
                if resp.clicked() {
                    let m = ui.input(|i| i.modifiers);
                    app.push(Action::ClickPhoto(ph.id, m.command, m.shift, visible.clone()));
                }

                if resp.drag_started() && !failed {
                    egui::DragAndDrop::set_payload(ui.ctx(), DragPayload::Photo(ph.id));
                }
                if resp.double_clicked() && !failed {
                    app.push(Action::PlaceNext(ph.id));
                }
                let resp = if let Some(err) = app.failed.get(&ph.id) {
                    resp.on_hover_text(trf!("Không đọc được ảnh: {err}", "Could not read the photo: {err}"))
                } else {
                    resp.on_hover_text(trf!(
                        "{}\n{} × {} px\nKéo vào một ô để đặt ảnh",
                        "{}\n{} × {} px\nDrag onto a cell to place it",
                        ph.name,
                        ph.width,
                        ph.height
                    ))
                };
                resp.context_menu(|ui| {
                    if ui.button(tr("Đặt vào ô trống kế tiếp", "Place in next empty cell")).clicked() {
                        app.push(Action::PlaceNext(ph.id));
                        ui.close();
                    }
                    if ui.button(tr("Xoá khỏi danh sách", "Remove from list")).clicked() {
                        app.push(Action::RemovePhoto(ph.id));
                        ui.close();
                    }
                });
            }
        });
        ui.add_space(gap);
    }
}

/// Small photo that follows the pointer while dragging.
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

/// Selection bar at the bottom of the column: select all / clear on the left, trash on the right.
fn selection_bar(app: &mut App, ui: &mut Ui) {
    let p = theme::palette(ui.ctx());
    let n = app.photo_sel.len();
    egui::Frame::new()
        .fill(p.muted)
        .corner_radius(theme::RADIUS)
        .inner_margin(egui::Margin::symmetric(6, 6))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                let all = Button::new("").icon(icons::LIST_CHECKS).variant(ButtonVariant::Ghost).size(ButtonSize::Icon);
                if bpp_ui::tooltip(ui.add(all), tr("Chọn tất cả ảnh trong mục này", "Select all photos in this tab")).clicked() {
                    let ids = app
                        .doc
                        .photos
                        .iter()
                        .filter(|ph| match app.library_tab {
                            1 => !app.doc.is_placed(ph.id),
                            2 => app.doc.is_placed(ph.id),
                            _ => true,
                        })
                        .map(|ph| ph.id)
                        .collect();
                    app.push(Action::SelectPhotos(ids));
                }
                let none = Button::new("").icon(icons::LIST_X).variant(ButtonVariant::Ghost).size(ButtonSize::Icon);
                if bpp_ui::tooltip(ui.add_enabled(n > 0, none), tr("Bỏ chọn tất cả (Esc)", "Deselect all (Esc)")).clicked() {
                    app.push(Action::SelectPhotos(Vec::new()));
                }
                ui.add_space(6.0);
                let msg = if n == 0 { tr("Chưa chọn ảnh nào", "No photos selected").to_string() } else { trf!("Đã chọn {n} ảnh", "{n} selected") };
                bpp_ui::widgets::muted_text(ui, &msg);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let del = Button::new("").icon(icons::TRASH_2).variant(ButtonVariant::Destructive).size(ButtonSize::Icon);
                    let resp = ui.add_enabled(n > 0, del);
                    if bpp_ui::tooltip(resp, tr(
                        "Xoá các ảnh đã chọn khỏi danh sách và khỏi trang (Delete)",
                        "Remove the selected photos from the list and the pages (Delete)",
                    )).clicked() {
                        let mut ids: Vec<_> = app.photo_sel.iter().copied().collect();
                        ids.sort_unstable();
                        app.push(Action::RemovePhotos(ids));
                    }
                });
            });
        });
}
