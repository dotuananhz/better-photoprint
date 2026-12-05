//! Print dialog: printer, copies, quality, duplex, driver properties,
//! warnings for blurry photos and for parts that fall into the unprintable margin.

use crate::app::{Action, App};
use bpp_core::paper::fmt_mm;
use bpp_core::placement::effective_dpi;
use bpp_core::{tr, trf, trn, CellRef, Orientation};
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
        Orientation::Portrait => tr("dọc", "portrait"),
        Orientation::Landscape => tr("ngang", "landscape"),
    };
    let paper = app.doc.setup.paper.name();
    let pages_text = trn!(n_pages, "{n_pages} trang", "{n_pages} page", "{n_pages} pages");
    let photos_text = trn!(n_photos, "{n_photos} ảnh", "{n_photos} photo", "{n_photos} photos");
    let desc = format!("{pages_text} · {photos_text} · {paper} {orient}");
    let mut open = app.print.open;
    Dialog::new("print-dialog", tr("In ảnh", "Print photos")).description(&desc).width(540.0).show(ctx, &mut open, |ui| {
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
        let msg = if app.printers_loaded {
            tr("Không tìm thấy máy in nào trên máy", "No printers found on this computer")
        } else {
            tr("Đang tìm máy in…", "Looking for printers…")
        };
        row(ui, tr("Máy in", "Printer"), None, |ui| {
            muted_text(ui, msg);
        });
    } else {
        let names: Vec<String> = app
            .printers
            .iter()
            .map(|p| if p.is_default { trf!("{} (mặc định)", "{} (default)", p.label) } else { p.label.clone() })
            .collect();
        let refs: Vec<&str> = names.iter().map(|s| s.as_str()).collect();
        let mut idx = app.print.printer_idx;
        row(ui, tr("Máy in", "Printer"), None, |ui| {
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
    row(ui, tr("Trang", "Pages"), None, |ui| {
        let current = trf!("Trang này ({})", "This page ({})", app.page + 1);
        let labels = [tr("Tất cả", "All"), current.as_str(), tr("Tuỳ chọn", "Custom")];
        ui.add(bpp_ui::Tabs::new(&mut app.print.range_mode, &labels));
    });
    if app.print.range_mode == 2 {
        row(ui, "", Some(&trn!(total, "Ví dụ 1-3, 5 (có {total} trang)", "e.g. 1-3, 5 ({total} page)", "e.g. 1-3, 5 ({total} pages)")), |ui| {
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
            muted_text(ui, tr("Không có trang nào có ảnh trong phần đã chọn.", "None of the selected pages has photos."));
        }
        _ => {}
    }

    // ---- copies ----
    row(ui, tr("Số bản", "Copies"), None, |ui| {
        let c = &mut app.print.settings.copies;
        if ui.add(Button::new("").icon(icons::PLUS).size(bpp_ui::ButtonSize::Icon).variant(ButtonVariant::Outline)).clicked() {
            *c = (*c + 1).min(99);
        }
        ui.label(RichText::new(format!("{c}")).size(15.0));
        if ui.add(Button::new("").icon(icons::MINUS).size(bpp_ui::ButtonSize::Icon).variant(ButtonVariant::Outline)).clicked() {
            *c = c.saturating_sub(1).max(1);
        }
    });

    row(ui, tr("Màu", "Color"), None, |ui| {
        let mut mode = if app.print.settings.color { 0 } else { 1 };
        if ui.add(bpp_ui::Tabs::new(&mut mode, &[tr("In màu", "Color"), tr("Đen trắng", "Black & white")])).changed() {
            app.print.settings.color = mode == 0;
        }
    });

    row(ui, tr("Chất lượng cao", "High quality"), Some(tr("(chậm hơn, đẹp hơn)", "(slower, nicer)")), |ui| {
        ui.add(Switch::new(&mut app.print.settings.high_quality));
    });

    let caps = app.print.metrics.as_ref().map(|(_, _, c)| c.clone()).unwrap_or_default();
    let duplex_hint = if caps.duplex {
        tr("(lật theo cạnh dài)", "(flip on long edge)")
    } else {
        tr("(máy in không hỗ trợ)", "(not supported by the printer)")
    };
    row(ui, tr("In 2 mặt", "Two-sided"), Some(duplex_hint), |ui| {
        ui.add_enabled(caps.duplex, Switch::new(&mut app.print.settings.duplex));
    });
    if !caps.duplex {
        app.print.settings.duplex = false;
    }

    if bpp_print_win::HAS_DRIVER_DIALOG {
        row(ui, tr("Cài đặt khác", "More settings"), Some(tr("(loại giấy, không viền…)", "(paper type, borderless…)")), |ui| {
            let enabled = !app.print.settings.printer.is_empty();
            let btn = Button::new("").icon(icons::SETTINGS_2).size(bpp_ui::ButtonSize::Icon).variant(ButtonVariant::Outline);
            let resp = ui.add_enabled(enabled, btn);
            if bpp_ui::tooltip(resp, tr(
                "Mở thuộc tính máy in: loại giấy, in không viền và các thiết lập riêng của máy",
                "Open the printer properties: paper type, borderless printing and the printer's own settings",
            )).clicked() {
                match bpp_print_win::edit_driver_settings(app.hwnd, &mut app.print.settings) {
                    Ok(true) => app.toast(tr("Đã lưu thiết lập của máy in", "Printer settings saved")),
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
                ui.label(RichText::new(trf!("Không in được: {e}", "Could not print: {e}")).color(theme::palette(ui.ctx()).destructive));
            });
    }

    // Buttons are laid out right to left: Print first, then Cancel.
    dialog_footer(ui, |ui| {
        let list = selection.clone().unwrap_or_default();
        let n = list.len();
        let ready = !app.print.settings.printer.is_empty() && n > 0;
        if ui.add_enabled(ready, Button::new(trn!(n, "In {n} trang", "Print {n} page", "Print {n} pages")).icon(icons::PRINTER)).clicked() {
            app.print.printing = true;
            app.print.error = None;
            app.print.progress = None;
            app.worker.print(&ctx, app.print.settings.clone(), &app.doc, &list);
        }
        if ui.add(Button::new(tr("Huỷ", "Cancel")).variant(ButtonVariant::Outline)).clicked() {
            app.print.open = false;
        }
    });
}

/// Paper type and borderless printing, for printers without a driver dialog (macOS).
fn paper_options(app: &mut App, ui: &mut Ui, caps: &bpp_print_win::Capabilities) {
    let ctx = ui.ctx().clone();
    if !caps.media_types.is_empty() {
        let mut labels = vec![tr("Mặc định của máy in", "Printer default")];
        labels.extend(caps.media_types.iter().map(|(_, label)| label.as_str()));
        let current = app.print.settings.media_type.as_deref();
        let mut idx = current.and_then(|t| caps.media_types.iter().position(|(k, _)| k == t)).map_or(0, |i| i + 1);
        row(ui, tr("Loại giấy", "Paper type"), None, |ui| {
            if ui.add(Select::new("media-type", &mut idx, &labels).width(240.0)).changed() {
                app.print.settings.media_type = idx.checked_sub(1).map(|i| caps.media_types[i].0.clone());
            }
        });
    }
    let hint = if caps.borderless {
        tr("(ảnh in sát mép giấy)", "(prints to the paper edge)")
    } else {
        tr("(máy in không hỗ trợ khổ này)", "(not supported for this size)")
    };
    row(ui, tr("In không viền", "Borderless"), Some(hint), |ui| {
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
    ui.label(trf!("Đang in trang {} / {}…", "Printing page {} / {}…", page + 1, total.max(1)));
    ui.add_space(8.0);
    ui.add(egui::ProgressBar::new((page as f32 + 0.5) / total.max(1) as f32).desired_height(6.0));
    ui.add_space(4.0);
    muted_text(
        ui,
        tr(
            "Ảnh được dựng ở độ phân giải của máy in nên có thể mất vài giây mỗi trang.",
            "Photos are rendered at the printer's resolution, so each page can take a few seconds.",
        ),
    );
    dialog_footer(ui, |ui| {
        if ui.add(Button::new(tr("Huỷ in", "Cancel printing")).variant(ButtonVariant::Outline)).clicked() {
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
                        trf!(
                            "Ảnh {} (trang {}) chỉ đạt {} DPI ở kích thước này, có thể bị mờ.",
                            "Photo {} (page {}) is only {} DPI at this size and may look blurry.",
                            photo.name,
                            page + 1,
                            dpi.round() as i32
                        ),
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
                trf!(
                    "Máy in không in được sát mép (~{} mm). Phần ảnh nằm trong vùng đỏ sẽ bị mất; đặt lề {} mm để giữ trọn ảnh, hoặc bật in không viền {}.",
                    "The printer cannot print to the edge (~{} mm). Parts of photos in the red area will be cut off; set a {} mm margin to keep them whole, or turn on borderless printing {}.",
                    fmt_mm(need),
                    fmt_mm(need),
                    if bpp_print_win::HAS_DRIVER_DIALOG {
                        tr("trong Cài đặt khác", "in More settings")
                    } else {
                        tr("ở trên", "above")
                    }
                ),
                Some((trf!("Đặt lề {} mm", "Set {} mm margin", fmt_mm(need)), Action::SetMargin(need))),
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
