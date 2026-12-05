//! "Buy" dialog: shown from the trial badge, from About, and instead of the print
//! dialog once the trial has ended. The purchase itself happens in the Store's own
//! dialog; this one explains the offer and starts it.

use crate::app::App;
use crate::license::{License, PurchaseResult, TRIAL_DAYS};
use bpp_core::{tr, trf};
use bpp_ui::widgets::muted_text;
use bpp_ui::{dialog_footer, icons, theme, Button, ButtonVariant, Dialog};
use egui::RichText;

pub fn show(app: &mut App, ctx: &egui::Context) {
    if !app.license.dialog_open {
        return;
    }
    let mut open = true;
    let title = if app.license.state == License::Expired {
        tr("Đã hết thời gian dùng thử", "Your free trial has ended")
    } else {
        tr("Mua Better PhotoPrint", "Buy Better PhotoPrint")
    };
    Dialog::new("purchase-dialog", title).width(440.0).show(ctx, &mut open, |ui| {
        let p = theme::palette(ui.ctx());
        let price = app.license.price_text().to_string();
        ui.label(trf!(
            "Mua một lần {price}, dùng trọn đời, kèm mọi bản cập nhật qua Store.",
            "Pay once, {price}, use it for life, with every update through the Store."
        ));
        ui.add_space(6.0);
        let status = app.license.state.describe();
        if !status.is_empty() {
            muted_text(ui, status);
        }
        if app.license.state == License::Expired {
            ui.add_space(4.0);
            muted_text(
                ui,
                trf!(
                    "Bạn vẫn xếp và xem ảnh được; chỉ chức năng in bị khoá sau {TRIAL_DAYS} ngày dùng thử.",
                    "You can still lay out and preview photos; only printing is locked after the {TRIAL_DAYS}-day trial."
                ),
            );
        }
        match &app.license.last_purchase {
            Some(PurchaseResult::Bought) => {
                ui.add_space(8.0);
                ui.label(RichText::new(tr("Cảm ơn bạn đã mua! Bạn có thể in ngay.", "Thanks for buying! You can print now.")).strong());
            }
            Some(PurchaseResult::Failed(e)) => {
                ui.add_space(8.0);
                ui.label(RichText::new(trf!("Chưa mua được: {e}", "The purchase did not go through: {e}")).color(p.destructive));
            }
            Some(PurchaseResult::Cancelled) | None => {}
        }
        dialog_footer(ui, |ui| {
            let bought = app.license.state == License::Full;
            if bought {
                if ui.add(Button::new(tr("Đóng", "Close"))).clicked() {
                    app.license.dialog_open = false;
                }
                return;
            }
            let label = if app.license.purchasing {
                tr("Đang mở Store…", "Opening the Store…").to_string()
            } else {
                trf!("Mua với giá {price}", "Buy for {price}")
            };
            let buy = Button::new(label).icon(icons::SHOPPING_CART);
            if ui.add_enabled(!app.license.purchasing, buy).clicked() {
                let hwnd = app.hwnd;
                app.license.buy(ui.ctx(), hwnd);
            }
            if ui.add(Button::new(tr("Để sau", "Not now")).variant(ButtonVariant::Outline)).clicked() {
                app.license.dialog_open = false;
            }
        });
    });
    if !open {
        app.license.dialog_open = false;
    }
}
