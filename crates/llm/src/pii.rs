//! Bounded local removal of contact and identifier tokens from anonymous text.
//!
//! This is not a name detector. Callers must keep profile fields local and check
//! the remaining text against known account identities before a provider call.
use crate::Error;

const MAX_BYTES: usize = 16_384;
const REMOVED: &str = "[personal data removed]";

#[derive(Debug, PartialEq, Eq)]
pub struct Scrubbed {
    pub text: String,
    pub redacted: bool,
}

pub fn scrub(text: &str) -> Result<Scrubbed, Error> {
    scrub_with(text, false)
}

/// The same filter for source code. A word that starts with `@` is a decorator
/// or annotation and stays. An address such as `name@host` is still removed.
pub fn scrub_code(text: &str) -> Result<Scrubbed, Error> {
    scrub_with(text, true)
}

fn scrub_with(text: &str, code: bool) -> Result<Scrubbed, Error> {
    if text.len() > MAX_BYTES || text.chars().any(|c| c.is_control() && !c.is_whitespace()) {
        return Err(Error::Request);
    }
    let mut ranges = Vec::<(usize, usize)>::new();
    let mut start = 0;
    for token in text.split_inclusive(char::is_whitespace) {
        let word = token.trim_end();
        let checked =
            word.trim_matches(['(', ')', '[', ']', '{', '}', ',', ';', '.', '!', '?', '"']);
        let lower = checked.to_ascii_lowercase();
        let address = if code {
            checked.char_indices().any(|(at, c)| c == '@' && at > 0)
        } else {
            checked.contains('@')
        };
        if address
            || lower.starts_with("http://")
            || lower.starts_with("https://")
            || lower.starts_with("mailto:")
            || checked.parse::<std::net::IpAddr>().is_ok()
            || uuid::Uuid::parse_str(checked).is_ok()
        {
            ranges.push((start, start + word.len()));
        }
        start += token.len();
    }
    // Count a whole phone-like group, including spaces and punctuation. Do not
    // join numbers across words. This also removes unlabelled long identifiers.
    let mut group = None;
    let mut digits = 0;
    let mut end = 0;
    for (offset, c) in text
        .char_indices()
        .chain(std::iter::once((text.len(), '\0')))
    {
        if c.is_ascii_digit() || matches!(c, '+' | '-' | '.' | '(' | ')') || c.is_whitespace() {
            if c.is_ascii_digit() {
                digits += 1;
                group.get_or_insert(offset);
                end = offset + c.len_utf8();
            }
        } else {
            if let Some(start) = group.take()
                && digits >= 7
            {
                ranges.push((start, end));
            }
            digits = 0;
        }
    }
    ranges.sort_unstable();
    let mut merged = Vec::<(usize, usize)>::new();
    for (start, end) in ranges {
        if let Some(last) = merged.last_mut()
            && start <= last.1
        {
            last.1 = last.1.max(end);
        } else {
            merged.push((start, end));
        }
    }
    let mut result = String::with_capacity(text.len());
    let mut position = 0;
    for &(start, end) in &merged {
        result.push_str(&text[position..start]);
        result.push_str(REMOVED);
        position = end;
    }
    result.push_str(&text[position..]);
    if result.len() > MAX_BYTES {
        return Err(Error::Request);
    }
    Ok(Scrubbed {
        text: result,
        redacted: !merged.is_empty(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contact_values_are_removed_without_changing_unrelated_text() {
        for value in [
            "name@example.test",
            "(name@example.test)",
            "https://example.test/private?token=abc",
            "2001:db8::1",
            "192.0.2.3",
            "09986459-4c56-432c-9137-2b0c3a7efa95",
            "+1 (415) 555-1234",
            "123456789",
        ] {
            let result = scrub(&format!("The board fails. Contact {value} for details.")).unwrap();
            assert!(result.redacted, "{value}");
            assert!(!result.text.contains(value), "{value}");
            assert!(result.text.starts_with("The board fails. Contact "));
            assert!(result.text.ends_with(" for details."));
        }
        let text = "缓存 fails after 50 requests at 12 ms. Вход не работает.";
        assert_eq!(
            scrub(text).unwrap(),
            Scrubbed {
                text: text.into(),
                redacted: false
            }
        );
    }

    #[test]
    fn code_keeps_annotations_and_removes_addresses() {
        let code = "@Override\npublic String owner() { return \"ana@example.test\"; }\n@dataclass(frozen=True)\nx = a @ b";
        let result = scrub_code(code).unwrap();
        assert!(result.redacted);
        assert!(result.text.contains("@Override"));
        assert!(result.text.contains("@dataclass(frozen=True)"));
        assert!(result.text.contains("a @ b"));
        assert!(!result.text.contains("ana@example.test"));
        assert!(scrub("@Override").unwrap().redacted);
    }

    #[test]
    fn output_is_bounded_and_unknown_names_are_not_claimed_safe() {
        assert!(scrub(&"x".repeat(MAX_BYTES + 1)).is_err());
        assert!(scrub("text\0hidden").is_err());
        assert!(scrub(&"a@b ".repeat(4000)).is_err());
        assert_eq!(
            scrub("A person named Alice").unwrap().text,
            "A person named Alice"
        );
    }
}
