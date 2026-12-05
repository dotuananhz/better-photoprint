//! UI language. The app ships in Vietnamese and English; every user-facing
//! string is written as a `tr(vi, en)` pair (or `trf!` for formatted text) at the
//! place it is shown, and picks the variant for the current language.
//!
//! The current language is process-wide, so library crates (layout names,
//! printer errors, UI kit tooltips) translate without threading it through.

use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicU8, Ordering};

/// A supported UI language.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Lang {
    #[default]
    En,
    Vi,
}

impl Lang {
    pub const ALL: [Lang; 2] = [Lang::En, Lang::Vi];

    /// Name of the language in that language, for the language picker.
    pub fn native_name(self) -> &'static str {
        match self {
            Lang::En => "English",
            Lang::Vi => "Tiếng Việt",
        }
    }

    /// Short code shown on the compact picker.
    pub fn code(self) -> &'static str {
        match self {
            Lang::En => "EN",
            Lang::Vi => "VI",
        }
    }

    /// BCP 47 tag, e.g. for the Store or the OS.
    pub fn tag(self) -> &'static str {
        match self {
            Lang::En => "en",
            Lang::Vi => "vi",
        }
    }

    /// Language for a system locale such as "vi-VN", "vi_VN.UTF-8" or "en-US".
    /// Vietnamese locales get Vietnamese; everything else gets English.
    pub fn from_locale(locale: &str) -> Lang {
        let primary = locale.split(['-', '_', '.', '@']).next().unwrap_or("").to_ascii_lowercase();
        if primary == "vi" {
            Lang::Vi
        } else {
            Lang::En
        }
    }
}

static CURRENT: AtomicU8 = AtomicU8::new(0);

/// The language the UI is shown in right now.
pub fn lang() -> Lang {
    match CURRENT.load(Ordering::Relaxed) {
        1 => Lang::Vi,
        _ => Lang::En,
    }
}

pub fn set_lang(lang: Lang) {
    CURRENT.store(
        match lang {
            Lang::En => 0,
            Lang::Vi => 1,
        },
        Ordering::Relaxed,
    );
}

/// Pick the Vietnamese or English text for the current language.
pub fn tr(vi: &'static str, en: &'static str) -> &'static str {
    match lang() {
        Lang::Vi => vi,
        Lang::En => en,
    }
}

/// `format!` with a Vietnamese and an English template:
/// `trf!("Đã thêm {n} ảnh", "Added {n} photos")`. Extra arguments are passed to both.
#[macro_export]
macro_rules! trf {
    ($vi:literal, $en:literal $(, $arg:expr)* $(,)?) => {
        match $crate::i18n::lang() {
            $crate::i18n::Lang::Vi => format!($vi $(, $arg)*),
            $crate::i18n::Lang::En => format!($en $(, $arg)*),
        }
    };
}

/// Like [`trf!`], with English singular and plural templates chosen by the count
/// `n`: `trn!(n, "{n} ảnh", "{n} photo", "{n} photos")`. Vietnamese has no plural.
#[macro_export]
macro_rules! trn {
    ($n:expr, $vi:literal, $one:literal, $many:literal $(, $arg:expr)* $(,)?) => {
        match $crate::i18n::lang() {
            $crate::i18n::Lang::Vi => format!($vi $(, $arg)*),
            $crate::i18n::Lang::En if $n == 1 => format!($one $(, $arg)*),
            $crate::i18n::Lang::En => format!($many $(, $arg)*),
        }
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn locale_mapping() {
        assert_eq!(Lang::from_locale("vi-VN"), Lang::Vi);
        assert_eq!(Lang::from_locale("vi_VN.UTF-8"), Lang::Vi);
        assert_eq!(Lang::from_locale("VI"), Lang::Vi);
        assert_eq!(Lang::from_locale("en-US"), Lang::En);
        assert_eq!(Lang::from_locale("fr-FR"), Lang::En);
        assert_eq!(Lang::from_locale(""), Lang::En);
    }
}
