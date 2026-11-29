//! Bộ UI của Better PhotoPrint.
//!
//! Mọi màn hình của app chỉ dùng những gì crate này xuất ra, không gọi
//! thẳng `shadcn_egui`. Hiện các component cơ bản lấy từ shadcn-egui; khi
//! app có bộ component riêng, chỉ cần thay phần thân của crate này, các màn
//! hình giữ nguyên.

mod tabs;
pub mod theme;
pub mod widgets;

pub use egui;
pub use tabs::Tabs;

/// Component cơ bản (hiện mượn từ shadcn-egui).
pub use shadcn_egui::components::{
    badge::{Badge, BadgeVariant},
    button::{Button, ButtonSize, ButtonVariant},
    card::{card_header, Card},
    dialog::{footer as dialog_footer, Dialog},
    label::Label,
    popover::{popover_header, Popover},
    select::Select,
    separator::Separator,
    slider::Slider,
    switch::Switch,
    tooltip::tooltip,
};

/// Icon dùng trong app (bộ Lucide).
pub mod icons {
    pub use shadcn_egui::components::icon::{paint_icon, Icon, IconView};
    pub use shadcn_egui::icons::lucide::{
        CHECK, CHEVRON_LEFT, CHEVRON_RIGHT, COLUMNS_2, EXPAND, FILE_DOWN, FOLDER_OPEN, IMAGE, IMAGE_PLUS,
        LAYOUT_GRID, MAXIMIZE, STRETCH_HORIZONTAL, ZOOM_OUT, MOVE, PLUS, PRINTER, RECTANGLE_HORIZONTAL, RECTANGLE_VERTICAL, REDO_2,
        REPLACE, ROTATE_CCW, ROTATE_CW, SCAN, SETTINGS_2, SHRINK, SPARKLES, TRASH_2, TRIANGLE_ALERT, UNDO_2,
        X, ZOOM_IN,
    };
}
