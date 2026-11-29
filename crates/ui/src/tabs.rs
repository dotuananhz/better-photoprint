//! Pick one of several items (segmented control), drawn by hand.
//!
//! Replaces shadcn-egui's `Tabs`: that one draws the selected item's shadow with a
//! CPU-rendered texture, and every time the item changes size (when switching tabs)
//! it is recomputed for several seconds, freezing the app.

use crate::theme::palette;
use egui::{vec2, Align2, CornerRadius, FontId, Rect, Response, Sense, Stroke, StrokeKind, Ui, Widget};

pub struct Tabs<'a> {
    active: &'a mut usize,
    labels: Vec<String>,
    width: Option<f32>,
}

impl<'a> Tabs<'a> {
    pub fn new(active: &'a mut usize, labels: &[impl AsRef<str>]) -> Self {
        Self { active, labels: labels.iter().map(|l| l.as_ref().to_string()).collect(), width: None }
    }

    /// Width of the whole bar; items share it equally. Defaults to fitting the text.
    pub fn width(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }
}

impl Widget for Tabs<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let p = palette(ui.ctx());
        let font = FontId::proportional(14.0);
        let pad = 3.0;
        let height = 34.0;
        let galleys: Vec<_> = self
            .labels
            .iter()
            .map(|l| ui.painter().layout_no_wrap(l.clone(), font.clone(), p.foreground))
            .collect();
        let natural: Vec<f32> = galleys.iter().map(|g| g.size().x + 24.0).collect();
        let n = galleys.len().max(1);
        let hug = natural.iter().sum::<f32>() + pad * 2.0;
        let total = self.width.map_or(hug, |w| w.max(hug).min(ui.available_width().max(hug)));
        let widths: Vec<f32> = if total > hug {
            let each = (total - pad * 2.0) / n as f32;
            natural.iter().map(|w| w.max(each)).collect()
        } else {
            natural
        };
        let (rect, mut resp) = ui.allocate_exact_size(vec2(total, height), Sense::hover());
        let painter = ui.painter_at(rect.expand(1.0));
        painter.rect_filled(rect, CornerRadius::same(8), p.muted);
        let mut x = rect.left() + pad;
        let enabled = ui.is_enabled();
        for (i, (g, w)) in galleys.into_iter().zip(widths).enumerate() {
            let r = Rect::from_min_size(egui::pos2(x, rect.top() + pad), vec2(w, height - pad * 2.0));
            x += w;
            let id = resp.id.with(("tab", i));
            let item = ui.interact(r, id, if enabled { Sense::click() } else { Sense::hover() });
            let selected = *self.active == i;
            if selected {
                painter.rect_filled(r, CornerRadius::same(6), p.background);
                painter.rect_stroke(r, CornerRadius::same(6), Stroke::new(1.0, p.border), StrokeKind::Inside);
            } else if item.hovered() {
                painter.rect_filled(r, CornerRadius::same(6), p.background.gamma_multiply(0.5));
            }
            let color = if selected || item.hovered() { p.foreground } else { p.muted_foreground };
            let color = if enabled { color } else { color.gamma_multiply(0.5) };
            painter.galley(Align2::CENTER_CENTER.anchor_size(r.center(), g.size()).min, g, color);
            if item.clicked() && !selected {
                *self.active = i;
                resp.mark_changed();
            }
            if item.hovered() && enabled {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
        }
        resp
    }
}
