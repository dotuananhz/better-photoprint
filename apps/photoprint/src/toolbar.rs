//! Top toolbar: paper size, orientation, layout, margins, undo, Print.

use crate::app::{Action, App};
use bpp_core::{tr, trf, trn, GridLayout, LayoutPreset, Orientation, PaperSize};
use bpp_ui::widgets::{icon_button, layout_thumbnail, muted_text, window_controls, window_drag_area};
use bpp_ui::{icons, popover_header, theme, Button, ButtonVariant, Popover, Select, Separator, Switch, Tabs};
use egui::{Align, Layout, Rect, Ui};

/// Toolbar height (it is also the window's title bar).
pub const BAR_HEIGHT: f32 = 52.0;
/// Room for macOS's close / minimize / zoom buttons at the left of the toolbar
/// (they are centered on it by `macos.rs`), after the toolbar's own 12 px margin.
const MAC_TRAFFIC_LIGHTS: f32 = 80.0;

const MARGINS: [f32; 5] = [0.0, 3.0, 5.0, 8.0, 10.0];
const GAPS: [f32; 5] = [0.0, 2.0, 3.0, 5.0, 10.0];

pub fn show(app: &mut App, ui: &mut Ui) {
    let p = theme::palette(ui.ctx());
    egui::Panel::top("toolbar")
        .frame(
            egui::Frame::new()
                .fill(p.background)
                .inner_margin(egui::Margin { left: 12, right: 0, top: 0, bottom: 0 })
                .stroke(egui::Stroke::new(1.0, p.border)),
        )
        .exact_size(BAR_HEIGHT)
        .show(ui, |ui| {
            // The toolbar is also the title bar: empty space drags the window.
            let bar = ui.max_rect();
            window_drag_area(ui, bar);
            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let fullscreen = ui.ctx().input(|i| i.viewport().fullscreen.unwrap_or(false));
                if cfg!(target_os = "macos") && !fullscreen {
                    ui.add_space(MAC_TRAFFIC_LIGHTS);
                }
                let (logo, _) = ui.allocate_exact_size(egui::vec2(28.0, 28.0), egui::Sense::hover());
                icons::paint_logo(ui.painter(), logo);
                paper_controls(app, ui);
                ui.add(Separator::new().vertical());
                layout_button(app, ui);
                ui.add(Separator::new().vertical());
                spacing_controls(app, ui);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    if cfg!(target_os = "macos") {
                        ui.add_space(4.0);
                    } else {
                        window_controls(ui, BAR_HEIGHT);
                    }
                    ui.add_space(8.0);
                    ui.spacing_mut().item_spacing.x = 8.0;
                    let pages = app.doc.printable_pages().len();
                    let key = shortcut("P");
                    let tip = if pages > 0 {
                        trn!(pages, "In {pages} trang ({key})", "Print {pages} page ({key})", "Print {pages} pages ({key})")
                    } else {
                        trf!("In ({key})", "Print ({key})")
                    };
                    if bpp_ui::tooltip(ui.add(Button::new(tr("In", "Print")).icon(icons::PRINTER)), &tip).clicked() {
                        app.push(Action::OpenPrint);
                    }
                    ui.add_enabled_ui(app.can_redo(), |ui| {
                        if icon_button(ui, icons::REDO_2, &format!("{} ({})", tr("Làm lại", "Redo"), if cfg!(target_os = "macos") { "⇧⌘Z".into() } else { shortcut("Y") })).clicked() {
                            app.push(Action::Redo);
                        }
                    });
                    ui.add_enabled_ui(app.can_undo(), |ui| {
                        if icon_button(ui, icons::UNDO_2, &format!("{} ({})", tr("Hoàn tác", "Undo"), shortcut("Z"))).clicked() {
                            app.push(Action::Undo);
                        }
                    });
                });
            });
        });
}

fn paper_controls(app: &mut App, ui: &mut Ui) {
    label(ui, tr("Khổ giấy", "Paper"));
    let labels: Vec<String> = PaperSize::ALL.iter().map(|p| p.label()).collect();
    let refs: Vec<&str> = labels.iter().map(|s| s.as_str()).collect();
    let mut idx = PaperSize::ALL.iter().position(|p| *p == app.doc.setup.paper).unwrap_or(0);
    if ui.add(Select::new("paper", &mut idx, &refs).width(168.0)).changed() {
        app.push(Action::SetPaper(PaperSize::ALL[idx]));
    }
    let mut o = match app.doc.setup.orientation {
        Orientation::Portrait => 0,
        Orientation::Landscape => 1,
    };
    if ui.add(Tabs::new(&mut o, &[tr("Dọc", "Portrait"), tr("Ngang", "Landscape")])).changed() {
        app.push(Action::SetOrientation(if o == 0 { Orientation::Portrait } else { Orientation::Landscape }));
    }
}

fn spacing_controls(app: &mut App, ui: &mut Ui) {
    label(ui, tr("Lề", "Margin"));
    let labels: Vec<String> = MARGINS.iter().map(|m| format!("{m} mm")).collect();
    let refs: Vec<&str> = labels.iter().map(|s| s.as_str()).collect();
    let mut i = nearest(&MARGINS, app.doc.setup.margin_mm);
    if ui.add(Select::new("margin", &mut i, &refs).width(80.0)).changed() {
        app.push(Action::SetMargin(MARGINS[i]));
    }
    ui.add_space(4.0);
    // Spacing between cells only matters once the page has 2 or more cells.
    let split = app.current_layout().cells.len() > 1;
    ui.add_enabled_ui(split, |ui| {
        label(ui, tr("Khoảng cách", "Spacing"));
        let labels: Vec<String> = GAPS.iter().map(|m| format!("{m} mm")).collect();
        let refs: Vec<&str> = labels.iter().map(|s| s.as_str()).collect();
        let mut i = nearest(&GAPS, app.doc.setup.gap_mm);
        let resp = ui.add(Select::new("gap", &mut i, &refs).width(80.0));
        if resp.changed() {
            app.push(Action::SetGap(GAPS[i]));
        }
        if !split {
            resp.on_disabled_hover_text(tr(
                "Chia trang thành nhiều ô để chỉnh khoảng cách giữa các ô",
                "Split the page into several cells to set the spacing between them",
            ));
        }
    });
}

/// How a Ctrl/Cmd shortcut is written on this platform: "Ctrl+P" or "⌘P".
pub fn shortcut(key: &str) -> String {
    if cfg!(target_os = "macos") { format!("⌘{key}") } else { format!("Ctrl+{key}") }
}

/// Label in front of each picker on the toolbar.
fn label(ui: &mut Ui, text: &str) {
    let p = theme::palette(ui.ctx());
    ui.label(egui::RichText::new(text).size(14.0).color(p.muted_foreground));
}

fn nearest(list: &[f32], v: f32) -> usize {
    list.iter()
        .enumerate()
        .min_by(|a, b| (a.1 - v).abs().total_cmp(&(b.1 - v).abs()))
        .map(|(i, _)| i)
        .unwrap_or(0)
}

fn to_rects(layout: &GridLayout) -> Vec<Rect> {
    layout
        .normalized_rects(0.0)
        .iter()
        .map(|r| Rect::from_min_size(egui::pos2(r.x, r.y), egui::vec2(r.w, r.h)))
        .collect()
}

fn layout_button(app: &mut App, ui: &mut Ui) {
    let name = app.current_layout().label();
    let resp = ui.add(
        Button::new(trf!("Chia ô: {name}", "Layout: {name}"))
            .icon(icons::LAYOUT_GRID)
            .variant(ButtonVariant::Outline)
            .has_popup(false),
    );
    // Screenshot mode: open the layout panel.
    let demo_id = egui::Id::unique("demo-open-layout");
    if ui.ctx().data_mut(|d| d.remove_temp::<bool>(demo_id)).unwrap_or(false) {
        egui::Popup::open_id(ui.ctx(), egui::Popup::default_response_id(&resp));
    }
    let (w, h) = app.doc.setup.page_size_mm();
    let aspect = w / h;
    let current = app.current_layout().clone();
    Popover::new(&resp).width(436.0).show(|ui| {
        popover_header(
            ui,
            tr("Chia khổ giấy", "Page layout"),
            tr("Chọn cách chia trang thành các ô ảnh.", "Choose how to split the page into photo cells."),
        );
        ui.add_space(10.0);
        egui::Grid::new("layout-grid").spacing([8.0, 8.0]).show(ui, |ui| {
            for (i, preset) in LayoutPreset::ALL.iter().enumerate() {
                let layout = preset.layout();
                let selected = layout.cells == current.cells
                    && layout.row_weights == current.row_weights
                    && layout.col_weights == current.col_weights;
                if layout_thumbnail(ui, &to_rects(&layout), aspect, selected, &layout.label()).clicked() {
                    app.push(Action::SetLayout(layout, app.layout_ui.apply_all));
                }
                if i % 4 == 3 {
                    ui.end_row();
                }
            }
        });
        ui.add_space(10.0);
        ui.add(Separator::new());
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            muted_text(ui, tr("Tuỳ chỉnh", "Custom"));
            let lu = &mut app.layout_ui;
            ui.add(egui::DragValue::new(&mut lu.custom_rows).range(1..=8).suffix(tr(" hàng", " rows")));
            ui.label("×");
            ui.add(egui::DragValue::new(&mut lu.custom_cols).range(1..=8).suffix(tr(" cột", " columns")));
            if ui.add(Button::new(tr("Áp dụng", "Apply")).variant(ButtonVariant::Secondary)).clicked() {
                let layout = GridLayout::uniform(lu.custom_rows, lu.custom_cols);
                app.push(Action::SetLayout(layout, app.layout_ui.apply_all));
            }
        });
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.add(Switch::new(&mut app.layout_ui.apply_all));
            ui.label(tr("Áp dụng cho tất cả các trang", "Apply to all pages"));
        });
    });
}
