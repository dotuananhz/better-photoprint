//! Left column: the page preview at true proportions, cells, drag and drop,
//! the floating toolbar of the selected cell, and the page bar.

use crate::app::{Action, App, DragPayload};
use crate::settings::ThemeMode;
use bpp_core::paper::fmt_mm;
use bpp_core::placement::effective_dpi;
use bpp_core::{tr, trf, CellRef, FitMode, Lang, PhotoId, RectMm};
use std::collections::HashMap;
use bpp_ui::widgets::{dashed_rect, icon_button, tool_button};
use bpp_ui::{icons, theme, Button, ButtonVariant};
use egui::{pos2, vec2, Align2, Color32, CornerRadius, FontId, Rect, Sense, Stroke, StrokeKind, Ui};

/// Below this, printed photos tend to look blurry.
const LOW_DPI: f32 = 150.0;

struct View {
    paper: Rect,
    scale: f32, // screen pixels per mm
}

impl View {
    fn rect(&self, r: RectMm) -> Rect {
        Rect::from_min_size(
            pos2(self.paper.left() + r.x * self.scale, self.paper.top() + r.y * self.scale),
            vec2(r.w * self.scale, r.h * self.scale),
        )
    }
}

pub fn show(app: &mut App, ui: &mut Ui) {
    let p = theme::palette(ui.ctx());
    egui::CentralPanel::default()
        .frame(egui::Frame::new().fill(p.muted))
        .show(ui, |ui| {
            let full = ui.max_rect();
            app.canvas_rect = Some(full);
            let bar_h = 56.0;
            let area = Rect::from_min_max(full.min + vec2(24.0, 52.0), full.max - vec2(24.0, bar_h + 8.0));
            let (pw, ph) = app.doc.setup.page_size_mm();
            let scale = (area.width() / pw).min(area.height() / ph).max(0.1);
            let paper = Rect::from_center_size(area.center(), vec2(pw * scale, ph * scale));
            let view = View { paper, scale };

            // Click on the gray background: deselect the cell.
            // Registered before the cells so the cells are on top and get the clicks.
            let bg = ui.interact(full, ui.scope_id().with("canvas-bg"), Sense::click());
            if bg.clicked() {
                app.push(Action::Select(None));
            }
            draw_paper(ui, &view);
            draw_cells(app, ui, &view);
            draw_printable_area(app, ui, &view);
            draw_info(app, ui, full);
            draw_license_chip(app, ui, full);
            draw_page_bar(app, ui, full);
            draw_about_button(app, ui, full);
            draw_cell_toolbar(app, ui, &view, full);

        });
}

fn draw_paper(ui: &Ui, v: &View) {
    let p = ui.painter();
    for (i, a) in [(6.0, 10u8), (3.0, 18), (1.0, 28)] {
        p.rect_filled(v.paper.expand(i * 0.5).translate(vec2(0.0, i * 0.6)), CornerRadius::same(2), Color32::from_black_alpha(a));
    }
    p.rect_filled(v.paper, CornerRadius::ZERO, Color32::WHITE);
}

fn draw_cells(app: &mut App, ui: &mut Ui, v: &View) {
    let pal = theme::palette(ui.ctx());
    let page = app.page.min(app.doc.pages.len() - 1);
    let rects = app.doc.cell_rects(page);
    let dragging = egui::DragAndDrop::has_payload_of_type::<DragPayload>(ui.ctx());
    let ppp = ui.ctx().pixels_per_point();
    // Long side (px) of the preview needed for each photo on this page.
    let mut wanted: HashMap<PhotoId, u32> = HashMap::new();

    for (i, rmm) in rects.iter().enumerate() {
        let r = CellRef { page, cell: i };
        let rect = v.rect(*rmm);
        let id = ui.scope_id().with(("cell", page, i));
        let resp = ui.interact(rect, id, Sense::click_and_drag());
        let painter = ui.painter_at(rect);
        let content = app.doc.cell(r).copied();
        let selected = app.selected == Some(r);

        match (content, app.doc.placement(r)) {
            (Some(_), Some((pl, c, photo))) => {
                let dst = v.rect(pl.dst);
                let s = pl.src;
                // Screen pixels the whole photo would cover at the current zoom.
                let span = (s.u1 - s.u0).abs().min((s.v1 - s.v0).abs()).max(0.01);
                let need = (dst.width().max(dst.height()) * ppp / span).ceil() as u32;
                let side = preview_side(need, photo.width.max(photo.height));
                if side > crate::loader::THUMB_SIDE {
                    let w = wanted.entry(photo.id).or_insert(0);
                    *w = (*w).max(side);
                }
                let tex = app.previews.get(&photo.id).map(|(_, t)| t).or_else(|| app.thumbs.get(&photo.id));
                if let Some(tex) = tex {
                    let corners = [(s.u0, s.v0), (s.u1, s.v0), (s.u1, s.v1), (s.u0, s.v1)];
                    let pos = [dst.left_top(), dst.right_top(), dst.right_bottom(), dst.left_bottom()];
                    let mut mesh = egui::Mesh::with_texture(tex.id());
                    for (pt, (u, vv)) in pos.iter().zip(corners) {
                        let (su, sv) = c.rotation.to_source_uv(u, vv);
                        mesh.vertices.push(egui::epaint::Vertex { pos: *pt, uv: pos2(su, sv), color: Color32::WHITE });
                    }
                    mesh.add_triangle(0, 1, 2);
                    mesh.add_triangle(0, 2, 3);
                    painter.add(mesh);
                }
                let dpi = effective_dpi(&pl, photo.width, photo.height, c.rotation);
                if dpi < LOW_DPI {
                    let t = format!("⚠ {} DPI", dpi.round() as i32);
                    let g = painter.layout_no_wrap(t, FontId::proportional(11.0), Color32::WHITE);
                    let br = Rect::from_min_size(rect.left_top() + vec2(8.0, 8.0), g.size() + vec2(10.0, 6.0));
                    painter.rect_filled(br, CornerRadius::same(6), Color32::from_rgb(217, 119, 6));
                    painter.galley(br.min + vec2(5.0, 3.0), g, Color32::WHITE);
                }
            }
            (Some(_), None) => {
                painter.rect_filled(rect, CornerRadius::ZERO, pal.muted);
                painter.text(rect.center(), Align2::CENTER_CENTER, tr("Đang tải ảnh…", "Loading photo…"), FontId::proportional(13.0), pal.muted_foreground);
            }
            (None, _) => {
                let hover = dragging && resp.contains_pointer();
                let fill = if hover { pal.ring.gamma_multiply(0.10) } else { Color32::from_gray(250) };
                painter.rect_filled(rect.shrink(1.0), CornerRadius::ZERO, fill);
                let stroke = if hover { Stroke::new(2.0, pal.ring) } else { Stroke::new(1.0, pal.border) };
                dashed_rect(&painter, rect.shrink(2.0), stroke, 6.0, 4.0);
                let col = if hover { pal.ring } else { pal.muted_foreground };
                let c = rect.center();
                painter.text(c - vec2(0.0, 18.0), Align2::CENTER_CENTER, "+", FontId::proportional(26.0), col);
                let msg = if hover { tr("Thả để đặt ảnh", "Drop to place the photo") } else { tr("Kéo ảnh vào đây", "Drag a photo here") };
                painter.text(c + vec2(0.0, 8.0), Align2::CENTER_CENTER, msg, FontId::proportional(13.0), col);
                let size = format!("{} × {} mm", fmt_mm(rmm.w), fmt_mm(rmm.h));
                painter.text(c + vec2(0.0, 26.0), Align2::CENTER_CENTER, size, FontId::proportional(11.5), pal.muted_foreground);
            }
        }

        // Cell with a photo while another one is dragged over it: highlighted border.
        if dragging && content.is_some() && resp.contains_pointer() {
            ui.painter().rect_stroke(rect, CornerRadius::ZERO, Stroke::new(3.0, pal.ring), StrokeKind::Inside);
        }
        if selected {
            ui.painter().rect_stroke(rect, CornerRadius::ZERO, Stroke::new(2.5, pal.ring), StrokeKind::Inside);
        }

        // ---- interaction ----
        if let Some(payload) = resp.dnd_release_payload::<DragPayload>() {
            match *payload {
                DragPayload::Photo(id) => app.push(Action::Assign(r, id)),
                DragPayload::Cell(from) if from != r => app.push(Action::Swap(from, r)),
                DragPayload::Cell(_) => {}
            }
            continue;
        }
        if resp.clicked() {
            app.push(Action::Select(content.map(|_| r)));
        }
        if resp.double_clicked() && content.is_none() {
            app.push(Action::PickFiles);
        }
        let pans = selected && content.is_some_and(|c| c.mode == FitMode::Fill);
        if resp.drag_started() && content.is_some() {
            if pans {
                app.push(Action::BeginContinuousEdit);
            } else {
                egui::DragAndDrop::set_payload(ui.ctx(), DragPayload::Cell(r));
            }
        }
        if pans && resp.dragged() {
            // Dragging inside the selected cell (Fill mode): move the visible part of the photo.
            let cell_mm = app.doc.cell_rects(r.page).get(r.cell).copied();
            if let (Some((pl, c, _)), Some(cell_mm)) = (app.doc.placement(r), cell_mm) {
                let d = resp.drag_delta();
                let [du, dv] = bpp_core::placement::pan_delta(cell_mm, &pl, [d.x / rect.width(), d.y / rect.height()]);
                app.push(Action::Pan(r, [c.pan[0] + du, c.pan[1] + dv]));
            }
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        } else if pans && resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
        }
        if pans && resp.hovered() {
            let scroll = ui.input(|i| i.smooth_scroll_delta.y);
            if scroll.abs() > 0.0 {
                if let Some(c) = content {
                    app.push(Action::Zoom(r, c.zoom * (1.0 + scroll * 0.002)));
                }
            }
        }
        resp.context_menu(|ui| {
            if content.is_some() {
                if ui.button(tr("Xoay phải 90°", "Rotate right 90°")).clicked() {
                    app.push(Action::Rotate(r, true));
                    ui.close();
                }
                if ui.button(tr("Xoay trái 90°", "Rotate left 90°")).clicked() {
                    app.push(Action::Rotate(r, false));
                    ui.close();
                }
                if ui.button(tr("Bỏ ảnh khỏi ô", "Remove photo from cell")).clicked() {
                    app.push(Action::Clear(r));
                    ui.close();
                }
            } else if ui.button(tr("Chọn ảnh từ máy…", "Choose photos…")).clicked() {
                app.push(Action::PickFiles);
                ui.close();
            }
        });
    }

    // Only keep sharp previews for photos on the current page, so dozens of
    // large photos do not eat up GPU memory.
    app.previews.retain(|id, _| wanted.contains_key(id));
    for (id, side) in wanted {
        app.want_preview(ui.ctx(), id, side);
    }
}

/// Long side (px) of the preview to load: rounded up to a multiple of 512 so a
/// little zooming does not reload it constantly, at most 4096 px and never above the original.
fn preview_side(need: u32, original: u32) -> u32 {
    let side = need.div_ceil(512).max(1) * 512;
    side.min(4096).min(original.max(1))
}

/// The part of the paper the printer cannot print on: light red tint and dashed border.
fn draw_printable_area(app: &App, ui: &Ui, v: &View) {
    let Some(m) = app.current_metrics() else { return };
    let red = Color32::from_rgb(239, 68, 68);
    let inner = v.rect(m.printable).intersect(v.paper);
    let p = ui.painter();
    let tint = red.gamma_multiply(0.10);
    let o = v.paper;
    for band in [
        Rect::from_min_max(o.left_top(), pos2(o.right(), inner.top())),
        Rect::from_min_max(pos2(o.left(), inner.bottom()), o.right_bottom()),
        Rect::from_min_max(pos2(o.left(), inner.top()), pos2(inner.left(), inner.bottom())),
        Rect::from_min_max(pos2(inner.right(), inner.top()), pos2(o.right(), inner.bottom())),
    ] {
        if band.is_positive() {
            p.rect_filled(band, CornerRadius::ZERO, tint);
        }
    }
    dashed_rect(p, inner, Stroke::new(1.0, red.gamma_multiply(0.8)), 5.0, 4.0);
}

fn draw_info(app: &App, ui: &mut Ui, full: Rect) {
    let pal = theme::palette(ui.ctx());
    let s = &app.doc.setup;
    let orient = match s.orientation {
        bpp_core::Orientation::Portrait => tr("dọc", "portrait"),
        bpp_core::Orientation::Landscape => tr("ngang", "landscape"),
    };
    let rects = app.doc.cell_rects(app.page);
    let mut text = format!("{} {} · {}", s.paper.name(), orient, app.current_layout().label());
    if let Some(r) = rects.first() {
        if rects.iter().all(|x| (x.w - r.w).abs() < 0.1 && (x.h - r.h).abs() < 0.1) {
            text.push_str(&trf!(" · mỗi ô {} × {} mm", " · each cell {} × {} mm", fmt_mm(r.w), fmt_mm(r.h)));
        }
    }
    chip(ui, pos2(full.left() + 16.0, full.top() + 14.0), &text, pal.muted_foreground);
    if let Some(e) = &app.print.metrics_error {
        let msg = tr("Chưa đọc được vùng in của máy in", "Could not read the printer's printable area");
        let g = ui.painter().layout_no_wrap(msg.to_string(), FontId::proportional(12.0), pal.muted_foreground);
        let room = if app.license.state.badge().is_some() { 200.0 } else { 0.0 };
        let pos = pos2(full.right() - g.size().x - 36.0 - room, full.top() + 14.0);
        chip(ui, pos, msg, Color32::from_rgb(180, 83, 9));
        let hover = egui::Rect::from_min_size(pos, g.size() + egui::vec2(20.0, 10.0));
        ui.interact(hover, ui.scope_id().with("metrics-err"), egui::Sense::hover()).on_hover_text(e.as_str());
    }
}

fn chip(ui: &Ui, at: egui::Pos2, text: &str, color: Color32) {
    let pal = theme::palette(ui.ctx());
    let p = ui.painter();
    let g = p.layout_no_wrap(text.to_string(), FontId::proportional(12.0), color);
    let r = Rect::from_min_size(at, g.size() + vec2(20.0, 10.0));
    p.rect(r, CornerRadius::same(8), pal.background, Stroke::new(1.0, pal.border), StrokeKind::Inside);
    p.galley(r.min + vec2(10.0, 5.0), g, color);
}

/// Trial / "buy" button in the top-right corner of the page area (the toolbar is
/// already full in languages with long labels). Only shown during the trial or after it.
fn draw_license_chip(app: &mut App, ui: &mut Ui, full: Rect) {
    let Some(label) = app.license.state.badge() else { return };
    let expired = app.license.state == crate::license::License::Expired;
    let variant = if expired { ButtonVariant::Destructive } else { ButtonVariant::Outline };
    egui::Area::new(ui.scope_id().with("license-chip"))
        .pivot(Align2::RIGHT_TOP)
        .fixed_pos(pos2(full.right() - 16.0, full.top() + 8.0))
        .order(egui::Order::Middle)
        .show(ui.ctx(), |ui| {
            let b = Button::new(label).icon(icons::SHOPPING_CART).variant(variant);
            let resp = bpp_ui::tooltip(ui.add(b), tr("Mua bản quyền trọn đời", "Buy a lifetime license"));
            if resp.clicked() {
                app.license.dialog_open = true;
            }
        });
}

fn draw_page_bar(app: &mut App, ui: &mut Ui, full: Rect) {
    let pal = theme::palette(ui.ctx());
    let n = app.doc.pages.len();
    let page = app.page;
    egui::Area::new(ui.scope_id().with("page-bar"))
        .fixed_pos(pos2(full.center().x - 170.0, full.bottom() - 54.0))
        .order(egui::Order::Middle)
        .show(ui.ctx(), |ui| {
            egui::Frame::new()
                .fill(pal.background)
                .stroke(Stroke::new(1.0, pal.border))
                .corner_radius(10)
                .inner_margin(egui::Margin::symmetric(6, 4))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.add_enabled_ui(page > 0, |ui| {
                            if icon_button(ui, icons::CHEVRON_LEFT, tr("Trang trước (←)", "Previous page (←)")).clicked() {
                                app.push(Action::GoPage(page - 1));
                            }
                        });
                        ui.label(trf!("Trang {} / {}", "Page {} / {}", page + 1, n));
                        ui.add_enabled_ui(page + 1 < n, |ui| {
                            if icon_button(ui, icons::CHEVRON_RIGHT, tr("Trang sau (→)", "Next page (→)")).clicked() {
                                app.push(Action::GoPage(page + 1));
                            }
                        });
                        ui.add(bpp_ui::Separator::new().vertical());
                        if ui.add(Button::new(tr("Thêm trang", "Add page")).icon(icons::PLUS).variant(ButtonVariant::Ghost)).clicked() {
                            app.push(Action::AddPage);
                        }
                        if icon_button(ui, icons::TRASH_2, tr("Xoá trang này", "Delete this page")).clicked() {
                            app.push(Action::RemovePage);
                        }
                    });
                });
        });
}

/// "About" button in the bottom-left corner of the page area
/// (the bottom-right corner is kept for toasts).
fn draw_about_button(app: &mut App, ui: &mut Ui, full: Rect) {
    let pal = theme::palette(ui.ctx());
    egui::Area::new(ui.scope_id().with("about-button"))
        .fixed_pos(pos2(full.left() + 24.0, full.bottom() - 54.0))
        .order(egui::Order::Middle)
        .show(ui.ctx(), |ui| {
            egui::Frame::new()
                .fill(pal.background)
                .stroke(Stroke::new(1.0, pal.border))
                .corner_radius(10)
                .inner_margin(egui::Margin::symmetric(4, 4))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 2.0;
                        if icon_button(ui, icons::INFO, tr("Thông tin ứng dụng, bản quyền", "About, license")).clicked() {
                            app.about.open = true;
                        }
                        ui.add(bpp_ui::Separator::new().vertical());
                        theme_switch(app, ui);
                        ui.add(bpp_ui::Separator::new().vertical());
                        ui.add_space(2.0);
                        language_select(app, ui);
                    });
                });
        });
}

/// Light / dark / system theme switch, shown next to the info button.
fn theme_switch(app: &mut App, ui: &mut Ui) {
    let pal = theme::palette(ui.ctx());
    let options = [
        (ThemeMode::Light, icons::SUN, tr("Giao diện sáng", "Light theme")),
        (ThemeMode::Dark, icons::MOON, tr("Giao diện tối", "Dark theme")),
        (ThemeMode::System, icons::MONITOR, if cfg!(target_os = "macos") { tr("Theo cài đặt của macOS", "Follow macOS setting") } else { tr("Theo cài đặt của Windows", "Follow Windows setting") }),
    ];
    for (mode, icon, hint) in options {
        let selected = app.theme_mode == mode;
        let (rect, resp) = ui.allocate_exact_size(vec2(34.0, 34.0), Sense::click());
        if selected {
            ui.painter().rect_filled(rect, CornerRadius::same(6), pal.secondary);
            ui.painter().rect_stroke(rect, CornerRadius::same(6), Stroke::new(1.0, pal.border), StrokeKind::Inside);
        } else if resp.hovered() {
            ui.painter().rect_filled(rect, CornerRadius::same(6), pal.accent);
        }
        let fg = if selected || resp.hovered() { pal.foreground } else { pal.muted_foreground };
        icons::paint_icon(ui.painter(), Rect::from_center_size(rect.center(), vec2(17.0, 17.0)), &icon, fg, 1.75);
        let resp = bpp_ui::tooltip(resp.on_hover_cursor(egui::CursorIcon::PointingHand), hint);
        if resp.clicked() && !selected {
            app.theme_mode = mode;
            ui.ctx().set_theme(mode.preference());
        }
    }
}

/// Language picker, next to the theme switch. The choice is saved in the settings.
fn language_select(app: &mut App, ui: &mut Ui) {
    let names: Vec<&str> = Lang::ALL.iter().map(|l| l.native_name()).collect();
    let mut idx = Lang::ALL.iter().position(|l| *l == app.lang).unwrap_or(0);
    let resp = ui.add(bpp_ui::Select::new("language", &mut idx, &names).display(app.lang.code()).width(72.0));
    if resp.changed() {
        app.set_lang(Lang::ALL[idx]);
    }
    bpp_ui::tooltip(resp, tr("Ngôn ngữ", "Language"));
}

/// Floating toolbar above the selected cell.
fn draw_cell_toolbar(app: &mut App, ui: &mut Ui, v: &View, full: Rect) {
    let Some(r) = app.selected else { return };
    if r.page != app.page {
        return;
    }
    let Some(content) = app.doc.cell(r).copied() else { return };
    let Some(cell) = app.doc.cell_rects(r.page).get(r.cell).map(|x| v.rect(*x)) else { return };
    let pal = theme::palette(ui.ctx());
    // Estimated toolbar size, to center it above the cell without leaving the canvas.
    let width = if content.mode == FitMode::Fill { 600.0 } else { 380.0 };
    let height = 62.0;
    let x = (cell.center().x - width / 2.0).max(full.left() + 8.0).min((full.right() - width - 8.0).max(full.left() + 8.0));
    let y = if cell.top() - height - 6.0 > full.top() + 44.0 { cell.top() - height - 6.0 } else { cell.top() + 8.0 };
    egui::Area::new(ui.scope_id().with("cell-toolbar"))
        .fixed_pos(pos2(x, y))
        .order(egui::Order::Foreground)
        .show(ui.ctx(), |ui| {
            egui::Frame::new()
                .fill(pal.popover)
                .stroke(Stroke::new(1.0, pal.border))
                .corner_radius(10)
                .shadow(egui::Shadow { offset: [0, 4], blur: 16, spread: 0, color: Color32::from_black_alpha(30) })
                .inner_margin(egui::Margin::symmetric(6, 4))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 2.0;
                        let rot_l = tool_button(ui, icons::ROTATE_CCW, tr("Xoay trái", "Rotate left"), false, false);
                        if bpp_ui::tooltip(rot_l, tr("Xoay trái 90° (Shift+R)", "Rotate left 90° (Shift+R)")).clicked() {
                            app.push(Action::Rotate(r, false));
                        }
                        let rot_r = tool_button(ui, icons::ROTATE_CW, tr("Xoay phải", "Rotate right"), false, false);
                        if bpp_ui::tooltip(rot_r, tr("Xoay phải 90° (R)", "Rotate right 90° (R)")).clicked() {
                            app.push(Action::Rotate(r, true));
                        }
                        ui.add(bpp_ui::Separator::new().vertical());
                        let modes = [
                            (FitMode::Fit, icons::SHRINK, tr("Vừa ô", "Fit"), tr("Hiện trọn ảnh, có thể có viền trắng", "Show the whole photo, may leave white borders")),
                            (FitMode::Fill, icons::EXPAND, tr("Lấp đầy", "Fill"), tr("Phủ kín ô, cắt bớt phần thừa", "Cover the whole cell, cropping the excess")),
                            (FitMode::Stretch, icons::STRETCH_HORIZONTAL, tr("Kéo giãn", "Stretch"), tr("Kéo giãn ảnh cho khít ô (méo tỉ lệ)", "Stretch the photo to the cell (distorts proportions)")),
                        ];
                        for (mode, icon, label, hint) in modes {
                            let b = tool_button(ui, icon, label, content.mode == mode, false);
                            if bpp_ui::tooltip(b, hint).clicked() {
                                app.push(Action::SetMode(r, mode));
                            }
                        }
                        if content.mode == FitMode::Fill {
                            ui.add(bpp_ui::Separator::new().vertical());
                            let out = tool_button(ui, icons::ZOOM_OUT, tr("Thu nhỏ", "Zoom out"), false, false);
                            if bpp_ui::tooltip(out, tr("Bấm hoặc cuộn chuột để thu nhỏ ảnh", "Click or scroll to zoom out")).clicked() {
                                app.push(Action::BeginContinuousEdit);
                                app.push(Action::Zoom(r, content.zoom / 1.15));
                            }
                            // Logarithmic slider: 30% .. 300%.
                            let (rect, _) = ui.allocate_exact_size(egui::vec2(110.0, 50.0), egui::Sense::hover());
                            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect.shrink2(egui::vec2(4.0, 0.0))).layout(egui::Layout::top_down(egui::Align::Center)));
                            child.add_space(9.0);
                            let mut t = (content.zoom / 0.3).log10().clamp(0.0, 1.0);
                            let resp = child.add(bpp_ui::Slider::new(&mut t, 0.0..=1.0));
                            if resp.drag_started() {
                                app.push(Action::BeginContinuousEdit);
                            }
                            if resp.changed() {
                                app.push(Action::Zoom(r, 0.3 * 10f32.powf(t)));
                            }
                            let pct = child.add(
                                egui::Label::new(muted(&format!("{:.0}%", content.zoom * 100.0)))
                                    .sense(egui::Sense::click())
                                    .wrap_mode(egui::TextWrapMode::Extend),
                            );
                            if bpp_ui::tooltip(pct, tr("Bấm để về 100%", "Click to reset to 100%")).clicked() {
                                app.push(Action::BeginContinuousEdit);
                                app.push(Action::Zoom(r, 1.0));
                            }
                            let zin = tool_button(ui, icons::ZOOM_IN, tr("Phóng to", "Zoom in"), false, false);
                            if bpp_ui::tooltip(zin, tr("Bấm hoặc cuộn chuột để phóng to ảnh", "Click or scroll to zoom in")).clicked() {
                                app.push(Action::BeginContinuousEdit);
                                app.push(Action::Zoom(r, content.zoom * 1.15));
                            }
                        }
                        ui.add(bpp_ui::Separator::new().vertical());
                        let del = tool_button(ui, icons::TRASH_2, tr("Bỏ ảnh", "Remove"), false, true);
                        if bpp_ui::tooltip(del, tr("Bỏ ảnh khỏi ô (Delete)", "Remove photo from cell (Delete)")).clicked() {
                            app.push(Action::Clear(r));
                        }
                    });
                });
        });
}

fn muted(text: &str) -> egui::RichText {
    egui::RichText::new(text).size(12.0).weak()
}
