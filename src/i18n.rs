use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
pub enum Language {
    #[default]
    #[serde(rename = "system")]
    System,
    #[serde(rename = "en")]
    English,
    #[serde(rename = "ja")]
    Japanese,
}

impl Language {
    pub fn next(self) -> Self {
        match self {
            Self::System => Self::Japanese,
            Self::Japanese => Self::English,
            Self::English => Self::System,
        }
    }

    pub fn label(self) -> String {
        match self {
            Self::System => rust_i18n::t!("language.system").to_string(),
            Self::English => "English".into(),
            Self::Japanese => "日本語".into(),
        }
    }

    fn resolve(self, locales: impl IntoIterator<Item = impl AsRef<str>>) -> &'static str {
        match self {
            Self::English => "en",
            Self::Japanese => "ja",
            Self::System => locales
                .into_iter()
                .find_map(|locale| {
                    let language = locale.as_ref().split(['-', '_', '.', '@']).next()?;
                    if language.eq_ignore_ascii_case("ja") {
                        Some("ja")
                    } else if language.eq_ignore_ascii_case("en") {
                        Some("en")
                    } else {
                        None
                    }
                })
                .unwrap_or("en"),
        }
    }

    pub fn apply(self) {
        rust_i18n::set_locale(self.resolve(sys_locale::get_locales()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_preferred_supported_language() {
        assert_eq!(Language::System.resolve(["fr-FR", "ja_JP.UTF-8"]), "ja");
        assert_eq!(Language::System.resolve(["en-GB", "ja"]), "en");
        assert_eq!(Language::System.resolve(["fr", "C"]), "en");
        assert_eq!(Language::Japanese.resolve(["en"]), "ja");
        assert_eq!(Language::English.resolve(["ja"]), "en");
    }
}

#[cfg(test)]
mod catalog_tests {
    use std::collections::{BTreeMap, BTreeSet};

    fn placeholders(message: &str) -> BTreeSet<&str> {
        message
            .split("%{")
            .skip(1)
            .map(|part| part.split_once('}').expect("unclosed placeholder").0)
            .collect()
    }

    #[test]
    fn catalogs_cover_all_ui_keys_with_matching_parameters() {
        let backend = crate::_rust_i18n_backend();
        let english: BTreeMap<_, _> = backend
            .messages_for_locale("en")
            .unwrap()
            .into_iter()
            .collect();
        let japanese: BTreeMap<_, _> = backend
            .messages_for_locale("ja")
            .unwrap()
            .into_iter()
            .collect();
        assert_eq!(
            english.keys().collect::<Vec<_>>(),
            japanese.keys().collect::<Vec<_>>()
        );
        for (key, message) in &english {
            assert!(!message.is_empty(), "{key}");
            assert!(!japanese[key].is_empty(), "{key}");
            assert_eq!(placeholders(message), placeholders(&japanese[key]), "{key}");
        }
        for source in [
            include_str!("i18n.rs"),
            include_str!("main.rs"),
            include_str!("ui.rs"),
            include_str!("bookshelf.rs"),
            include_str!("store.rs"),
            include_str!("thumbnails.rs"),
        ] {
            for call in source.split(concat!("rust_i18n::", "t!(")).skip(1) {
                let key = call
                    .trim_start()
                    .strip_prefix('"')
                    .unwrap()
                    .split('"')
                    .next()
                    .unwrap();
                assert!(english.contains_key(key), "missing translation for {key}");
            }
        }
    }

    #[test]
    fn translated_messages_interpolate_values() {
        assert_eq!(
            rust_i18n::t!("reader.end", locale = "en", label = "10 / 10"),
            "10 / 10 · End"
        );
        assert_eq!(
            rust_i18n::t!("reader.end", locale = "ja", label = "10 / 10"),
            "10 / 10 · 末尾"
        );
    }
}
