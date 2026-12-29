//! A frozen calendar keeps an open quiz valid when lesson content changes.
use serde::Deserialize;
use std::sync::LazyLock;
use time::{Date, macros::date};

#[derive(Clone, Debug, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Subject {
    Ai,
    Systems,
}

#[derive(Debug, Deserialize)]
struct Entry {
    subject: Subject,
    prompt: String,
    choices: [String; 3],
    correct: usize,
    reason: String,
    url: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Question {
    pub id: u16,
    pub prompt: String,
    pub choices: [String; 3],
    pub correct: usize,
    pub reason: String,
    pub url: &'static str,
}

static CALENDAR: LazyLock<Vec<Entry>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("outreach/calendar.json")).expect("checked quiz calendar")
});

pub fn question(id: u16) -> Option<Question> {
    let entry = CALENDAR.get(usize::from(id))?;
    Some(Question {
        id,
        prompt: entry.prompt.clone(),
        choices: entry.choices.clone(),
        correct: entry.correct,
        reason: entry.reason.clone(),
        url: &entry.url,
    })
}

pub fn daily(day: Date) -> Question {
    for_subject(day, None)
}

pub fn for_subject(day: Date, subject: Option<Subject>) -> Question {
    let elapsed = (day - date!(2027 - 01 - 01)).whole_days();
    let mut entries = CALENDAR.iter().enumerate().filter(|(_, entry)| {
        subject
            .as_ref()
            .is_none_or(|selected| selected == &entry.subject)
    });
    let index = elapsed.rem_euclid(entries.clone().count() as i64);
    let (id, _) = entries.nth(index as usize).expect("nonempty subject");
    question(id as u16).expect("calendar entry")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn a_leap_year_of_distinct_questions_even_across_the_wrap() {
        let mut seen = HashSet::new();
        for i in -120..246 {
            let q = daily(date!(2027 - 01 - 01) + time::Duration::days(i));
            assert!(seen.insert(q.prompt.clone()));
            assert_eq!(question(q.id), Some(q));
        }
        assert!(question(u16::MAX).is_none());
    }

    #[test]
    fn every_poll_fits_and_has_one_answer_and_a_lesson() {
        assert!(CALENDAR.len() <= usize::from(u16::MAX));
        for entry in CALENDAR.iter() {
            assert!((1..=300).contains(&entry.prompt.chars().count()));
            assert!((1..=200).contains(&entry.reason.chars().count()));
            assert!(entry.correct < entry.choices.len());
            assert_eq!(entry.choices.iter().collect::<HashSet<_>>().len(), 3);
            for choice in &entry.choices {
                assert!((1..=100).contains(&choice.chars().count()));
            }
            let slug = entry
                .url
                .strip_prefix("https://cogore.com/lessons/")
                .unwrap();
            assert!(
                !slug.is_empty() && slug.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
            );
        }
        for subject in [Subject::Ai, Subject::Systems] {
            let q = for_subject(date!(2026 - 12 - 31), Some(subject.clone()));
            assert_eq!(CALENDAR[usize::from(q.id)].subject, subject);
        }
    }
}
