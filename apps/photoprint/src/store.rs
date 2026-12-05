//! Microsoft Store license and purchase, through `Windows.Services.Store`.
//!
//! Only meaningful in the MSIX package installed from the Store: an unpackaged
//! build has no Store identity and every call fails (reported as `Unknown`).
//! All calls block, so they run on background threads (see `license.rs`).

// IInitializeWithWindow::Initialize is an unsafe COM call.
#![allow(unsafe_code)]

use crate::license::{days_left, License, PurchaseResult};
use windows::core::{Interface, HSTRING};
use windows::Services::Store::{StoreContext, StorePurchaseStatus};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};
use windows::Win32::UI::Shell::IInitializeWithWindow;

/// The app's Store ID in Partner Center.
pub const STORE_ID: &str = "9MZ8HJS1WCHK";

fn context() -> windows::core::Result<StoreContext> {
    // Each background thread joins the multithreaded apartment once; extra calls are harmless.
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    StoreContext::GetDefault()
}

pub fn license() -> License {
    match read_license() {
        Ok(l) => l,
        Err(e) => {
            log::warn!("Store license: {e}");
            License::Unknown(e.message().to_string())
        }
    }
}

fn read_license() -> windows::core::Result<License> {
    let lic = context()?.GetAppLicenseAsync()?.join()?;
    let active = lic.IsActive()?;
    let trial = lic.IsTrial()?;
    log::info!("Store license: active={active} trial={trial}");
    Ok(match (active, trial) {
        (true, false) => License::Full,
        (true, true) => {
            // TimeSpan is in 100 ns ticks.
            let secs = lic.TrialTimeRemaining()?.Duration / 10_000_000;
            match days_left(secs) {
                0 => License::Expired,
                d => License::Trial { days_left: d },
            }
        }
        // A trial that ran out, or no license at all.
        (false, _) => License::Expired,
    })
}

/// The app's price in the user's market and currency, e.g. "$0.99".
pub fn price() -> Option<String> {
    let r = (|| -> windows::core::Result<String> {
        let res = context()?.GetStoreProductForCurrentAppAsync()?.join()?;
        Ok(res.Product()?.Price()?.FormattedPrice()?.to_string())
    })();
    r.inspect_err(|e| log::warn!("Store price: {e}")).ok().filter(|p| !p.is_empty())
}

/// Show the Store purchase dialog for the app, owned by our window.
pub fn purchase(hwnd: isize) -> PurchaseResult {
    let r = (|| -> windows::core::Result<StorePurchaseStatus> {
        let ctx = context()?;
        // A desktop (Win32) app must tell the Store which window owns its dialog.
        if hwnd != 0 {
            let init: IInitializeWithWindow = ctx.cast()?;
            unsafe { init.Initialize(HWND(hwnd as *mut _))? };
        }
        ctx.RequestPurchaseAsync(&HSTRING::from(STORE_ID))?.join()?.Status()
    })();
    match r {
        Ok(StorePurchaseStatus::Succeeded) | Ok(StorePurchaseStatus::AlreadyPurchased) => PurchaseResult::Bought,
        Ok(StorePurchaseStatus::NotPurchased) => PurchaseResult::Cancelled,
        Ok(StorePurchaseStatus::NetworkError) => PurchaseResult::Failed("network error".into()),
        Ok(StorePurchaseStatus::ServerError) => PurchaseResult::Failed("Store server error".into()),
        Ok(other) => PurchaseResult::Failed(format!("status {}", other.0)),
        Err(e) => {
            log::warn!("Store purchase: {e}");
            PurchaseResult::Failed(e.message().to_string())
        }
    }
}
