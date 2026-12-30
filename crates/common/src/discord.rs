//! The Cogore server on Discord. These IDs are public and there is one server,
//! so they are constants. Only the client secret and the bot token are secrets.
use crate::outreach::Question;
use serde::Deserialize;
use serde_json::{Value, json};
use std::{collections::BTreeMap, sync::LazyLock};
use time::{Date, macros::date};

pub const API: &str = "https://discord.com/api/v10";
pub const APP: &str = "1587579787851989085";
pub const GUILD: &str = "1587573584552001548";
/// Hex Ed25519 key that signs every interaction.
pub const PUBLIC_KEY: &str = "264ad226c4e36ae4bdf742377fce7b27b73386dcd55b66de5505e3d7d3b5d310";
pub const DAILY_CHANNEL: &str = "1587582109751451714";
pub const NEWS_CHANNEL: &str = "1587582097768321034";
/// Members choose this role to get a ping with the daily question.
pub const DAILY_ROLE: &str = "1587582017971818649";

/// The role of each learning path.
const PATH_ROLES: [(&str, &str); 9] = [
    ("pretraining", "1587581955862560784"),
    ("training-infrastructure", "1587581962552615023"),
    ("inference", "1587581970131714111"),
    ("rl-engineer", "1587581977131749541"),
    ("research-engineer", "1587581984010407996"),
    ("applied-ai", "1587581989932769282"),
    ("ml-engineer", "1587650141022593045"),
    ("backend-engineer", "1587581997390237818"),
    ("senior-engineer", "1587582003866238978"),
];

pub fn role(path: &str) -> Option<&'static str> {
    PATH_ROLES.iter().find(|(id, _)| *id == path).map(|r| r.1)
}

#[derive(Debug, Deserialize)]
pub struct Page {
    pub id: String,
    pub title: String,
    pub summary: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Catalog {
    pub lessons: Vec<Page>,
    pub labs: Vec<Page>,
    /// The height that each lab reserves, in pixels, at 390 and at 720 pixels wide.
    pub lab_heights: BTreeMap<String, [u32; 2]>,
}

#[derive(Debug, Deserialize)]
pub struct Given {
    pub label: String,
    pub value: f64,
    pub unit: String,
}

#[derive(Debug, Deserialize)]
pub struct Estimate {
    pub lesson: String,
    pub prompt: String,
    pub unit: String,
    pub assumption: String,
    pub why: String,
    pub given: Vec<Given>,
    pub answer: f64,
    pub steps: Vec<String>,
}

#[derive(Deserialize)]
struct Estimates {
    days: Vec<Estimate>,
}

/// The first day in `discord/estimates.json`.
const FIRST: Date = date!(2026 - 12 - 29);

static CATALOG: LazyLock<Catalog> = LazyLock::new(|| {
    serde_json::from_str(include_str!("discord/catalog.json")).expect("generated catalog")
});
static ESTIMATES: LazyLock<Estimates> = LazyLock::new(|| {
    serde_json::from_str(include_str!("discord/estimates.json")).expect("generated estimates")
});

pub fn catalog() -> &'static Catalog {
    &CATALOG
}

/// The question that `/estimate` on the site shows on the same UTC day.
pub fn estimate(day: Date) -> Option<&'static Estimate> {
    ESTIMATES
        .days
        .get(usize::try_from((day - FIRST).whole_days()).ok()?)
}

/// Text from the site as Discord shows it, with no accidental formatting.
pub fn plain(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for letter in text.chars() {
        if "\\*_~`|>#[]<@".contains(letter) {
            out.push('\\');
        }
        out.push(letter);
    }
    out
}

pub const LETTERS: [&str; 3] = ["A", "B", "C"];

/// The prompt with its choices, one on each line.
pub fn prompt(question: &Question) -> String {
    let mut text = format!("**{}**", plain(&question.prompt));
    for (letter, choice) in LETTERS.iter().zip(&question.choices) {
        text.push_str(&format!("\n{letter}. {}", plain(choice)));
    }
    text
}

/// Three buttons. The handler gets `prefix:choice`.
pub fn choices(prefix: &str) -> Value {
    let buttons: Vec<_> = LETTERS
        .iter()
        .enumerate()
        .map(|(i, letter)| {
            json!({"type": 2, "style": 2, "label": letter, "custom_id": format!("{prefix}:{i}")})
        })
        .collect();
    json!({"type": 1, "components": buttons})
}

/// A question that each member answers in private.
pub fn question(question: &Question) -> Value {
    json!({
        "content": prompt(question),
        "components": [choices(&format!("q:{}", question.id))],
        "allowed_mentions": {"parse": []},
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn data_files_are_complete() {
        assert!(catalog().lessons.len() > 200 && catalog().labs.len() > 50);
        assert!(estimate(FIRST).is_some());
        assert!(estimate(FIRST - time::Duration::DAY).is_none());
        assert!(
            ESTIMATES
                .days
                .iter()
                .all(|e| e.answer.is_finite() && e.answer > 0.0)
        );
    }

    #[test]
    fn formatting_marks_stay_text() {
        assert_eq!(plain("2 * n_layers <@1>"), "2 \\* n\\_layers \\<\\@1\\>");
    }
}
