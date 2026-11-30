//! Print dialog: printer, copies, quality, duplex, driver properties,
//! warnings for blurry photos and for parts that fall into the unprintable margin.

use crate::app::{Action, App};
use bpp_core::paper::fmt_mm;
use bpp_core::placement::effective_dpi;
use bpp_core::{CellRef, Orientation};
use bpp_ui::widgets::muted_text;
use bpp_ui::{dialog_footer, icons, theme, Button, ButtonVariant, Dialog, Select, Switch};
use egui::{Align, Layout, RichText, Ui};

pub fn show(app: &mut App, ctx: &egui::Context) {
    if !app.print.open {
        return;
    }
    let pages = selected_pages(app).unwrap_or_default();
    let n_pages = pages.len();
    let n_photos: usize = pages.iter().map(|&p| app.doc.pages[p].filled()).sum();
    let orient = match app.doc.setup.orientation {
        Orientation::Portrait => "dọc",
        Orientation::Landscape => "ngang",
    };
    let desc = format!("{n_pages} trang · {n_photos} ảnh · {} {orient}", app.doc.setup.paper.name());
    let mut open = app.print.open;
    Dialog::new("print-dialog", "In ảnh").description(&desc).width(540.0).show(ctx, &mut open, |ui| {
        if app.print.printing {
            printing_body(app, ui);
        } else {
            settings_body(app, ui);
        }
    });
    if !open && !app.print.printing {
        app.print.open = false;
    }
}

/// Height of the warning list before it scrolls: about three one-line warnings.
/// (Each one is ~64 px with its spacing; the extra bit shows the next one starts.)
const WARNINGS_MAX_HEIGHT: f32 = 204.0;

fn row(ui: &mut Ui, label: &str, hint: Option<&str>, add: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        ui.set_min_height(40.0);
        ui.label(label);
        if let Some(h) = hint {
            muted_text(ui, h);
        }
        ui.with_layout(Layout::right_to_left(Align::Center), add);
    });
}

fn settings_body(app: &mut App, ui: &mut Ui) {
    let ctx = ui.ctx().clone();
    // ---- printer ----
    if app.printers.is_empty() {
        let msg = if app.printers_loaded { "Không tìm thấy máy in nào trên máy" } else { "Đang tìm máy in…" };
        row(ui, "Máy in", None, |ui| {
            muted_text(ui, msg);
        });
    } else {
        let names: Vec<String> = app
            .printers
            .iter()
            .map(|p| if p.is_default { format!("{} (mặc định)", p.label) } else { p.label.clone() })
            .collect();
        let refs: Vec<&str> = names.iter().map(|s| s.as_str()).collect();
        let mut idx = app.print.printer_idx;
        row(ui, "Máy in", None, |ui| {
            if ui.add(Select::new("printer", &mut idx, &refs).width(300.0)).changed() {
                app.print.printer_idx = idx;
                app.print.settings.printer = app.printers[idx].name.clone();
                app.print.settings.driver_devmode = None;
                app.print.settings.keep_driver_paper = false;
                app.print.settings.media_type = None;
            }
        });
    }

    // ---- page range ----
    let total = app.doc.pages.len();
    row(ui, "Trang", None, |ui| {
        let current = format!("Trang này ({})", app.page + 1);
        let labels = ["Tất cả", current.as_str(), "Tuỳ chọn"];
        ui.add(bpp_ui::Tabs::new(&mut app.print.range_mode, &labels));
    });
    if app.print.range_mode == 2 {
        row(ui, "", Some(&format!("Ví dụ 1-3, 5 (có {total} trang)")), |ui| {
            let resp = ui.add(
                bpp_ui::TextInput::new(&mut app.print.range_text).hint("1-3, 5").width(180.0),
            );
            if app.print.range_text.is_empty() && !resp.has_focus() {
                app.print.range_text = format!("1-{total}");
            }
        });
    }
    let selection = selected_pages(app);
    match &selection {
        Err(e) => {
            muted_text(ui, e);
        }
        Ok(list) if list.is_empty() => {
            muted_text(ui, "Không có trang nào có ảnh trong phần đã chọn.");
        }
        _ => {}
    }

    // ---- copies ----
    row(ui, "Số bản", None, |ui| {
        let c = &mut app.print.settings.copies;
        if ui.add(Button::new("").icon(icons::PLUS).size(bpp_ui::ButtonSize::Icon).variant(ButtonVariant::Outline)).clicked() {
            *c = (*c + 1).min(99);
        }
        ui.label(RichText::new(format!("{c}")).size(15.0));
        if ui.add(Button::new("").icon(icons::MINUS).size(bpp_ui::ButtonSize::Icon).variant(ButtonVariant::Outline)).clicked() {
            *c = c.saturating_sub(1).max(1);
        }
    });

    row(ui, "Màu", None, |ui| {
        let mut mode = if app.print.settings.color { 0 } else { 1 };
        if ui.add(bpp_ui::Tabs::new(&mut mode, &["In màu", "Đen trắng"])).changed() {
            app.print.settings.color = mode == 0;
        }
    });

    row(ui, "Chất lượng cao", Some("(chậm hơn, đẹp hơn)"), |ui| {
        ui.add(Switch::new(&mut app.print.settings.high_quality));
    });

    let caps = app.print.metrics.as_ref().map(|(_, _, c)| c.clone()).unwrap_or_default();
    let duplex_hint = if caps.duplex { "(lật theo cạnh dài)" } else { "(máy in không hỗ trợ)" };
    row(ui, "In 2 mặt", Some(duplex_hint), |ui| {
        ui.add_enabled(caps.duplex, Switch::new(&mut app.print.settings.duplex));
    });
    if !caps.duplex {
        app.print.settings.duplex = false;
    }

    if bpp_print_win::HAS_DRIVER_DIALOG {
        row(ui, "Cài đặt khác", Some("(loại giấy, không viền…)"), |ui| {
            let enabled = !app.print.settings.printer.is_empty();
            let btn = Button::new("").icon(icons::SETTINGS_2).size(bpp_ui::ButtonSize::Icon).variant(ButtonVariant::Outline);
            let resp = ui.add_enabled(enabled, btn);
            if bpp_ui::tooltip(resp, "Mở thuộc tính máy in: loại giấy, in không viền và các thiết lập riêng của máy").clicked() {
                match bpp_print_win::edit_driver_settings(app.hwnd, &mut app.print.settings) {
                    Ok(true) => app.toast("Đã lưu thiết lập của máy in"),
                    Ok(false) => {}
                    Err(e) => app.print.error = Some(e.to_string()),
                }
                app.sync_print_settings(&ctx);
            }
        });
    } else {
        // macOS: no driver dialog, so the paper type and borderless printing are here.
        paper_options(app, ui, &caps);
    }

    // ---- warnings ----
    ui.add_space(6.0);
    let list = warnings(app);
    if !list.is_empty() {
        // About three warnings tall, then it scrolls, so a long list of low-DPI
        // photos cannot push the dialog off the screen.
        // Solid scrollbar (not egui's hover-only floating one) so it is obvious there is more.
        ui.style_mut().spacing.scroll = egui::style::ScrollStyle::solid();
        egui::ScrollArea::vertical()
            .id_salt("print-warnings")
            .max_height(WARNINGS_MAX_HEIGHT)
            .auto_shrink([false, true])
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded)
            .show(ui, |ui| {
                for w in &list {
                    warning(ui, &w.0, w.1.as_ref().map(|(label, _)| label.as_str()), |a| {
                        if let Some((_, act)) = &w.1 {
                            a.push(act.clone());
                        }
                    }, app);
                }
            });
    }
    if let Some(e) = app.print.error.clone() {
        ui.add_space(6.0);
        egui::Frame::new()
            .fill(theme::palette(ui.ctx()).destructive.gamma_multiply(0.10))
            .corner_radius(8)
            .inner_margin(egui::Margin::symmetric(12, 8))
            .show(ui, |ui| {
                ui.label(RichText::new(format!("Không in được: {e}")).color(theme::palette(ui.ctx()).destructive));
            });
    }

    // Buttons are laid out right to left: Print first, then Cancel.
    dialog_footer(ui, |ui| {
        let list = selection.clone().unwrap_or_default();
        let n = list.len();
        let ready = !app.print.settings.printer.is_empty() && n > 0;
        if ui.add_enabled(ready, Button::new(format!("In {n} trang")).icon(icons::PRINTER)).clicked() {
            app.print.printing = true;
            app.print.error = None;
            app.print.progress = None;
            app.worker.print(&ctx, app.print.settings.clone(), &app.doc, &list);
        }
        if ui.add(Button::new("Huỷ").variant(ButtonVariant::Outline)).clicked() {
            app.print.open = false;
        }
    });
}

/// Paper type and borderless printing, for printers without a driver dialog (macOS).
fn paper_options(app: &mut App, ui: &mut Ui, caps: &bpp_print_win::Capabilities) {
    let ctx = ui.ctx().clone();
    if !caps.media_types.is_empty() {
        let mut labels = vec!["Mặc định của máy in"];
        labels.extend(caps.media_types.iter().map(|(_, label)| label.as_str()));
        let current = app.print.settings.media_type.as_deref();
        let mut idx = current.and_then(|t| caps.media_types.iter().position(|(k, _)| k == t)).map_or(0, |i| i + 1);
        row(ui, "Loại giấy", None, |ui| {
            if ui.add(Select::new("media-type", &mut idx, &labels).width(240.0)).changed() {
                app.print.settings.media_type = idx.checked_sub(1).map(|i| caps.media_types[i].0.clone());
            }
        });
    }
    let hint = if caps.borderless { "(ảnh in sát mép giấy)" } else { "(máy in không hỗ trợ khổ này)" };
    row(ui, "In không viền", Some(hint), |ui| {
        if ui.add_enabled(caps.borderless, Switch::new(&mut app.print.settings.borderless)).changed() {
            app.sync_print_settings(&ctx);
        }
    });
    // Turn it off when the printer cannot do it (once measured for these very settings).
    let key = crate::printing::MetricsKey::of(&app.print.settings);
    let measured = app.print.metrics.as_ref().is_some_and(|(k, ..)| *k == key);
    if measured && !caps.borderless && app.print.settings.borderless {
        app.print.settings.borderless = false;
        app.sync_print_settings(&ctx);
    }
}

fn printing_body(app: &mut App, ui: &mut Ui) {
    let (page, total) = app.print.progress.unwrap_or((0, selected_pages(app).map(|l| l.len()).unwrap_or(1)));
    ui.add_space(8.0);
    ui.label(format!("Đang in trang {} / {}…", page + 1, total.max(1)));
    ui.add_space(8.0);
    ui.add(egui::ProgressBar::new((page as f32 + 0.5) / total.max(1) as f32).desired_height(6.0));
    ui.add_space(4.0);
    muted_text(ui, "Ảnh được dựng ở độ phân giải của máy in nên có thể mất vài giây mỗi trang.");
    dialog_footer(ui, |ui| {
        if ui.add(Button::new("Huỷ in").variant(ButtonVariant::Outline)).clicked() {
            app.worker.cancel.store(true, std::sync::atomic::Ordering::Relaxed);
        }
    });
}

type Warning = (String, Option<(String, Action)>);

fn warnings(app: &App) -> Vec<Warning> {
    let mut out = Vec::new();
    // Low-resolution photos.
    let pages = selected_pages(app).unwrap_or_default();
    for &page in &pages {
        for cell in 0..app.doc.pages[page].cells.len() {
            if let Some((pl, c, photo)) = app.doc.placement(CellRef { page, cell }) {
                let dpi = effective_dpi(&pl, photo.width, photo.height, c.rotation);
                if dpi < 150.0 {
                    out.push((
                        format!("Ảnh {} (trang {}) chỉ đạt {} DPI ở kích thước này, có thể bị mờ.", photo.name, page + 1, dpi.round() as i32),
                        None,
                    ));
                }
            }
        }
    }
    // Photos that fall into the printer's unprintable margin.
    if let Some(m) = app.current_metrics() {
        let cut = pages.iter().any(|&page| {
            app.doc.cell_rects(page).iter().enumerate().any(|(i, r)| {
                app.doc.pages[page].cells[i].is_some()
                    && (r.x < m.printable.x - 0.2
                        || r.y < m.printable.y - 0.2
                        || r.right() > m.printable.right() + 0.2
                        || r.bottom() > m.printable.bottom() + 0.2)
            })
        });
        if cut {
            let need = [m.printable.x, m.printable.y, m.paper_w_mm - m.printable.right(), m.paper_h_mm - m.printable.bottom()]
                .into_iter()
                .fold(0.0f32, f32::max)
                .ceil();
            // First in the list: it has a fix button and must not hide behind DPI warnings.
            out.insert(0, (
                format!(
                    "Máy in không in được sát mép (~{} mm). Phần ảnh nằm trong vùng đỏ sẽ bị mất; đặt lề {} mm để giữ trọn ảnh, hoặc bật in không viền {}.",
                    fmt_mm(need),
                    fmt_mm(need),
                    if bpp_print_win::HAS_DRIVER_DIALOG { "trong Cài đặt khác" } else { "ở trên" }
                ),
                Some((format!("Đặt lề {} mm", fmt_mm(need)), Action::SetMargin(need))),
            ));
        }
    }
    out
}

fn warning(ui: &mut Ui, text: &str, button: Option<&str>, on_click: impl FnOnce(&mut App), app: &mut App) {
    let pal = theme::palette(ui.ctx());
    egui::Frame::new()
        .fill(pal.warning_bg)
        .stroke(egui::Stroke::new(1.0, pal.warning_border))
        .corner_radius(8)
        .inner_margin(egui::Margin::symmetric(12, 8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(format!("⚠ {text}")).color(pal.warning_fg).size(12.5));
            });
            if let Some(b) = button {
                if ui.add(Button::new(b).variant(ButtonVariant::Outline)).clicked() {
                    on_click(app);
                }
            }
        });
    ui.add_space(6.0);
}

/// Pages (0-based) to print according to the dialog; empty pages are skipped.
pub fn selected_pages(app: &App) -> Result<Vec<usize>, String> {
    let printable = app.doc.printable_pages();
    let wanted = match app.print.range_mode {
        1 => vec![app.page],
        2 => crate::printing::parse_page_range(&app.print.range_text, app.doc.pages.len())?,
        _ => return Ok(printable),
    };
    Ok(wanted.into_iter().filter(|p| printable.contains(p)).collect())
}
