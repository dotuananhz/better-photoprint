//! Things that float on top: dropdown (Select), popover and dialog.

use crate::controls::{card_header, popup_frame};
use crate::icons::{paint_icon, CHECK, CHEVRON_DOWN, X};
use crate::theme::{palette, CONTROL_HEIGHT, RADIUS, RADIUS_LG};
use egui::{pos2, vec2, CornerRadius, FontId, Id, Rect, Response, Sense, Stroke, StrokeKind, Ui, Widget};

// ---- Select -------------------------------------------------------------------

/// Picks one item from a list; click to open the list.
pub struct Select<'a> {
    id_salt: &'a str,
    selected: &'a mut usize,
    options: &'a [&'a str],
    width: f32,
    display: Option<&'a str>,
}

impl<'a> Select<'a> {
    pub fn new(id_salt: &'a str, selected: &'a mut usize, options: &'a [&'a str]) -> Self {
        Self { id_salt, selected, options, width: 180.0, display: None }
    }
    /// Text on the closed button instead of the selected option (e.g. a short code
    /// for a narrow picker); the dropdown still lists the full options.
    pub fn display(mut self, text: &'a str) -> Self {
        self.display = Some(text);
        self
    }
    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }
}

impl Widget for Select<'_> {
    fn ui(self, ui: &mut Ui) -> Response {
        let p = palette(ui.ctx());
        let id = ui.make_persistent_id(self.id_salt);
        let rect = ui.allocate_space(vec2(self.width, CONTROL_HEIGHT)).1;
        let mut resp = ui.interact(rect, id, Sense::click());
        let open = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&resp));
        let enabled = ui.is_enabled();
        let fill = if resp.hovered() && enabled { p.accent } else { p.background };
        let border = if open { p.ring } else { p.input };
        let painter = ui.painter();
        painter.rect(rect, CornerRadius::same(RADIUS), fill, Stroke::new(1.0, border), StrokeKind::Inside);
        let text = self.display.or_else(|| self.options.get(*self.selected).copied()).unwrap_or("");
        let fg = if enabled { p.foreground } else { p.muted_foreground };
        let mut job = egui::text::LayoutJob::simple_singleline(text.to_string(), FontId::proportional(14.0), fg);
        job.wrap = egui::text::TextWrapping::truncate_at_width(rect.width() - 40.0);
        let galley = ui.fonts_mut(|f| f.layout_job(job));
        painter.galley(pos2(rect.left() + 12.0, rect.center().y - galley.size().y / 2.0), galley, fg);
        let chevron = Rect::from_center_size(pos2(rect.right() - 18.0, rect.center().y), vec2(14.0, 14.0));
        paint_icon(painter, chevron, &CHEVRON_DOWN, p.muted_foreground, 2.0);
        if enabled {
            resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
        }

        let mut chosen = None;
        let current = *self.selected;
        // The dropdown is wide enough for the longest item (text + room for the check), never narrower than the button.
        let longest = ui.fonts_mut(|f| {
            self.options
                .iter()
                .map(|o| f.layout_no_wrap(o.to_string(), FontId::proportional(14.0), p.foreground).size().x)
                .fold(0.0_f32, f32::max)
        });
        let popup_w = (longest + 10.0 + 40.0 + 12.0).max(rect.width());
        egui::Popup::from_toggle_button_response(&resp)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClick)
            .frame(popup_frame(ui.ctx()))
            .gap(4.0)
            .width(popup_w)
            .show(|ui| {
                ui.set_min_width(popup_w - 12.0);
                let max_h = 320.0;
                egui::ScrollArea::vertical().max_height(max_h).show(ui, |ui| {
                    for (i, opt) in self.options.iter().enumerate() {
                        if option_row(ui, opt, i == current).clicked() {
                            chosen = Some(i);
                        }
                    }
                });
            });
        if let Some(i) = chosen {
            if i != *self.selected {
                *self.selected = i;
                resp.mark_changed();
            }
        }
        resp
    }
}

/// One row of the dropdown, with a check mark on the selected item.
fn option_row(ui: &mut Ui, text: &str, selected: bool) -> Response {
    let p = palette(ui.ctx());
    let w = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 32.0), Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(rect, CornerRadius::same(6), p.accent);
    }
    let galley = ui.painter().layout_no_wrap(text.to_string(), FontId::proportional(14.0), p.foreground);
    ui.painter().galley(pos2(rect.left() + 10.0, rect.center().y - galley.size().y / 2.0), galley, p.foreground);
    if selected {
        let r = Rect::from_center_size(pos2(rect.right() - 16.0, rect.center().y), vec2(15.0, 15.0));
        paint_icon(ui.painter(), r, &CHECK, p.foreground, 2.0);
    }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

// ---- Popover ------------------------------------------------------------------

/// Floating panel attached to a button: click the button to toggle, click outside to close.
pub struct Popover<'a> {
    anchor: &'a Response,
    width: f32,
}

impl<'a> Popover<'a> {
    pub fn new(anchor: &'a Response) -> Self {
        Self { anchor, width: 320.0 }
    }
    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }
    pub fn show<R>(self, add: impl FnOnce(&mut Ui) -> R) -> Option<R> {
        let frame = popup_frame(&self.anchor.ctx).inner_margin(egui::Margin::same(16));
        egui::Popup::from_toggle_button_response(self.anchor)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .frame(frame)
            .gap(6.0)
            .width(self.width)
            .show(|ui| {
                ui.set_width(self.width - 32.0);
                add(ui)
            })
            .map(|r| r.inner)
    }
}

/// Title and description at the top of a popover.
pub fn popover_header(ui: &mut Ui, title: &str, description: &str) {
    card_header(ui, title, description);
}

// ---- Dialog -------------------------------------------------------------------

/// Centered dialog with a dimmed backdrop. Closed with the X button, Esc,
/// or a click outside; `open` then becomes `false`.
pub struct Dialog<'a> {
    id: Id,
    title: &'a str,
    description: Option<&'a str>,
    width: f32,
}

impl<'a> Dialog<'a> {
    pub fn new(id: impl std::hash::Hash + std::fmt::Debug, title: &'a str) -> Self {
        Self { id: Id::unique(id), title, description: None, width: 480.0 }
    }
    pub fn description(mut self, text: &'a str) -> Self {
        self.description = Some(text);
        self
    }
    pub fn width(mut self, width: f32) -> Self {
        self.width = width;
        self
    }
    pub fn show<R>(self, ctx: &egui::Context, open: &mut bool, add: impl FnOnce(&mut Ui) -> R) -> Option<R> {
        if !*open {
            return None;
        }
        let p = palette(ctx);
        let frame = egui::Frame::new()
            .fill(p.popover)
            .stroke(Stroke::new(1.0, p.border))
            .corner_radius(CornerRadius::same(RADIUS_LG + 2))
            .shadow(ctx.global_style().visuals.window_shadow)
            .inner_margin(egui::Margin::same(24));
        let mut close = false;
        let resp = egui::Modal::new(self.id)
            .frame(frame)
            .backdrop_color(egui::Color32::from_black_alpha(90))
            .show(ctx, |ui| {
                ui.set_width(self.width - 48.0);
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(self.title).size(17.0).strong().color(p.foreground));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let (rect, r) = ui.allocate_exact_size(vec2(28.0, 28.0), Sense::click());
                        if r.hovered() {
                            ui.painter().rect_filled(rect, CornerRadius::same(6), p.accent);
                        }
                        paint_icon(ui.painter(), rect.shrink(6.0), &X, p.muted_foreground, 2.0);
                        if r.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(bpp_core::tr("Đóng (Esc)", "Close (Esc)")).clicked() {
                            close = true;
                        }
                    });
                });
                if let Some(d) = self.description {
                    ui.label(egui::RichText::new(d).size(13.5).color(p.muted_foreground));
                }
                ui.add_space(12.0);
                add(ui)
            });
        if close || resp.should_close() {
            *open = false;
        }
        Some(resp.inner)
    }
}

/// Row of buttons at the bottom of a dialog, right-aligned. Buttons are laid out
/// right to left: add the primary button first, then Cancel.
pub fn dialog_footer(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    ui.add_space(16.0);
    // Exactly one row of buttons tall. `with_layout` would take all the remaining height
    // of the dialog (remembered from the previous frame) and center the buttons, leaving a gap.
    ui.allocate_ui_with_layout(
        vec2(ui.available_width(), 36.0),
        egui::Layout::right_to_left(egui::Align::Center),
        add,
    );
}
