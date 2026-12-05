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

/// Background of the macOS icon plate: the dark green of the Kahald logo kit.
pub const MACOS_ICON_BG: [u8; 3] = [0x20, 0x27, 0x1F];

/// The logo as a macOS icon, `px` × `px`. macOS app icons are not edge to edge: on
/// Apple's icon grid the rounded-square plate fills 824/1024 of the canvas, centered,
/// over a soft shadow. The plate is the kit's dark green, with the logo (tilted lime
/// tile and printer) at 600/1024 in its middle.
pub fn macos_icon_rgba(px: u32) -> Option<Vec<u8>> {
    let plate = svg::unpremultiplied_rgba(&svg::macos_plate_pixmap(px, MACOS_ICON_BG)?);
    let logo_px = (px as f32 * 600.0 / 1024.0).round() as u32;
    let logo = app_logo_rgba(logo_px, logo_colors())?;
    let (px, logo_px) = (px as usize, logo_px as usize);
    // Shadow: the plate's alpha, moved down a little, blurred, 30% black.
    let mut alpha = vec![0.0f32; px * px];
    let shift = px / 100;
    for y in shift..px {
        for x in 0..px {
            alpha[y * px + x] = f32::from(plate[((y - shift) * px + x) * 4 + 3]) / 255.0;
        }
    }
    let radius = (px / 80).max(1);
    for _ in 0..3 {
        alpha = box_blur(&alpha, px, radius);
    }
    let mut out = vec![0u8; px * px * 4];
    for (i, a) in alpha.iter().enumerate() {
        out[i * 4 + 3] = (a * 0.30 * 255.0).round() as u8; // black, 30%
    }
    draw_over(&mut out, px, &plate, px, 0);
    draw_over(&mut out, px, &logo, logo_px, (px - logo_px) / 2);
    Some(out)
}

/// Draws the square image `src` (`side` × `side`, straight-alpha RGBA) over `dst`
/// (`dst_side` wide) with its top-left corner at (`offset`, `offset`): "source over".
fn draw_over(dst: &mut [u8], dst_side: usize, src: &[u8], side: usize, offset: usize) {
    for y in 0..side {
        for x in 0..side {
            let s = (y * side + x) * 4;
            let d = ((y + offset) * dst_side + x + offset) * 4;
            let sa = f32::from(src[s + 3]) / 255.0;
            let da = f32::from(dst[d + 3]) / 255.0;
            let oa = sa + da * (1.0 - sa);
            if oa > 0.0 {
                for c in 0..3 {
                    let v = (f32::from(src[s + c]) * sa + f32::from(dst[d + c]) * da * (1.0 - sa)) / oa;
                    dst[d + c] = v.round() as u8;
                }
            }
            dst[d + 3] = (oa * 255.0).round() as u8;
        }
    }
}

/// One horizontal and one vertical box blur pass over a `side` × `side` grid.
fn box_blur(src: &[f32], side: usize, radius: usize) -> Vec<f32> {
    let pass = |input: &[f32], horizontal: bool| {
        let mut out = vec![0.0f32; input.len()];
        let width = (2 * radius + 1) as f32;
        for line in 0..side {
            let at = |i: usize| if horizontal { line * side + i } else { i * side + line };
            let mut sum: f32 = (0..=radius.min(side - 1)).map(|i| input[at(i)]).sum();
            for i in 0..side {
                out[at(i)] = sum / width;
                if i + radius + 1 < side {
                    sum += input[at(i + radius + 1)];
                }
                if i >= radius {
                    sum -= input[at(i - radius)];
                }
            }
        }
        out
    };
    pass(&pass(src, true), false)
}

/// Window / taskbar icon. On macOS this is also the Dock icon while the app runs,
/// so it follows the macOS icon grid.
pub fn app_icon_data(px: u32) -> Option<egui::IconData> {
    if cfg!(target_os = "macos") {
        return Some(egui::IconData { rgba: macos_icon_rgba(px)?, width: px, height: px });
    }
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
