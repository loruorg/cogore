//! Fixed notice text and bounded, account-independent language selection.
use std::collections::BTreeMap;

pub struct NoticeText {
    pub subject: String,
    pub play: String,
    pub settings: String,
    pub stop: String,
    pub confirmation: String,
    pub tag: &'static str,
}

pub fn tag(locale: &str) -> Option<&'static str> {
    Some(match locale {
        "en" => "en",
        "fr" => "fr",
        "de" => "de",
        "es" => "es",
        "pt" => "pt-BR",
        "it" => "it",
        "ru" => "ru",
        "tr" => "tr",
        "zh" => "zh-Hans",
        "ja" => "ja",
        "ko" => "ko",
        _ => return None,
    })
}

pub fn load(locale: &str) -> Option<NoticeText> {
    let source = crate::messages::source(locale)?;
    decode(source, tag(locale)?)
}
fn decode(source: &str, tag: &'static str) -> Option<NoticeText> {
    let mut values: BTreeMap<String, String> = serde_json::from_str(source).ok()?;
    let mut take = |key| {
        values.remove(key).filter(|value| {
            !value.is_empty() && value.len() <= 1024 && !value.contains(['\r', '\n', '{', '}'])
        })
    };
    Some(NoticeText {
        subject: take("email.daily.subject")?,
        play: take("email.daily.play")?,
        settings: take("email.daily.settings")?,
        stop: take("email.dailyReminder.unsubscribe")?,
        confirmation: take("email.unsubscribe.confirm")?,
        tag,
    })
}
fn quality(value: &str) -> Option<u16> {
    let (integer, fraction) = value.split_once('.').unwrap_or((value, ""));
    if !matches!(integer, "0" | "1")
        || fraction.len() > 3
        || !fraction.bytes().all(|byte| byte.is_ascii_digit())
    {
        return None;
    }
    let fraction = if fraction.is_empty() {
        0
    } else {
        fraction.parse::<u16>().ok()? * 10u16.pow(3 - fraction.len() as u32)
    };
    match integer {
        "0" => Some(fraction),
        "1" if fraction == 0 => Some(1000),
        _ => None,
    }
}

pub fn select_language(header: Option<&str>) -> &'static str {
    let Some(header) = header.filter(|value| value.len() <= 512 && value.is_ascii()) else {
        return "en";
    };
    if header.split(',').count() > 16 {
        return "en";
    }
    let mut selected = "en";
    let mut best = 0;
    for range in header.split(',') {
        let mut fields = range.trim().split(';');
        let language = fields.next().unwrap_or("").trim();
        let mut q = 1000;
        if let Some(parameter) = fields.next() {
            let Some((name, value)) = parameter.trim().split_once('=') else {
                continue;
            };
            if !name.trim().eq_ignore_ascii_case("q") {
                continue;
            }
            let Some(value) = quality(value.trim()) else {
                continue;
            };
            q = value;
        }
        if fields.next().is_some() || q == 0 || q <= best {
            continue;
        }
        let candidate = if language == "*" {
            "en"
        } else {
            let mut pieces = language.split('-');
            let base = pieces.next().unwrap_or("");
            if base.len() != 2
                || !base.bytes().all(|byte| byte.is_ascii_alphabetic())
                || !pieces.all(|part| {
                    !part.is_empty()
                        && part.len() <= 8
                        && part.bytes().all(|byte| byte.is_ascii_alphanumeric())
                })
            {
                continue;
            }
            match base.to_ascii_lowercase().as_str() {
                "en" => "en",
                "fr" => "fr",
                "de" => "de",
                "es" => "es",
                "pt" => "pt",
                "it" => "it",
                "ru" => "ru",
                "tr" => "tr",
                "zh" => "zh",
                "ja" => "ja",
                "ko" => "ko",
                _ => continue,
            }
        };
        selected = candidate;
        best = q;
    }
    selected
}

pub fn escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fixed_catalogs_are_complete_and_never_fall_back_per_key() {
        for locale in [
            "en", "fr", "de", "es", "pt", "it", "ru", "tr", "zh", "ja", "ko",
        ] {
            let value = load(locale).unwrap();
            assert_eq!(value.tag, tag(locale).unwrap());
            assert!(!value.confirmation.is_empty());
        }
        assert!(load("en-XA").is_none());
        assert!(decode("{}", "en").is_none());
        assert_eq!(escape("<&\"'>"), "&lt;&amp;&quot;&#39;&gt;");
    }
    #[test]
    fn language_selection_uses_bounded_exact_qualities_and_stable_order() {
        for (header, expected) in [
            ("fr;q=0.123,de;q=0.124", "de"),
            ("ru;q=0.8,de;q=0.8", "ru"),
            ("fr;q=0,de;q=0.1", "de"),
            ("pt-PT", "pt"),
            ("ZH-hans-CN", "zh"),
            ("ja;q=1.001,ko;q=0.999", "ko"),
            ("ja;q=.5,ko;q=0.500", "ko"),
            ("fr;q=0.0001,ru;q=1.000", "ru"),
            ("de;q=1;q=0,fr", "fr"),
            ("en;q=0,*;q=0", "en"),
            ("zz,ja;q=0.01", "ja"),
            ("ru--RU,fr", "fr"),
            ("en-XA", "en"),
        ] {
            assert_eq!(select_language(Some(header)), expected, "{header}");
        }
        assert_eq!(select_language(None), "en");
        assert_eq!(
            select_language(Some(&format!("{}fr", "zz,".repeat(15)))),
            "fr"
        );
        assert_eq!(
            select_language(Some(&format!("{}fr", "zz,".repeat(16)))),
            "en"
        );
        assert_eq!(select_language(Some(&"fr,".repeat(17))), "en");
        assert_eq!(
            select_language(Some(&format!("fr{}", " ".repeat(511)))),
            "en"
        );
        assert_eq!(
            select_language(Some(&format!("fr{}", " ".repeat(510)))),
            "fr"
        );
        assert_eq!(select_language(Some("é,fr")), "en");
    }
}
