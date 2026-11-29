//! Bộ UI của Better PhotoPrint, tự viết trên egui: theme (màu, cỡ chữ, font),
//! icon và các component. Mọi màn hình của app chỉ dùng những gì crate này
//! xuất ra; component đọc màu từ [`theme::palette`], không tự đặt màu riêng.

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
