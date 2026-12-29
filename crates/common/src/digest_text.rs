//! Fixed digest copy. Only the selected count1..3 can choose a sentence.
use std::collections::BTreeMap;
pub struct DigestText {
    pub subject: String,
    pub count: String,
    pub settings: String,
    pub stop: String,
    pub tag: &'static str,
}
pub fn load(locale: &str, count: usize) -> Option<DigestText> {
    let source = crate::messages::source(locale)?;
    let mut values: BTreeMap<String, String> = serde_json::from_str(source).ok()?;
    let mut take = |key: &str| {
        values.remove(key).filter(|value| {
            !value.is_empty() && value.len() <= 1024 && !value.contains(['\r', '\n', '{', '}'])
        })
    };
    let count = match count {
        1 => "email.digest.count1",
        2 => "email.digest.count2",
        3 => "email.digest.count3",
        _ => return None,
    };
    Some(DigestText {
        subject: take("email.digest.subject")?,
        count: take(count)?,
        settings: take("email.digest.settings")?,
        stop: take("email.digest.stop")?,
        tag: crate::notice_text::tag(locale)?,
    })
}
