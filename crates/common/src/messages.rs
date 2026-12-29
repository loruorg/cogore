//! The UI message catalogs (`packages/i18n/messages`), compiled in once for every crate.
use std::{collections::BTreeMap, sync::OnceLock};

/// The product locales, in catalog order.
pub const LOCALES: [&str; 11] = [
    "en", "fr", "de", "zh", "ja", "es", "pt", "ko", "it", "ru", "tr",
];

/// The JSON text of one locale catalog.
pub fn source(locale: &str) -> Option<&'static str> {
    Some(match locale {
        "en" => include_str!("../../../packages/i18n/messages/en.json"),
        "fr" => include_str!("../../../packages/i18n/messages/fr.json"),
        "de" => include_str!("../../../packages/i18n/messages/de.json"),
        "zh" => include_str!("../../../packages/i18n/messages/zh.json"),
        "ja" => include_str!("../../../packages/i18n/messages/ja.json"),
        "es" => include_str!("../../../packages/i18n/messages/es.json"),
        "pt" => include_str!("../../../packages/i18n/messages/pt.json"),
        "ko" => include_str!("../../../packages/i18n/messages/ko.json"),
        "it" => include_str!("../../../packages/i18n/messages/it.json"),
        "ru" => include_str!("../../../packages/i18n/messages/ru.json"),
        "tr" => include_str!("../../../packages/i18n/messages/tr.json"),
        _ => return None,
    })
}

/// One locale catalog, parsed once per process. `pnpm i18n:check` keeps every key in every locale.
pub fn catalog(locale: &str) -> Option<&'static BTreeMap<String, String>> {
    static PARSED: [OnceLock<BTreeMap<String, String>>; 11] = [const { OnceLock::new() }; 11];
    let index = LOCALES.iter().position(|known| *known == locale)?;
    Some(
        PARSED[index].get_or_init(|| {
            serde_json::from_str(source(locale).unwrap_or("{}")).unwrap_or_default()
        }),
    )
}

/// The text of a key in a locale, or the English text when the locale has none.
pub fn text(locale: &str, key: &str) -> Option<&'static str> {
    catalog(locale)
        .and_then(|words| words.get(key))
        .or_else(|| catalog("en")?.get(key))
        .map(String::as_str)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_locale_has_a_catalog_and_english_fills_gaps() {
        for locale in LOCALES {
            assert!(
                catalog(locale).is_some_and(|words| !words.is_empty()),
                "{locale}"
            );
        }
        assert_eq!(text("fr", "profile.title"), Some("Profil public"));
        assert_eq!(text("xx", "profile.title"), Some("Public profile"));
        assert_eq!(text("fr", "no.such.key"), None);
    }
}
