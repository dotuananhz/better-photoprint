//! App icons: SVG files from the Lucide set (ISC license, see
//! `assets/icons/LICENSE-LUCIDE.txt`) embedded in the binary, parsed by our own
//! SVG reader and drawn with tiny-skia at the exact pixel size shown.
//! Each (icon, size) pair is drawn once and kept as a texture.

mod svg;

use egui::{Color32, Rect, Response, Sense, TextureHandle, TextureOptions, Ui, Vec2, Widget};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

/// An icon: name and SVG source.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Icon {
    pub name: &'static str,
    pub svg: &'static str,
}

macro_rules! icons {
    ($($id:ident = $file:literal),* $(,)?) => {
        $(pub const $id: Icon = Icon { name: $file, svg: include_str!(concat!("../../assets/icons/", $file, ".svg")) };)*
        /// Every available icon (for tests).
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
    MONITOR = "monitor",
    MOON = "moon",
    SUN = "sun",
    PLUS = "plus",
    PRINTER = "printer",
    REDO_2 = "redo-2",
    ROTATE_CCW = "rotate-ccw",
    ROTATE_CW = "rotate-cw",
    SETTINGS_2 = "settings-2",
    SHOPPING_CART = "shopping-cart",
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

/// Draw `icon` to fit in `rect`, in `color`, with stroke width `stroke` (on the 24 grid).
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

pub use svg::LogoColors;

/// Kahald logo kit colors.
pub const KAHALD_LIME: [u8; 3] = [0xCE, 0xFA, 0x73];
pub const KAHALD_INK: [u8; 3] = [0x18, 0x22, 0x11];
pub const KAHALD_CHARCOAL: [u8; 3] = [0x12, 0x15, 0x12];

/// Logo colors: lime tile, ink printer, and the kit's thin charcoal border so the tile
/// also holds on light backgrounds (taskbar, light theme). The same in light and dark mode.
pub fn logo_colors() -> LogoColors {
    LogoColors { tile: KAHALD_LIME, ink: KAHALD_INK, border: Some(KAHALD_CHARCOAL) }
}

/// The app logo as RGBA, `px` × `px` (window icon, PNG/ICO export).
pub fn app_logo_rgba(px: u32, colors: LogoColors) -> Option<Vec<u8>> {
    let pixmap = svg::app_logo_pixmap(px, colors)?;
    Some(svg::unpremultiplied_rgba(&pixmap))
}

/// Window / taskbar icon.
pub fn app_icon_data(px: u32) -> Option<egui::IconData> {
    let rgba = app_logo_rgba(px, logo_colors())?;
    Some(egui::IconData { rgba, width: px, height: px })
}

type LogoCache = Arc<Mutex<HashMap<(u32, LogoColors), Option<TextureHandle>>>>;

/// Logo drawn in the UI (toolbar, About dialog).
pub fn paint_logo(painter: &egui::Painter, rect: Rect) {
    let ctx = painter.ctx();
    let side = rect.width().min(rect.height());
    let px = (side * ctx.pixels_per_point()).round().max(1.0) as u32;
    let colors = logo_colors();
    let cache: LogoCache = ctx.data_mut(|d| d.get_temp_mut_or_default::<LogoCache>(egui::Id::unique("bpp-ui-logo-cache")).clone());
    let tex = {
        let mut map = cache.lock().unwrap_or_else(|e| e.into_inner());
        map.entry((px, colors))
            .or_insert_with(|| {
                let rgba = app_logo_rgba(px, colors)?;
                let img = egui::ColorImage::from_rgba_unmultiplied([px as usize, px as usize], &rgba);
                Some(ctx.load_texture(format!("app-logo-{px}"), img, TextureOptions::LINEAR))
            })
            .clone()
    };
    if let Some(tex) = tex {
        let r = Rect::from_center_size(rect.center(), Vec2::splat(side));
        painter.image(tex.id(), r, Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), Color32::WHITE);
    }
}

/// A standalone icon widget.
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
