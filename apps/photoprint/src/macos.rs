//! macOS window tweaks that winit does not offer.
//!
//! The window's close / minimize / zoom buttons ("traffic lights") sit in a
//! title bar 28 pt tall, but our toolbar, which takes the title bar's place, is
//! taller. This moves them so they are centered on the toolbar, like the title
//! bar of a native app with a toolbar. AppKit puts them back on some layout
//! passes (resizing, leaving full screen), so it is applied every frame; it only
//! touches AppKit when a position is actually off.

// AppKit calls through objc2 need unsafe. Apart from this file, all unsafe code is in crates/print-win.
#![allow(unsafe_code)]

use objc2_app_kit::{NSView, NSWindowButton};
use objc2_foundation::{MainThreadMarker, NSPoint};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

/// Distance from the window's left edge to the close button, pt (macOS uses 7 in a
/// plain title bar and about 20 in a tall toolbar).
pub const TRAFFIC_LIGHTS_LEFT: f64 = 20.0;

/// Center the traffic lights vertically in a toolbar `bar_height` pt tall.
pub fn center_traffic_lights(window: &impl HasWindowHandle, bar_height: f64) {
    // AppKit views may only be touched on the main thread, where eframe calls us.
    if MainThreadMarker::new().is_none() {
        return;
    }
    let Ok(handle) = window.window_handle() else { return };
    let RawWindowHandle::AppKit(h) = handle.as_raw() else { return };
    // SAFETY: winit hands out the window's live NSView, and we are on the main thread.
    let view: &NSView = unsafe { h.ns_view.cast::<NSView>().as_ref() };
    let Some(window) = view.window() else { return };
    let buttons = [NSWindowButton::CloseButton, NSWindowButton::MiniaturizeButton, NSWindowButton::ZoomButton]
        .map(|b| window.standardWindowButton(b));
    let [Some(close), Some(mini), Some(zoom)] = buttons else { return };

    // The buttons live in the title bar container view (button -> NSTitlebarView ->
    // NSTitlebarContainerView). Make that container as tall as the toolbar, at the top.
    // SAFETY: plain view hierarchy getters, on the main thread.
    let Some(container) = (unsafe { close.superview() }).and_then(|v| unsafe { v.superview() }) else { return };
    let win_h = window.frame().size.height;
    let mut frame = container.frame();
    if (frame.size.height - bar_height).abs() > 0.5 || (frame.origin.y - (win_h - bar_height)).abs() > 0.5 {
        frame.size.height = bar_height;
        frame.origin.y = win_h - bar_height;
        container.setFrame(frame);
    }

    // Then lay the buttons out in a row, vertically centered in it.
    let spacing = mini.frame().origin.x - close.frame().origin.x;
    let spacing = if spacing > 0.0 { spacing } else { 20.0 };
    for (i, button) in [&close, &mini, &zoom].into_iter().enumerate() {
        let b = button.frame();
        let want = NSPoint::new(TRAFFIC_LIGHTS_LEFT + spacing * i as f64, ((bar_height - b.size.height) / 2.0).round());
        if (b.origin.x - want.x).abs() > 0.5 || (b.origin.y - want.y).abs() > 0.5 {
            button.setFrameOrigin(want);
        }
    }
}
