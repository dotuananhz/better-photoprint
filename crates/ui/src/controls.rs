//! Small controls: switch, slider, separator, badge, tooltip, card.

use crate::theme::{palette, RADIUS, RADIUS_LG};
use egui::{pos2, vec2, Color32, CornerRadius, FontId, Rect, Response, Sense, Stroke, StrokeKind, Ui, Widget};

// ---- Switch -------------------------------------------------------------------

/// On/off switch.
pub struct Switch<'a> {
    on: &'a mut bool,
}

impl<'a> Switch<'a> {
    pub fn new(on: &'a mut bool) -> Self {
        Self { on }
    }
}

impl Widget for Switch<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let p = palette(ui.ctx());
        let size = vec2(36.0, 20.0);
        let (rect, mut resp) = ui.allocate_exact_size(size, Sense::click());
        if resp.clicked() {
            *self.on = !*self.on;
            resp.mark_changed();
        }
        let t = ui.ctx().animate_bool_with_time(resp.id, *self.on, 0.12);
        let enabled = ui.is_enabled();
        let track = p.input.lerp_to_gamma(p.primary, t);
        let track = if enabled { track } else { track.gamma_multiply(0.5) };
        let painter = ui.painter();
        painter.rect_filled(rect, CornerRadius::same(10), track);
        let x = egui::lerp(rect.left() + 10.0..=rect.right() - 10.0, t);
        let knob = pos2(x, rect.center().y);
        painter.circle_filled(knob + vec2(0.0, 0.5), 8.0, Color32::from_black_alpha(30));
        painter.circle_filled(knob, 8.0, p.background);
        if enabled {
            resp.on_hover_cursor(egui::CursorIcon::PointingHand)
        } else {
            resp
        }
    }
}

// ---- Slider -------------------------------------------------------------------

/// Slider picking a number in `range`, taking the remaining width.
pub struct Slider<'a> {
    value: &'a mut f32,
    range: std::ops::RangeInclusive<f32>,
}

impl<'a> Slider<'a> {
    pub fn new(value: &'a mut f32, range: std::ops::RangeInclusive<f32>) -> Self {
        Self { value, range }
    }
}

impl Widget for Slider<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let p = palette(ui.ctx());
        let width = ui.available_width().max(60.0);
        let (rect, mut resp) = ui.allocate_exact_size(vec2(width, 20.0), Sense::click_and_drag());
        let (lo, hi) = (*self.range.start(), *self.range.end());
        let track = Rect::from_min_max(pos2(rect.left() + 8.0, rect.center().y - 2.0), pos2(rect.right() - 8.0, rect.center().y + 2.0));
        if let Some(pos) = resp.interact_pointer_pos() {
            if resp.dragged() || resp.clicked() {
                let t = ((pos.x - track.left()) / track.width()).clamp(0.0, 1.0);
                let v = lo + t * (hi - lo);
                if (v - *self.value).abs() > f32::EPSILON {
                    *self.value = v;
                    resp.mark_changed();
                }
            }
        }
        let t = if hi > lo { ((*self.value - lo) / (hi - lo)).clamp(0.0, 1.0) } else { 0.0 };
        let x = egui::lerp(track.left()..=track.right(), t);
        let painter = ui.painter();
        painter.rect_filled(track, CornerRadius::same(2), p.muted.lerp_to_gamma(p.input, 0.6));
        painter.rect_filled(Rect::from_min_max(track.min, pos2(x, track.max.y)), CornerRadius::same(2), p.primary);
        let knob = pos2(x, rect.center().y);
        painter.circle_filled(knob + vec2(0.0, 1.0), 8.0, Color32::from_black_alpha(25));
        painter.circle_filled(knob, 8.0, p.background);
        let ring = if resp.hovered() || resp.dragged() { 2.0 } else { 1.5 };
        painter.circle_stroke(knob, 8.0, Stroke::new(ring, p.primary));
        resp.on_hover_cursor(egui::CursorIcon::PointingHand)
    }
}

// ---- Separator ----------------------------------------------------------------

/// Thin line, horizontal (default) or vertical.
#[derive(Default)]
pub struct Separator {
    vertical: bool,
}

impl Separator {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn vertical(mut self) -> Self {
        self.vertical = true;
        self
    }
}

impl Widget for Separator {
    fn ui(self, ui: &mut Ui) -> Response {
        let p = palette(ui.ctx());
        if self.vertical {
            let h = ui.available_height().clamp(16.0, 28.0);
            let (rect, resp) = ui.allocate_exact_size(vec2(9.0, h), Sense::hover());
            ui.painter().vline(rect.center().x, rect.y_range(), Stroke::new(1.0, p.border));
            resp
        } else {
            let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 9.0), Sense::hover());
            ui.painter().hline(rect.x_range(), rect.center().y, Stroke::new(1.0, p.border));
            resp
        }
    }
}

// ---- Badge --------------------------------------------------------------------

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BadgeVariant {
    #[default]
    Default,
    Secondary,
    Destructive,
}

/// Small rounded label (counts, status).
pub struct Badge {
    text: String,
    variant: BadgeVariant,
}

impl Badge {
    pub fn new(text: impl Into<String>) -> Self {
        Self { text: text.into(), variant: BadgeVariant::Default }
    }
    pub fn variant(mut self, variant: BadgeVariant) -> Self {
        self.variant = variant;
        self
    }
}

impl Widget for Badge {
    fn ui(self, ui: &mut Ui) -> Response {
        let p = palette(ui.ctx());
        let (bg, fg) = match self.variant {
            BadgeVariant::Default => (p.primary, p.primary_foreground),
            BadgeVariant::Secondary => (p.secondary, p.secondary_foreground),
            BadgeVariant::Destructive => (p.destructive, Color32::WHITE),
        };
        let galley = ui.painter().layout_no_wrap(self.text, FontId::proportional(12.0), fg);
        let (rect, resp) = ui.allocate_exact_size(galley.size() + vec2(16.0, 6.0), Sense::hover());
        ui.painter().rect_filled(rect, CornerRadius::same(255), bg);
        ui.painter().galley(rect.center() - galley.size() / 2.0, galley, fg);
        resp
    }
}

// ---- Tooltip ------------------------------------------------------------------

/// Attach a hover tooltip.
pub fn tooltip(resp: Response, text: &str) -> Response {
    resp.on_hover_text(text)
}

// ---- Card ---------------------------------------------------------------------

/// Content frame with a border and rounded corners.
#[derive(Default)]
pub struct Card;

impl Card {
    pub fn new() -> Self {
        Self
    }
    pub fn show<R>(self, ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> egui::InnerResponse<R> {
        let p = palette(ui.ctx());
        egui::Frame::new()
            .fill(p.card)
            .stroke(Stroke::new(1.0, p.border))
            .corner_radius(CornerRadius::same(RADIUS_LG))
            .inner_margin(egui::Margin::same(16))
            .show(ui, add)
    }
}

/// Title and description at the top of a card, popup or dialog.
pub fn card_header(ui: &mut Ui, title: &str, description: &str) {
    let p = palette(ui.ctx());
    ui.label(egui::RichText::new(title).size(15.0).strong().color(p.foreground));
    if !description.is_empty() {
        ui.label(egui::RichText::new(description).size(13.0).color(p.muted_foreground));
    }
}

/// Background frame for popups (dropdowns, popovers).
pub(crate) fn popup_frame(ctx: &egui::Context) -> egui::Frame {
    let p = palette(ctx);
    egui::Frame::new()
        .fill(p.popover)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(CornerRadius::same(RADIUS + 2))
        .shadow(ctx.global_style().visuals.popup_shadow)
        .inner_margin(egui::Margin::same(6))
}

#[allow(dead_code)]
pub(crate) fn focus_ring(ui: &Ui, rect: Rect) {
    let p = palette(ui.ctx());
    ui.painter().rect_stroke(rect.expand(2.0), CornerRadius::same(RADIUS + 2), Stroke::new(2.0, p.ring.gamma_multiply(0.5)), StrokeKind::Outside);
}

// ---- TextInput ------------------------------------------------------------------

/// Single-line text input, as tall as the other controls, text vertically centered.
pub struct TextInput<'a> {
    text: &'a mut String,
    hint: Option<&'a str>,
    width: f32,
}

impl<'a> TextInput<'a> {
    pub fn new(text: &'a mut String) -> Self {
        Self { text, hint: None, width: 180.0 }
    }
    pub fn hint(mut self, hint: &'a str) -> Self {
        self.hint = Some(hint);
        self
    }
    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }
}

impl Widget for TextInput<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let font = egui::FontId::proportional(14.0);
        let row_h = ui.fonts_mut(|f| f.row_height(&font));
        // Split the remaining height evenly above and below so the text is centered.
        let pad_y = ((crate::theme::CONTROL_HEIGHT - row_h) / 2.0).max(0.0);
        let mut edit = egui::TextEdit::singleline(self.text)
            .font(font)
            .margin(egui::Margin { left: 12, right: 12, top: pad_y.floor() as i8, bottom: pad_y.ceil() as i8 })
            .desired_width(self.width - 24.0)
            .min_size(egui::vec2(self.width, crate::theme::CONTROL_HEIGHT));
        if let Some(h) = self.hint {
            edit = edit.hint_text(h);
        }
        ui.add(edit)
    }
}
