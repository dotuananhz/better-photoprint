//! Better PhotoPrint's UI kit, built on egui: theme (colors, text sizes, font),
//! icons and components. Every screen of the app only uses what this crate
//! exports; components take colors from [`theme::palette`], never their own.

mod button;
mod controls;
mod fonts;
pub mod icons;
mod overlays;
mod tabs;
pub mod theme;
pub mod widgets;

pub use button::{Button, ButtonSize, ButtonVariant};
pub use controls::{card_header, tooltip, Badge, BadgeVariant, Card, Separator, Slider, Switch, TextInput};
pub use egui;
pub use overlays::{dialog_footer, popover_header, Dialog, Popover, Select};
pub use tabs::Tabs;
