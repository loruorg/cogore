use crate::JobError;
use cogore_auth::email::{EmailMessage, UnsubscribeLink};
use cogore_common::notice_text::escape;
pub(super) fn letter(
    to: &str,
    locale: &str,
    site: &str,
    count: usize,
    unsubscribe: UnsubscribeLink,
) -> Result<EmailMessage, JobError> {
    let text = cogore_common::digest_text::load(locale, count).ok_or(JobError::Invalid)?;
    let settings = format!("{}/settings", site.trim_end_matches('/'));
    let stop = unsubscribe.url();
    Ok(EmailMessage {
        to: to.into(),
        subject: text.subject,
        text: format!(
            "{}\n\n{}\n{settings}\n\n{}\n{stop}\n",
            text.count, text.settings, text.stop
        ),
        html: format!(
            "<!doctype html><html lang=\"{}\"><body><p>{}</p><p><a href=\"{}\">{}</a></p><p><a href=\"{}\">{}</a></p></body></html>",
            text.tag,
            escape(&text.count),
            escape(&settings),
            escape(&text.settings),
            escape(stop),
            escape(&text.stop)
        ),
        unsubscribe: Some(unsubscribe),
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    fn link() -> UnsubscribeLink {
        let config = cogore_common::config::Config::from_values([
            ("APP_ENV".into(), "dev".into()),
            ("PUBLIC_API_URL".into(), "https://api.cogore.test".into()),
        ])
        .unwrap();
        let nonce = cogore_auth::crypto::encode(&[1; 32]);
        UnsubscribeLink::new(&config, &format!("v1.k1.{nonce}.{nonce}")).unwrap()
    }
    #[test]
    fn all_eleven_catalogs_and_three_counts_use_only_fixed_safe_copy() {
        for locale in [
            "en", "fr", "de", "es", "pt", "it", "ru", "tr", "zh", "ja", "ko",
        ] {
            for count in 1..=3 {
                let value = letter(
                    "local@example.test",
                    locale,
                    "https://cogore.test/",
                    count,
                    link(),
                )
                .unwrap();
                assert!(!value.subject.contains(['\r', '\n']));
                assert!(value.html.contains("href=\"https://cogore.test/settings\""));
                assert!(value.html.contains(&format!(
                    "lang=\"{}\"",
                    cogore_common::notice_text::tag(locale).unwrap()
                )));
                assert!(!value.html.contains("/u/"));
                assert!(!value.html.contains("/play/"));
                assert!(!value.html.contains("<img"));
                assert!(value.unsubscribe.is_some());
                assert!(value.text.contains(&count.to_string()));
            }
        }
        for count in [0, 4, usize::MAX] {
            assert!(
                letter(
                    "local@example.test",
                    "en",
                    "https://cogore.test",
                    count,
                    link()
                )
                .is_err()
            );
        }
        assert!(letter("local@example.test", "xx", "https://cogore.test", 1, link()).is_err());
    }
}
