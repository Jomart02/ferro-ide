use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum LanguagePreference {
    #[default]
    Auto,
    Ru,
    En,
}

impl LanguagePreference {
    pub fn resolve(self) -> UiLanguage {
        match self {
            Self::Auto => detect_system_language(),
            Self::Ru => UiLanguage::Ru,
            Self::En => UiLanguage::En,
        }
    }

    pub fn label(self, ui_lang: UiLanguage) -> &'static str {
        match self {
            Self::Auto => match ui_lang {
                UiLanguage::Ru => "Авто (система)",
                UiLanguage::En => "Auto (System)",
            },
            Self::Ru => "Русский",
            Self::En => "English",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum UiLanguage {
    Ru,
    En,
}

impl UiLanguage {
    pub fn code(self) -> &'static str {
        match self {
            Self::Ru => "ru",
            Self::En => "en",
        }
    }

    /// Pick Russian or English text cleanly.
    #[inline]
    pub fn tr<'a>(self, ru: &'a str, en: &'a str) -> &'a str {
        match self {
            Self::Ru => ru,
            Self::En => en,
        }
    }
}

/// Detect OS UI language: Russian if locale starts with `ru`, otherwise English.
pub fn detect_system_language() -> UiLanguage {
    let locale = sys_locale::get_locale().unwrap_or_default();
    language_from_locale(&locale)
}

pub fn language_from_locale(locale: &str) -> UiLanguage {
    let norm = locale.trim().to_ascii_lowercase();
    if norm == "ru" || norm.starts_with("ru-") || norm.starts_with("ru_") {
        UiLanguage::Ru
    } else {
        UiLanguage::En
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_russian_and_falls_back_to_english() {
        assert_eq!(language_from_locale("ru-RU"), UiLanguage::Ru);
        assert_eq!(language_from_locale("ru_RU.UTF-8"), UiLanguage::Ru);
        assert_eq!(language_from_locale("ru"), UiLanguage::Ru);
        assert_eq!(language_from_locale("en-US"), UiLanguage::En);
        assert_eq!(language_from_locale("de-DE"), UiLanguage::En);
        assert_eq!(language_from_locale("ja-JP"), UiLanguage::En);
        assert_eq!(language_from_locale(""), UiLanguage::En);
    }
}
