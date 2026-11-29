//! Buttons: text, icon, or both, in the UI kit's variants.

use crate::icons::{paint_icon, Icon, CHEVRON_DOWN};
use crate::theme::{palette, CONTROL_HEIGHT, RADIUS};
use egui::{vec2, Color32, CornerRadius, FontId, Rect, Response, Sense, Stroke, StrokeKind, Ui, Widget};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ButtonVariant {
    /// Primary button: solid background.
    #[default]
    Default,
    /// Thin border, plain background.
    Outline,
    /// Light gray background.
    Secondary,
    /// No background, only shown on hover.
    Ghost,
    /// Dangerous action (delete): light red background, red text.
    Destructive,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ButtonSize {
    #[default]
    Default,
    Small,
    /// Square, icon only.
    Icon,
}

pub struct Button {
    text: String,
    icon: Option<Icon>,
    variant: ButtonVariant,
    size: ButtonSize,
    has_popup: bool,
}

impl Button {
    pub fn new(text: impl Into<String>) -> Self {
        Self { text: text.into(), icon: None, variant: ButtonVariant::Default, size: ButtonSize::Default, has_popup: false }
    }
    pub fn icon(mut self, icon: Icon) -> Self {
        self.icon = Some(icon);
        self
    }
    pub fn variant(mut self, variant: ButtonVariant) -> Self {
        self.variant = variant;
        self
    }
    pub fn size(mut self, size: ButtonSize) -> Self {
        self.size = size;
        self
    }
    /// Add a down arrow, for buttons that open a popup.
    pub fn has_popup(mut self, yes: bool) -> Self {
        self.has_popup = yes;
        self
    }
}

/// Background, border and text colors of a variant, normal / hovered.
fn colors(ui: &Ui, variant: ButtonVariant, hovered: bool, pressed: bool) -> (Color32, Stroke, Color32) {
    let p = palette(ui.ctx());
    let darken = |c: Color32, k: f32| c.lerp_to_gamma(p.foreground, k);
    match variant {
        ButtonVariant::Default => {
            let bg = if pressed { p.primary.lerp_to_gamma(p.background, 0.25) } else if hovered { p.primary.lerp_to_gamma(p.background, 0.12) } else { p.primary };
            (bg, Stroke::NONE, p.primary_foreground)
        }
        ButtonVariant::Outline => {
            let bg = if pressed { darken(p.accent, 0.05) } else if hovered { p.accent } else { p.background };
            (bg, Stroke::new(1.0, p.input), p.foreground)
        }
        ButtonVariant::Secondary => {
            let bg = if pressed { darken(p.secondary, 0.10) } else if hovered { darken(p.secondary, 0.05) } else { p.secondary };
            (bg, Stroke::NONE, p.secondary_foreground)
        }
        ButtonVariant::Ghost => {
            let bg = if pressed { darken(p.accent, 0.05) } else if hovered { p.accent } else { Color32::TRANSPARENT };
            (bg, Stroke::NONE, p.foreground)
        }
        ButtonVariant::Destructive => {
            let base = p.destructive.gamma_multiply(0.12);
            let bg = if pressed { p.destructive.gamma_multiply(0.26) } else if hovered { p.destructive.gamma_multiply(0.19) } else { base };
            (bg, Stroke::NONE, p.destructive)
        }
    }
}

impl Widget for Button {
    fn ui(self, ui: &mut Ui) -> Response {
        let font = FontId::proportional(if self.size == ButtonSize::Small { 13.0 } else { 14.0 });
        let height = if self.size == ButtonSize::Small { 30.0 } else { CONTROL_HEIGHT };
        let icon_size = 16.0;
        let gap = 8.0;
        let show_text = self.size != ButtonSize::Icon && !self.text.is_empty();
        // Text color depends on the state, so it is painted later; lay it out with a placeholder color.
        let galley = show_text.then(|| ui.painter().layout_no_wrap(self.text.clone(), font.clone(), Color32::PLACEHOLDER));
        let pad_x = if self.size == ButtonSize::Small { 10.0 } else { 14.0 };
        let mut content_w = 0.0;
        if self.icon.is_some() {
            content_w += icon_size;
        }
        if let Some(g) = &galley {
            if self.icon.is_some() {
                content_w += gap;
            }
            content_w += g.size().x;
        }
        if self.has_popup {
            content_w += gap + 14.0;
        }
        let desired = if self.size == ButtonSize::Icon {
            vec2(height, height)
        } else {
            vec2((content_w + pad_x * 2.0).max(height), height)
        };
        // In a horizontally justified layout (e.g. `add_sized`), take the full width given.
        let desired = if ui.layout().horizontal_justify() { vec2(ui.available_width().max(desired.x), desired.y) } else { desired };
        let (rect, resp) = ui.allocate_exact_size(desired, Sense::click());
        if ui.is_rect_visible(rect) {
            let enabled = ui.is_enabled();
            let (bg, stroke, mut fg) = colors(ui, self.variant, resp.hovered() && enabled, resp.is_pointer_button_down_on() && enabled);
            if !enabled {
                fg = fg.gamma_multiply(0.5);
            }
            let r = CornerRadius::same(RADIUS);
            let painter = ui.painter();
            painter.rect(rect, r, if enabled { bg } else { bg.gamma_multiply(0.6) }, stroke, StrokeKind::Inside);
            if resp.has_focus() {
                painter.rect_stroke(rect.expand(2.0), CornerRadius::same(RADIUS + 2), Stroke::new(2.0, palette(ui.ctx()).ring.gamma_multiply(0.5)), StrokeKind::Inside);
            }
            let mut x = rect.center().x - content_w / 2.0;
            let cy = rect.center().y;
            if let Some(icon) = self.icon {
                let ir = Rect::from_center_size(egui::pos2(x + icon_size / 2.0, cy), vec2(icon_size, icon_size));
                paint_icon(painter, ir, &icon, fg, 2.0);
                x += icon_size + gap;
            }
            if let Some(g) = galley {
                painter.galley(egui::pos2(x, cy - g.size().y / 2.0), g.clone(), fg);
                x += g.size().x + gap;
            }
            if self.has_popup {
                let ir = Rect::from_center_size(egui::pos2(x + 7.0, cy), vec2(14.0, 14.0));
                paint_icon(painter, ir, &CHEVRON_DOWN, fg.gamma_multiply(0.7), 2.0);
            }
        }
        if ui.is_enabled() {
            resp.on_hover_cursor(egui::CursorIcon::PointingHand)
        } else {
            resp
        }
    }
}
