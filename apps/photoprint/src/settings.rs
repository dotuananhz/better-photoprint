//! Thiết lập được nhớ giữa các lần mở app.

use bpp_core::{FitMode, GridLayout, PageSetup};
use serde::{Deserialize, Serialize};

pub const KEY: &str = "better-photoprint/settings";

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub setup: PageSetup,
    pub default_mode: FitMode,
    pub layout: Option<GridLayout>,
    pub printer: Option<String>,
    pub high_quality: bool,
    pub color: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            setup: PageSetup::default(),
            default_mode: FitMode::Fill,
            layout: None,
            printer: None,
            high_quality: true,
            color: true,
        }
    }
}
