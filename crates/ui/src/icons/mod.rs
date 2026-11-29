//! Icon của app: file SVG của bộ Lucide (giấy phép ISC, xem
//! `assets/icons/LICENSE-LUCIDE.txt`) nhúng vào chương trình, đọc bằng bộ đọc
//! SVG riêng và vẽ bằng tiny-skia đúng kích thước điểm ảnh cần hiển thị.
//! Mỗi (icon, kích thước) chỉ vẽ một lần rồi giữ lại làm texture.

mod svg;

use egui::{Color32, Rect, Response, Sense, TextureHandle, TextureOptions, Ui, Vec2, Widget};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

/// Một icon: tên và mã SVG.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Icon {
    pub name: &'static str,
    pub svg: &'static str,
}

macro_rules! icons {
    ($($id:ident = $file:literal),* $(,)?) => {
        $(pub const $id: Icon = Icon { name: $file, svg: include_str!(concat!("../../assets/icons/", $file, ".svg")) };)*
        /// Mọi icon có sẵn (để kiểm tra).
        pub const ALL: &[Icon] = &[$($id),*];
    };
}

icons! {
    CHECK = "check",
    CHEVRON_DOWN = "chevron-down",
    CHEVRON_LEFT = "chevron-left",
    CHEVRON_RIGHT = "chevron-right",
    EXPAND = "expand",
    IMAGE = "image",
    INFO = "info",
    EXTERNAL_LINK = "external-link",
    REFRESH_CW = "refresh-cw",
    IMAGE_PLUS = "image-plus",
    LAYOUT_GRID = "layout-grid",
    LIST_CHECKS = "list-checks",
    LIST_X = "list-x",
    MINUS = "minus",
    PLUS = "plus",
    PRINTER = "printer",
    REDO_2 = "redo-2",
    ROTATE_CCW = "rotate-ccw",
    ROTATE_CW = "rotate-cw",
    SETTINGS_2 = "settings-2",
    SHRINK = "shrink",
    STRETCH_HORIZONTAL = "stretch-horizontal",
    TRASH_2 = "trash-2",
    TRIANGLE_ALERT = "triangle-alert",
    UNDO_2 = "undo-2",
    X = "x",
    ZOOM_IN = "zoom-in",
    ZOOM_OUT = "zoom-out",
}

type Cache = Arc<Mutex<HashMap<(&'static str, u32, u32), Option<TextureHandle>>>>;

/// Vẽ `icon` vừa trong `rect`, màu `color`, nét dày `stroke` (theo khung 24).
pub fn paint_icon(painter: &egui::Painter, rect: Rect, icon: &Icon, color: Color32, stroke: f32) {
    let ctx = painter.ctx();
    let side = rect.width().min(rect.height());
    let px = (side * ctx.pixels_per_point()).round().max(1.0) as u32;
    let key = (icon.name, px, (stroke * 100.0) as u32);
    let cache: Cache = ctx.data_mut(|d| d.get_temp_mut_or_default::<Cache>(egui::Id::unique("bpp-ui-icon-cache")).clone());
    let tex = {
        let mut map = cache.lock().unwrap_or_else(|e| e.into_inner());
        map.entry(key)
            .or_insert_with(|| {
                let paths = match svg::parse(icon.svg) {
                    Ok(p) => p,
                    Err(e) => {
                        log::warn!("icon {}: {e}", icon.name);
                        return None;
                    }
                };
                let img = svg::rasterize(&paths, px, stroke)?;
                Some(ctx.load_texture(format!("icon-{}-{px}", icon.name), img, TextureOptions::LINEAR))
            })
            .clone()
    };
    if let Some(tex) = tex {
        let r = Rect::from_center_size(rect.center(), Vec2::splat(side));
        painter.image(tex.id(), r, Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), color);
    }
}

/// Logo của app (icon cửa sổ / thanh tác vụ): `icon` trắng trên nền bo góc màu `bg`.
pub fn logo_icon_data(icon: &Icon, px: u32, bg: [u8; 3]) -> Option<egui::IconData> {
    let paths = svg::parse(icon.svg).ok()?;
    let rgba = svg::logo_rgba(&paths, px, bg)?;
    Some(egui::IconData { rgba, width: px, height: px })
}

/// Logo vẽ trong giao diện (góc trái thanh công cụ).
pub fn paint_logo(painter: &egui::Painter, rect: Rect, icon: &Icon, bg: Color32) {
    let side = rect.width().min(rect.height());
    let r = Rect::from_center_size(rect.center(), Vec2::splat(side));
    painter.rect_filled(r, egui::CornerRadius::same((side * 0.22) as u8), bg);
    paint_icon(painter, r.shrink(side * 0.19), icon, Color32::WHITE, 2.0);
}

/// Icon đứng riêng như một widget.
pub struct IconView {
    icon: Icon,
    size: f32,
    color: Option<Color32>,
}

impl IconView {
    pub fn new(icon: Icon) -> Self {
        Self { icon, size: 16.0, color: None }
    }
    pub fn size(mut self, size: f32) -> Self {
        self.size = size;
        self
    }
    pub fn color(mut self, color: Color32) -> Self {
        self.color = Some(color);
        self
    }
}

impl Widget for IconView {
    fn ui(self, ui: &mut Ui) -> Response {
        let (rect, resp) = ui.allocate_exact_size(Vec2::splat(self.size), Sense::hover());
        let color = self.color.unwrap_or_else(|| ui.visuals().text_color());
        paint_icon(ui.painter(), rect, &self.icon, color, 2.0);
        resp
    }
}
