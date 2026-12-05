//! License state: the 7-day free trial and the paid ("lifetime") license.
//!
//! The Microsoft Store build sells the app as a paid app with a 7-day free trial
//! configured in Partner Center. The Store owns the license; the app only reads it
//! through `Windows.Services.Store` (see `store.rs`) to show the remaining trial
//! days, lock printing once the trial has ended, and open the Store purchase dialog.
//!
//! Other builds (macOS, development builds) are not trial builds: they report
//! [`License::NotApplicable`] and nothing is locked.
//!
//! For testing on any platform, `BPP_LICENSE=trial:<days>|expired|full` fakes a state.

use bpp_core::{tr, trf, trn};
use std::sync::mpsc::{channel, Receiver};

/// Length of the free trial set in Partner Center (shown in texts only).
pub const TRIAL_DAYS: u32 = 7;
/// Lifetime price shown in the app; the real price comes from the Store.
pub const PRICE_FALLBACK: &str = "$0.99";

#[derive(Clone, Debug, PartialEq)]
pub enum License {
    /// Still asking the Store.
    Checking,
    /// Bought: everything works.
    Full,
    /// In the free trial, with whole days left (rounded up).
    Trial { days_left: u32 },
    /// The trial has ended and the app was not bought: printing is locked.
    Expired,
    /// The Store could not be asked (e.g. offline with no cached license).
    /// Nothing is locked, so a Store hiccup never stops someone who paid.
    #[cfg_attr(not(windows), allow(dead_code))]
    Unknown(String),
    /// Not a Store build: no trial.
    NotApplicable,
}

impl License {
    /// Printing is allowed in every state except an ended trial.
    pub fn can_print(&self) -> bool {
        !matches!(self, License::Expired)
    }

    /// Show the trial badge and the Buy button.
    pub fn is_trial_or_expired(&self) -> bool {
        matches!(self, License::Trial { .. } | License::Expired)
    }

    /// Short text for the toolbar badge.
    pub fn badge(&self) -> Option<String> {
        match self {
            License::Trial { days_left } => Some(trn!(
                *days_left,
                "Dùng thử: còn {days_left} ngày",
                "Trial: {days_left} day left",
                "Trial: {days_left} days left"
            )),
            License::Expired => Some(tr("Hết hạn dùng thử · Mua", "Trial ended · Buy").to_string()),
            _ => None,
        }
    }

    /// One line for the About / license dialog.
    pub fn describe(&self) -> String {
        match self {
            License::Checking => tr("Đang kiểm tra bản quyền…", "Checking license…").into(),
            License::Full => tr("Đã mua bản quyền trọn đời. Cảm ơn bạn!", "Lifetime license. Thank you!").into(),
            License::Trial { days_left } => trn!(
                *days_left,
                "Bản dùng thử: còn {days_left} ngày. Sau đó cần mua để tiếp tục in.",
                "Free trial: {days_left} day left. After that, buy the app to keep printing.",
                "Free trial: {days_left} days left. After that, buy the app to keep printing."
            ),
            License::Expired => trf!(
                "Đã hết {TRIAL_DAYS} ngày dùng thử. Mua bản quyền trọn đời để tiếp tục in.",
                "Your {TRIAL_DAYS}-day free trial has ended. Buy a lifetime license to keep printing."
            ),
            License::Unknown(e) => trf!("Chưa kiểm tra được bản quyền: {e}", "Could not check the license: {e}"),
            License::NotApplicable => String::new(),
        }
    }
}

/// Result of a purchase attempt.
#[derive(Clone, Debug, PartialEq)]
pub enum PurchaseResult {
    Bought,
    #[cfg_attr(not(windows), allow(dead_code))]
    Cancelled,
    Failed(String),
}

enum Msg {
    License(License),
    Price(String),
    Purchase(PurchaseResult),
}

/// Talks to the Store on a background thread, so the UI never waits on it.
pub struct LicenseManager {
    pub state: License,
    /// Localized price from the Store, e.g. "$0.99" or "25.000 ₫".
    pub price: Option<String>,
    pub purchasing: bool,
    pub last_purchase: Option<PurchaseResult>,
    /// The "buy" dialog is open.
    pub dialog_open: bool,
    rx: Receiver<Msg>,
    tx: std::sync::mpsc::Sender<Msg>,
    fake: bool,
}

impl LicenseManager {
    pub fn start(ctx: &egui::Context) -> Self {
        let (tx, rx) = channel();
        let mut m = Self {
            state: License::Checking,
            price: None,
            purchasing: false,
            last_purchase: None,
            dialog_open: false,
            rx,
            tx,
            fake: false,
        };
        if let Some(fake) = fake_from_env() {
            m.state = fake;
            m.fake = true;
        } else if !backend::SUPPORTED {
            m.state = License::NotApplicable;
        } else {
            m.refresh(ctx);
        }
        m
    }

    /// Ask the Store for the license (and the price) again.
    pub fn refresh(&mut self, ctx: &egui::Context) {
        if self.fake || !backend::SUPPORTED {
            return;
        }
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        let _ = std::thread::Builder::new().name("store-license".into()).spawn(move || {
            let _ = tx.send(Msg::License(backend::license()));
            if let Some(p) = backend::price() {
                let _ = tx.send(Msg::Price(p));
            }
            ctx.request_repaint();
        });
    }

    /// Open the Store purchase dialog for the app.
    pub fn buy(&mut self, ctx: &egui::Context, hwnd: isize) {
        if self.purchasing {
            return;
        }
        self.last_purchase = None;
        if self.fake {
            self.state = License::Full;
            self.last_purchase = Some(PurchaseResult::Bought);
            return;
        }
        self.purchasing = true;
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        let _ = std::thread::Builder::new().name("store-purchase".into()).spawn(move || {
            let r = backend::purchase(hwnd);
            let _ = tx.send(Msg::Purchase(r));
            // The license changed (or not): read it again.
            let _ = tx.send(Msg::License(backend::license()));
            ctx.request_repaint();
        });
    }

    pub fn poll(&mut self) {
        while let Ok(msg) = self.rx.try_recv() {
            match msg {
                Msg::License(l) => self.state = l,
                Msg::Price(p) => self.price = Some(p),
                Msg::Purchase(r) => {
                    self.purchasing = false;
                    self.last_purchase = Some(r);
                }
            }
        }
    }

    pub fn price_text(&self) -> &str {
        self.price.as_deref().unwrap_or(PRICE_FALLBACK)
    }
}

/// `BPP_LICENSE=trial:3`, `expired`, `full`: fake a license state (testing, screenshots).
fn fake_from_env() -> Option<License> {
    parse_fake(&std::env::var("BPP_LICENSE").ok()?)
}

fn parse_fake(v: &str) -> Option<License> {
    let v = v.trim().to_ascii_lowercase();
    match v.as_str() {
        "full" => Some(License::Full),
        "expired" => Some(License::Expired),
        _ => {
            let days = v.strip_prefix("trial")?.trim_start_matches(':');
            Some(License::Trial { days_left: days.parse().unwrap_or(TRIAL_DAYS) })
        }
    }
}

#[cfg_attr(not(windows), allow(dead_code))]
/// Whole days left in a trial, rounded up (a trial with 1 hour left shows "1 day").
pub fn days_left(remaining_secs: i64) -> u32 {
    if remaining_secs <= 0 {
        0
    } else {
        ((remaining_secs + 86_399) / 86_400) as u32
    }
}

#[cfg(windows)]
mod backend {
    pub const SUPPORTED: bool = crate::about::STORE_BUILD;
    pub use crate::store::{license, price, purchase};
}

#[cfg(not(windows))]
mod backend {
    use super::{License, PurchaseResult};
    pub const SUPPORTED: bool = false;
    pub fn license() -> License {
        License::NotApplicable
    }
    pub fn price() -> Option<String> {
        None
    }
    pub fn purchase(_hwnd: isize) -> PurchaseResult {
        PurchaseResult::Failed("not a Microsoft Store build".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rounding_days() {
        assert_eq!(days_left(0), 0);
        assert_eq!(days_left(-5), 0);
        assert_eq!(days_left(3600), 1);
        assert_eq!(days_left(86_400), 1);
        assert_eq!(days_left(86_401), 2);
        assert_eq!(days_left(7 * 86_400), 7);
    }

    #[test]
    fn fake_states() {
        assert_eq!(parse_fake("full"), Some(License::Full));
        assert_eq!(parse_fake("expired"), Some(License::Expired));
        assert_eq!(parse_fake("trial:3"), Some(License::Trial { days_left: 3 }));
        assert_eq!(parse_fake("trial"), Some(License::Trial { days_left: TRIAL_DAYS }));
        assert_eq!(parse_fake("nope"), None);
    }

    #[test]
    fn only_expired_locks_printing() {
        assert!(License::Trial { days_left: 1 }.can_print());
        assert!(License::Unknown("offline".into()).can_print());
        assert!(!License::Expired.can_print());
    }
}
