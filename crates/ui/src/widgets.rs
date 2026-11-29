//! Widget riêng của app, vẽ bằng egui Painter theo bảng màu của theme.

use crate::icons::Icon;
use crate::theme::{palette, radius};
use crate::{tooltip, Button, ButtonSize, ButtonVariant};
use egui::{
    pos2, vec2, Align2, Color32, CornerRadius, FontId, Rect, Response, Sense, Shape, Stroke, StrokeKind,
    TextureHandle, Ui, Vec2,
};

/// Nút chỉ có icon, kèm tooltip.
pub fn icon_button(ui: &mut Ui, icon: Icon, hint: &str) -> Response {
    let r = ui.add(Button::new(hint).icon(icon).size(ButtonSize::Icon).variant(ButtonVariant::Ghost));
    tooltip(r, hint)
}

/// Nút có icon và chữ.
pub fn button(ui: &mut Ui, icon: Icon, text: &str, variant: ButtonVariant) -> Response {
    ui.add(Button::new(text).icon(icon).variant(variant))
}

/// Viền đứt nét quanh `rect`.
pub fn dashed_rect(painter: &egui::Painter, rect: Rect, stroke: Stroke, dash: f32, gap: f32) {
    let pts = [rect.left_top(), rect.right_top(), rect.right_bottom(), rect.left_bottom(), rect.left_top()];
    painter.extend(Shape::dashed_line(&pts, stroke, dash, gap));
}

/// Ô minh hoạ một bố cục trong bảng "Chia ô". `cells` là toạ độ 0..1.
pub fn layout_thumbnail(ui: &mut Ui, cells: &[Rect], aspect: f32, selected: bool, label: &str) -> Response {
    let p = palette(ui.ctx());
    let tile = vec2(88.0, 92.0);
    let (rect, resp) = ui.allocate_exact_size(tile, Sense::click());
    let hovered = resp.hovered();
    let painter = ui.painter_at(rect);
    let bg = if selected { p.accent } else if hovered { p.muted } else { Color32::TRANSPARENT };
    painter.rect(
        rect,
        CornerRadius::same(radius(ui.ctx()) as u8),
        bg,
        Stroke::new(if selected { 2.0 } else { 1.0 }, if selected { p.ring } else { p.border }),
        StrokeKind::Inside,
    );
    // Trang thu nhỏ theo đúng tỉ lệ khổ giấy.
    let max = vec2(tile.x - 24.0, tile.y - 36.0);
    let size = if aspect >= max.x / max.y { vec2(max.x, max.x / aspect) } else { vec2(max.y * aspect, max.y) };
    let page = Rect::from_center_size(pos2(rect.center().x, rect.top() + 8.0 + max.y / 2.0), size);
    painter.rect_filled(page, CornerRadius::same(2), p.background);
    let fill = if selected { p.ring.gamma_multiply(0.35) } else { p.muted_foreground.gamma_multiply(0.25) };
    for c in cells {
        let r = Rect::from_min_max(
            pos2(page.left() + c.left() * page.width(), page.top() + c.top() * page.height()),
            pos2(page.left() + c.right() * page.width(), page.top() + c.bottom() * page.height()),
        )
        .shrink(1.5);
        painter.rect_filled(r, CornerRadius::same(2), fill);
    }
    painter.text(
        pos2(rect.center().x, rect.bottom() - 13.0),
        Align2::CENTER_CENTER,
        label,
        FontId::proportional(11.5),
        if selected { p.foreground } else { p.muted_foreground },
    );
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Thẻ ảnh trong danh sách: ảnh cắt vuông, tên file, nhãn góc (ví dụ "Trang 1").
pub fn photo_tile(
    ui: &mut Ui,
    size: f32,
    texture: Option<&TextureHandle>,
    name: &str,
    badge: Option<&str>,
    dimmed: bool,
) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::click_and_drag());
    paint_photo_tile(ui, rect, texture, name, badge, dimmed, resp.hovered());
    resp
}

pub fn paint_photo_tile(
    ui: &Ui,
    rect: Rect,
    texture: Option<&TextureHandle>,
    name: &str,
    badge: Option<&str>,
    dimmed: bool,
    hovered: bool,
) {
    let p = palette(ui.ctx());
    let r = radius(ui.ctx()) as u8;
    let painter = ui.painter_at(rect);
    match texture {
        Some(tex) => {
            let uv = cover_uv(tex.size_vec2(), rect.size());
            let tint = if dimmed { Color32::from_white_alpha(90) } else { Color32::WHITE };
            egui::Image::from_texture(tex)
                .uv(uv)
                .corner_radius(r)
                .tint(tint)
                .paint_at(ui, rect);
        }
        None => {
            painter.rect_filled(rect, CornerRadius::same(r), p.muted);
            painter.text(rect.center(), Align2::CENTER_CENTER, "Đang tải…", FontId::proportional(11.0), p.muted_foreground);
        }
    }
    // Dải tối dưới đáy để đọc tên file.
    let band = Rect::from_min_max(pos2(rect.left(), rect.bottom() - 22.0), rect.right_bottom());
    let mut mesh = egui::Mesh::default();
    let top = Color32::from_black_alpha(0);
    let bottom = Color32::from_black_alpha(150);
    mesh.colored_vertex(band.left_top(), top);
    mesh.colored_vertex(band.right_top(), top);
    mesh.colored_vertex(band.right_bottom(), bottom);
    mesh.colored_vertex(band.left_bottom(), bottom);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    painter.add(mesh);
    let name_galley = one_line(ui, name, FontId::proportional(10.5), rect.width() - 10.0);
    painter.galley(pos2(rect.left() + 5.0, rect.bottom() - 16.0), name_galley, Color32::WHITE);
    if let Some(b) = badge {
        let g = painter.layout_no_wrap(b.to_string(), FontId::proportional(10.0), Color32::WHITE);
        let br = Rect::from_min_size(pos2(rect.right() - g.size().x - 14.0, rect.top() + 5.0), g.size() + vec2(8.0, 4.0));
        painter.rect_filled(br, CornerRadius::same(8), Color32::from_rgba_unmultiplied(24, 24, 27, 220));
        painter.galley(br.min + vec2(4.0, 2.0), g, Color32::WHITE);
    }
    let stroke = if hovered { Stroke::new(2.0, p.ring) } else { Stroke::new(1.0, p.border) };
    painter.rect_stroke(rect, CornerRadius::same(r), stroke, StrokeKind::Inside);
}

/// Một dòng chữ, quá dài thì cắt và thêm "…".
fn one_line(ui: &Ui, text: &str, font: FontId, max_width: f32) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::simple_singleline(text.to_string(), font, Color32::WHITE);
    job.wrap = egui::text::TextWrapping::truncate_at_width(max_width);
    ui.fonts_mut(|f| f.layout_job(job))
}

/// Vùng UV để ảnh lấp đầy khung (cắt phần thừa, giữ tỉ lệ).
pub fn cover_uv(img: Vec2, frame: Vec2) -> Rect {
    if img.x <= 0.0 || img.y <= 0.0 || frame.x <= 0.0 || frame.y <= 0.0 {
        return Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    }
    let img_aspect = img.x / img.y;
    let frame_aspect = frame.x / frame.y;
    if img_aspect > frame_aspect {
        let w = frame_aspect / img_aspect;
        Rect::from_min_max(pos2((1.0 - w) / 2.0, 0.0), pos2((1.0 + w) / 2.0, 1.0))
    } else {
        let h = img_aspect / frame_aspect;
        Rect::from_min_max(pos2(0.0, (1.0 - h) / 2.0), pos2(1.0, (1.0 + h) / 2.0))
    }
}

/// Khung gợi ý thả file, viền đứt nét.
pub fn drop_hint(ui: &mut Ui, text: &str, highlighted: bool) -> Response {
    let p = palette(ui.ctx());
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 52.0), Sense::click());
    let color = if highlighted { p.ring } else { p.border };
    if highlighted {
        ui.painter().rect_filled(rect, CornerRadius::same(radius(ui.ctx()) as u8), p.ring.gamma_multiply(0.08));
    }
    dashed_rect(ui.painter(), rect.shrink(0.5), Stroke::new(1.0, color), 5.0, 4.0);
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, text, FontId::proportional(12.0), p.muted_foreground);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Chữ phụ nhỏ, màu nhạt.
pub fn muted_text(ui: &mut Ui, text: impl Into<String>) -> Response {
    let p = palette(ui.ctx());
    ui.label(egui::RichText::new(text.into()).color(p.muted_foreground).size(12.0))
}
