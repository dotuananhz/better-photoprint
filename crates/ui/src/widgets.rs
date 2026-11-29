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

/// Ba nút thu nhỏ / phóng to / đóng cho cửa sổ không viền (thanh công cụ nằm
/// ở thanh tiêu đề). Gọi trong layout phải-sang-trái: nút Đóng nằm ngoài cùng.
pub fn window_controls(ui: &mut Ui, height: f32) {
    let maximized = ui.ctx().input(|i| i.viewport().maximized.unwrap_or(false));
    let size = vec2(46.0, height);
    if caption_button(ui, size, Caption::Close).on_hover_text("Đóng").clicked() {
        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
    }
    let (kind, hint) = if maximized { (Caption::Restore, "Thu về") } else { (Caption::Maximize, "Phóng to") };
    if caption_button(ui, size, kind).on_hover_text(hint).clicked() {
        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
    }
    if caption_button(ui, size, Caption::Minimize).on_hover_text("Thu nhỏ").clicked() {
        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Minimized(true));
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Caption {
    Minimize,
    Maximize,
    Restore,
    Close,
}

fn caption_button(ui: &mut Ui, size: Vec2, kind: Caption) -> Response {
    let p = palette(ui.ctx());
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let painter = ui.painter();
    let mut fg = p.foreground;
    if resp.hovered() {
        let bg = if kind == Caption::Close { Color32::from_rgb(196, 43, 28) } else { p.accent };
        painter.rect_filled(rect, CornerRadius::ZERO, bg);
        if kind == Caption::Close {
            fg = Color32::WHITE;
        }
    }
    let c = rect.center();
    let s = Stroke::new(1.0, fg);
    let h = 5.0;
    match kind {
        Caption::Minimize => {
            painter.line_segment([pos2(c.x - h, c.y + 0.5), pos2(c.x + h, c.y + 0.5)], s);
        }
        Caption::Maximize => {
            painter.rect_stroke(Rect::from_center_size(c, Vec2::splat(2.0 * h)), 1.0, s, StrokeKind::Inside);
        }
        Caption::Restore => {
            let back = Rect::from_center_size(c + vec2(2.0, -2.0), Vec2::splat(2.0 * h - 2.0));
            let front = Rect::from_center_size(c + vec2(-1.0, 1.0), Vec2::splat(2.0 * h - 2.0));
            painter.rect_stroke(back, 1.0, s, StrokeKind::Inside);
            painter.rect_filled(front, 1.0, if resp.hovered() { p.accent } else { p.background });
            painter.rect_stroke(front, 1.0, s, StrokeKind::Inside);
        }
        Caption::Close => {
            painter.line_segment([c + vec2(-h, -h), c + vec2(h, h)], s);
            painter.line_segment([c + vec2(-h, h), c + vec2(h, -h)], s);
        }
    }
    resp
}

/// Vùng kéo cửa sổ: kéo để di chuyển, bấm đúp để phóng to / thu về.
/// Gọi TRƯỚC khi vẽ các nút trên thanh, để các nút vẫn nhận được click.
pub fn window_drag_area(ui: &mut Ui, rect: Rect) {
    let resp = ui.interact(rect, ui.scope_id().with("window-drag"), Sense::click_and_drag());
    if resp.double_clicked() {
        let maximized = ui.ctx().input(|i| i.viewport().maximized.unwrap_or(false));
        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
    } else if resp.drag_started_by(egui::PointerButton::Primary) {
        ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
    }
}

/// Mép kéo để đổi kích thước cửa sổ không viền. Gọi SAU cùng trong khung hình
/// để mép nằm trên mọi thứ khác.
pub fn window_resize_edges(ui: &mut Ui) {
    use egui::{CursorIcon as C, ResizeDirection as D};
    if ui.ctx().input(|i| i.viewport().maximized.unwrap_or(false) || i.viewport().fullscreen.unwrap_or(false)) {
        return;
    }
    let r = ui.ctx().content_rect();
    let t = 5.0;
    let edges = [
        (Rect::from_min_max(r.left_top(), pos2(r.left() + t, r.top() + t)), D::NorthWest, C::ResizeNorthWest),
        (Rect::from_min_max(pos2(r.right() - t, r.top()), pos2(r.right(), r.top() + t)), D::NorthEast, C::ResizeNorthEast),
        (Rect::from_min_max(pos2(r.left(), r.bottom() - t), pos2(r.left() + t, r.bottom())), D::SouthWest, C::ResizeSouthWest),
        (Rect::from_min_max(pos2(r.right() - t, r.bottom() - t), r.right_bottom()), D::SouthEast, C::ResizeSouthEast),
        (Rect::from_min_max(pos2(r.left() + t, r.top()), pos2(r.right() - t, r.top() + t)), D::North, C::ResizeNorth),
        (Rect::from_min_max(pos2(r.left() + t, r.bottom() - t), pos2(r.right() - t, r.bottom())), D::South, C::ResizeSouth),
        (Rect::from_min_max(pos2(r.left(), r.top() + t), pos2(r.left() + t, r.bottom() - t)), D::West, C::ResizeWest),
        (Rect::from_min_max(pos2(r.right() - t, r.top() + t), pos2(r.right(), r.bottom() - t)), D::East, C::ResizeEast),
    ];
    for (i, (rect, dir, cursor)) in edges.into_iter().enumerate() {
        let resp = ui.interact(rect, egui::Id::unique(("window-resize", i)), Sense::drag()).on_hover_cursor(cursor);
        if resp.drag_started() {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::BeginResize(dir));
        }
    }
}

/// Nút dạng icon ở trên, chữ ở dưới (thanh công cụ của ô ảnh).
/// `selected` tô nền cho nút đang bật (ví dụ chế độ Fit/Fill đang chọn).
pub fn tool_button(ui: &mut Ui, icon: Icon, label: &str, selected: bool, destructive: bool) -> Response {
    let p = palette(ui.ctx());
    let font = FontId::proportional(11.0);
    let text_w = ui.fonts_mut(|f| f.layout_no_wrap(label.to_string(), font.clone(), p.foreground)).size().x;
    let size = vec2((text_w + 14.0).max(52.0), 50.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let painter = ui.painter();
    let r = CornerRadius::same(6);
    if selected {
        painter.rect_filled(rect, r, p.secondary);
        painter.rect_stroke(rect, r, Stroke::new(1.0, p.border), StrokeKind::Inside);
    } else if resp.hovered() {
        painter.rect_filled(rect, r, p.accent);
    }
    let fg = if destructive && resp.hovered() {
        p.destructive
    } else if selected || resp.hovered() {
        p.foreground
    } else {
        p.muted_foreground
    };
    let icon_rect = Rect::from_center_size(pos2(rect.center().x, rect.top() + 17.0), Vec2::splat(18.0));
    crate::icons::paint_icon(painter, icon_rect, &icon, fg, 1.75);
    painter.text(pos2(rect.center().x, rect.bottom() - 11.0), Align2::CENTER_CENTER, label, font, fg);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Dấu chọn ở góc trái trên của thẻ ảnh: vòng trống khi rê chuột, dấu tích khi
/// đã chọn, kèm viền đậm quanh thẻ.
pub fn paint_tile_selection(ui: &Ui, rect: Rect, selected: bool, hovered: bool) {
    if !selected && !hovered {
        return;
    }
    let p = palette(ui.ctx());
    let painter = ui.painter_at(rect.expand(2.0));
    let c = pos2(rect.left() + 15.0, rect.top() + 15.0);
    if selected {
        let r = radius(ui.ctx()) as u8;
        painter.rect_stroke(rect, CornerRadius::same(r), Stroke::new(3.0, p.primary), StrokeKind::Inside);
        painter.circle_filled(c, 9.0, p.primary);
        let s = Stroke::new(1.8, p.primary_foreground);
        painter.line_segment([c + vec2(-4.0, 0.0), c + vec2(-1.0, 3.0)], s);
        painter.line_segment([c + vec2(-1.0, 3.0), c + vec2(4.5, -3.0)], s);
    } else {
        painter.circle_filled(c, 9.0, Color32::from_black_alpha(70));
        painter.circle_stroke(c, 9.0, Stroke::new(1.5, Color32::WHITE));
    }
}
