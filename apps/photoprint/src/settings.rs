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

/// Light or dark. The switch only offers these two; `System` is the value of a first
/// launch (and of settings saved by older versions), turned into Light or Dark at start-up
/// by following the system setting once.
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
    /// `System` becomes the theme the system uses now (light when it is unknown).
    pub fn resolve(self, system: Option<egui::Theme>) -> ThemeMode {
        match self {
            ThemeMode::System if system == Some(egui::Theme::Dark) => ThemeMode::Dark,
            ThemeMode::System => ThemeMode::Light,
            other => other,
        }
    }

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn system_follows_the_os_once() {
        assert_eq!(ThemeMode::System.resolve(Some(egui::Theme::Dark)), ThemeMode::Dark);
        assert_eq!(ThemeMode::System.resolve(Some(egui::Theme::Light)), ThemeMode::Light);
        assert_eq!(ThemeMode::System.resolve(None), ThemeMode::Light);
        assert_eq!(ThemeMode::Dark.resolve(Some(egui::Theme::Light)), ThemeMode::Dark);
    }
}
