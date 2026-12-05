//! "About" dialog: version, maintainer, license terms and license status.
//!
//! Updates come from the store the app was installed from, so the app does not
//! check for updates itself.

use crate::app::App;
use crate::license::License;
use bpp_core::{tr, trf};
use bpp_ui::widgets::muted_text;
use bpp_ui::{dialog_footer, icons, theme, Button, Dialog};
use egui::{RichText, Ui};

pub const APP_NAME: &str = "Better PhotoPrint";
pub const MAINTAINER: &str = "Do Tuan Anh";
pub const COPYRIGHT: &str = "© 2026 Kahald Team";
/// The end user license agreement, shown in the dialog.
pub const EULA: &str = include_str!("../../../LICENSE.md");
/// Built for the Microsoft Store (BPP_STORE set at build time): licensing and
/// updates go through the Store.
pub const STORE_BUILD: bool = option_env!("BPP_STORE").is_some();
/// Built for the Mac App Store (BPP_MAS set at build time): the App Store sells the
/// app and installs its updates.
pub const MAS_BUILD: bool = option_env!("BPP_MAS").is_some();

/// Version: taken from the tag when GitHub Actions builds a release (BPP_VERSION),
/// otherwise the version in Cargo.toml.
pub fn version() -> &'static str {
    option_env!("BPP_VERSION").map(|v| v.trim_start_matches('v')).unwrap_or(env!("CARGO_PKG_VERSION"))
}

#[derive(Default)]
pub struct AboutUi {
    pub open: bool,
    /// The license terms are expanded.
    show_eula: bool,
}

pub fn show(app: &mut App, ctx: &egui::Context) {
    if !app.about.open {
        return;
    }
    let mut open = true;
    Dialog::new("about-dialog", tr("Thông tin ứng dụng", "About")).width(460.0).show(ctx, &mut open, |ui| body(app, ui));
    if !open {
        app.about.open = false;
    }
}

fn body(app: &mut App, ui: &mut Ui) {
    let p = theme::palette(ui.ctx());
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(52.0, 52.0), egui::Sense::hover());
        icons::paint_logo(ui.painter(), rect);
        ui.add_space(6.0);
        ui.vertical(|ui| {
            ui.add_space(4.0);
            ui.label(RichText::new(APP_NAME).size(18.0).strong());
            muted_text(ui, trf!("Phiên bản {}", "Version {}", version()));
        });
    });
    ui.add_space(14.0);
    info_row(ui, tr("Người duy trì", "Maintainer"), MAINTAINER);
    info_row(ui, tr("Bản quyền", "Copyright"), COPYRIGHT);
    ui.horizontal(|ui| {
        ui.set_min_height(28.0);
        muted_text(ui, tr("Giấy phép", "License"));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let text = if app.about.show_eula { tr("Ẩn điều khoản", "Hide terms") } else { tr("Xem điều khoản", "View terms") };
            if ui.add(egui::Link::new(text)).clicked() {
                app.about.show_eula = !app.about.show_eula;
            }
            ui.label(tr("Phần mềm độc quyền", "Proprietary"));
        });
    });
    if app.about.show_eula {
        egui::Frame::new().fill(p.muted).corner_radius(theme::RADIUS).inner_margin(egui::Margin::same(10)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            egui::ScrollArea::vertical().max_height(220.0).show(ui, |ui| {
                ui.add(egui::Label::new(RichText::new(EULA).size(11.5).color(p.muted_foreground)).wrap());
            });
        });
    }
    ui.add_space(10.0);

    // ---- license status ----
    license_section(app, ui);
    ui.add_space(6.0);
    let updates = if STORE_BUILD {
        tr("Bản cài từ Microsoft Store tự động cập nhật qua Store.", "Updates are installed by the Microsoft Store.")
    } else if MAS_BUILD {
        tr("Bản cài từ Mac App Store tự động cập nhật qua App Store.", "Updates are installed by the Mac App Store.")
    } else {
        tr("Bản dựng thử nghiệm, không có dùng thử/mua và không tự cập nhật.", "Test build: no trial or purchase, no automatic updates.")
    };
    muted_text(ui, updates);

    dialog_footer(ui, |ui| {
        if ui.add(Button::new(tr("Đóng", "Close"))).clicked() {
            app.about.open = false;
        }
    });
}

fn license_section(app: &mut App, ui: &mut Ui) {
    let state = app.license.state.clone();
    if state == License::NotApplicable {
        return;
    }
    let p = theme::palette(ui.ctx());
    egui::Frame::new().fill(p.muted).corner_radius(theme::RADIUS).inner_margin(egui::Margin::same(12)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        let text = RichText::new(state.describe()).size(13.0);
        let text = if state == License::Expired { text.color(p.destructive) } else { text };
        ui.add(egui::Label::new(text).wrap());
        if state.is_trial_or_expired() {
            ui.add_space(8.0);
            if ui.add(Button::new(tr("Mua bản quyền", "Buy license")).icon(icons::SHOPPING_CART)).clicked() {
                app.about.open = false;
                app.license.dialog_open = true;
            }
        }
    });
}

fn info_row(ui: &mut Ui, label: &str, value: &str) {
    ui.horizontal(|ui| {
        ui.set_min_height(28.0);
        muted_text(ui, label);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(value);
        });
    });
}
