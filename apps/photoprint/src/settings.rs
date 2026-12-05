//! Settings remembered between app launches.

use bpp_core::{FitMode, GridLayout, Lang, PageSetup};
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
    pub theme: ThemeMode,
    /// UI language; `None` until the user picks one, which means "follow the system".
    pub lang: Option<Lang>,
}

/// Light, dark, or follow the system setting.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThemeMode {
    #[default]
    System,
    Light,
    Dark,
}

/// Language of the operating system: Vietnamese for a Vietnamese locale,
/// English for everything else (the international default).
pub fn system_lang() -> Lang {
    sys_locale::get_locale().map(|l| Lang::from_locale(&l)).unwrap_or_default()
}

impl ThemeMode {
    pub fn preference(self) -> egui::ThemePreference {
        match self {
            ThemeMode::System => egui::ThemePreference::System,
            ThemeMode::Light => egui::ThemePreference::Light,
            ThemeMode::Dark => egui::ThemePreference::Dark,
        }
    }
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
            theme: ThemeMode::System,
            lang: None,
        }
    }
}
