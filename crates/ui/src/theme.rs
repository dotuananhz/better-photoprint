//! The UI kit's colors and sizes (tokens), and how they are applied to egui.
//!
//! Every component takes its colors from [`palette`], never its own, so changing
//! the look only means changing the palette here.

use egui::{Color32, CornerRadius, Stroke};

/// The colors of one theme (light or dark).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    /// Window and panel background.
    pub background: Color32,
    /// Main text.
    pub foreground: Color32,
    /// Secondary background (work area, tab bar, inputs).
    pub muted: Color32,
    /// Secondary text, labels.
    pub muted_foreground: Color32,
    /// Background of a hovered item.
    pub accent: Color32,
    pub accent_foreground: Color32,
    /// Secondary button.
    pub secondary: Color32,
    pub secondary_foreground: Color32,
    /// Primary button.
    pub primary: Color32,
    pub primary_foreground: Color32,
    /// Dangerous action (delete).
    pub destructive: Color32,
    /// Border.
    pub border: Color32,
    /// Input border.
    pub input: Color32,
    /// Focus ring, highlighted border.
    pub ring: Color32,
    /// Popup and dialog background.
    pub popover: Color32,
    pub card: Color32,
    /// Background of the app logo tile (the icon on it is white).
    pub brand: Color32,
    /// Warning box: background, border and text.
    pub warning_bg: Color32,
    pub warning_border: Color32,
    pub warning_fg: Color32,
}

const fn rgb(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

impl Palette {
    pub const LIGHT: Palette = Palette {
        background: rgb(255, 255, 255),
        foreground: rgb(10, 10, 10),
        muted: rgb(244, 244, 245),
        muted_foreground: rgb(113, 113, 122),
        accent: rgb(244, 244, 245),
        accent_foreground: rgb(24, 24, 27),
        secondary: rgb(244, 244, 245),
        secondary_foreground: rgb(24, 24, 27),
        primary: rgb(24, 24, 27),
        primary_foreground: rgb(250, 250, 250),
        destructive: rgb(220, 38, 38),
        border: rgb(228, 228, 231),
        input: rgb(212, 212, 216),
        ring: rgb(113, 113, 122),
        popover: rgb(255, 255, 255),
        card: rgb(255, 255, 255),
        brand: rgb(24, 24, 27),
        warning_bg: rgb(255, 251, 235),
        warning_border: rgb(253, 230, 138),
        warning_fg: rgb(146, 64, 14),
    };

    pub const DARK: Palette = Palette {
        background: rgb(18, 18, 20),
        foreground: rgb(244, 244, 245),
        muted: rgb(39, 39, 42),
        muted_foreground: rgb(161, 161, 170),
        accent: rgb(39, 39, 42),
        accent_foreground: rgb(244, 244, 245),
        secondary: rgb(39, 39, 42),
        secondary_foreground: rgb(244, 244, 245),
        primary: rgb(244, 244, 245),
        primary_foreground: rgb(24, 24, 27),
        destructive: rgb(248, 113, 113),
        border: rgb(46, 46, 50),
        input: rgb(63, 63, 70),
        ring: rgb(161, 161, 170),
        popover: rgb(28, 28, 31),
        card: rgb(28, 28, 31),
        brand: rgb(63, 63, 70),
        warning_bg: rgb(48, 36, 14),
        warning_border: rgb(120, 85, 20),
        warning_fg: rgb(252, 211, 77),
    };
}

/// Standard corner radius (buttons, inputs, photo cards).
pub const RADIUS: u8 = 8;
/// Corner radius of dialogs and popups.
pub const RADIUS_LG: u8 = 12;
/// Standard height of buttons and pickers.
pub const CONTROL_HEIGHT: f32 = 34.0;

/// The palette in use (following egui's current light/dark mode).
pub fn palette(ctx: &egui::Context) -> Palette {
    if ctx.theme() == egui::Theme::Dark {
        Palette::DARK
    } else {
        Palette::LIGHT
    }
}

/// Standard corner radius.
pub fn radius(_ctx: &egui::Context) -> f32 {
    RADIUS as f32
}

/// Install the app's fonts and style. Call once at startup.
pub fn install(ctx: &egui::Context) {
    crate::fonts::install(ctx);
    ctx.set_style_of(egui::Theme::Light, style(Palette::LIGHT, false));
    ctx.set_style_of(egui::Theme::Dark, style(Palette::DARK, true));
}

fn style(p: Palette, dark: bool) -> egui::Style {
    let mut s = egui::Style::default();
    let v = &mut s.visuals;
    *v = if dark { egui::Visuals::dark() } else { egui::Visuals::light() };
    v.override_text_color = Some(p.foreground);
    v.panel_fill = p.background;
    v.window_fill = p.popover;
    v.window_stroke = Stroke::new(1.0, p.border);
    v.window_corner_radius = CornerRadius::same(RADIUS_LG);
    v.menu_corner_radius = CornerRadius::same(RADIUS);
    v.window_shadow = egui::Shadow { offset: [0, 8], blur: 24, spread: 0, color: Color32::from_black_alpha(if dark { 90 } else { 28 }) };
    v.popup_shadow = egui::Shadow { offset: [0, 4], blur: 16, spread: 0, color: Color32::from_black_alpha(if dark { 80 } else { 24 }) };
    v.extreme_bg_color = p.background;
    v.faint_bg_color = p.muted;
    v.code_bg_color = p.muted;
    v.hyperlink_color = p.foreground;
    v.selection.bg_fill = p.ring.gamma_multiply(0.35);
    v.selection.stroke = Stroke::new(1.0, p.foreground);
    v.weak_text_color = Some(p.muted_foreground);

    let r = CornerRadius::same(RADIUS);
    let w = &mut v.widgets;
    w.noninteractive.bg_fill = p.background;
    w.noninteractive.weak_bg_fill = p.background;
    w.noninteractive.bg_stroke = Stroke::new(1.0, p.border);
    w.noninteractive.fg_stroke = Stroke::new(1.0, p.foreground);
    w.noninteractive.corner_radius = r;
    w.inactive.bg_fill = p.muted;
    w.inactive.weak_bg_fill = p.background;
    w.inactive.bg_stroke = Stroke::new(1.0, p.input);
    w.inactive.fg_stroke = Stroke::new(1.0, p.foreground);
    w.inactive.corner_radius = r;
    w.hovered.bg_fill = p.accent;
    w.hovered.weak_bg_fill = p.accent;
    w.hovered.bg_stroke = Stroke::new(1.0, p.ring);
    w.hovered.fg_stroke = Stroke::new(1.0, p.foreground);
    w.hovered.corner_radius = r;
    w.hovered.expansion = 0.0;
    w.active.bg_fill = p.accent;
    w.active.weak_bg_fill = p.accent;
    w.active.bg_stroke = Stroke::new(1.0, p.ring);
    w.active.fg_stroke = Stroke::new(1.0, p.foreground);
    w.active.corner_radius = r;
    w.active.expansion = 0.0;
    w.open = w.active;

    let sp = &mut s.spacing;
    sp.item_spacing = egui::vec2(8.0, 6.0);
    sp.button_padding = egui::vec2(12.0, 6.0);
    sp.interact_size = egui::vec2(34.0, CONTROL_HEIGHT);
    sp.menu_margin = egui::Margin::same(6);
    sp.window_margin = egui::Margin::same(16);
    s.interaction.tooltip_delay = 0.35;

    use egui::{FontFamily::Proportional, FontId, TextStyle};
    s.text_styles = [
        (TextStyle::Small, FontId::new(12.0, Proportional)),
        (TextStyle::Body, FontId::new(14.0, Proportional)),
        (TextStyle::Button, FontId::new(14.0, Proportional)),
        (TextStyle::Heading, FontId::new(18.0, Proportional)),
        (TextStyle::Monospace, FontId::new(13.0, egui::FontFamily::Monospace)),
    ]
    .into();
    s
}
