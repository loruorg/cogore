//! Code practice problems (`/code/{id}/`): low-level design problems with a write-up, a
//! rubric and guided-practice data. One English file for each problem:
//! `packages/content/code/{id}.json`. The schema holds the shape and the text limits;
//! [`CodeProblem::validate`] holds the rules that a schema cannot state.
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use ts_rs::TS;

/// The write-up approach is at most this many words.
pub const APPROACH_MAX_WORDS: usize = 600;
/// The rubric weights add up to 1 within this tolerance.
const WEIGHT_TOLERANCE: f64 = 1e-6;

#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema, TS,
)]
#[serde(rename_all = "lowercase")]
pub enum CodeDifficulty {
    Easy,
    Medium,
    Hard,
}

/// The rubric dimensions. A problem uses 4 to 6 of them.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema, TS,
)]
#[serde(rename_all = "lowercase")]
pub enum CodeRubricId {
    Requirements,
    Modeling,
    Extensibility,
    Correctness,
    Concurrency,
    Testing,
    Communication,
}

impl CodeRubricId {
    pub const ALL: [Self; 7] = [
        Self::Requirements,
        Self::Modeling,
        Self::Extensibility,
        Self::Correctness,
        Self::Concurrency,
        Self::Testing,
        Self::Communication,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Requirements => "requirements",
            Self::Modeling => "modeling",
            Self::Extensibility => "extensibility",
            Self::Correctness => "correctness",
            Self::Concurrency => "concurrency",
            Self::Testing => "testing",
            Self::Communication => "communication",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CodeProblem {
    /// The slug: the file name and the URL segment.
    #[schemars(
        length(min = 2, max = 48),
        regex(pattern = r"^[a-z0-9]+(-[a-z0-9]+)*$")
    )]
    pub id: String,
    #[schemars(length(min = 1, max = 60))]
    pub title: String,
    pub difficulty: CodeDifficulty,
    /// The expected time for the first stage, in minutes.
    #[schemars(range(min = 30, max = 75))]
    pub minutes: u32,
    /// Taxonomy IDs or concept page IDs that teach the same idea.
    #[schemars(length(min = 1, max = 6), extend("uniqueItems" = true))]
    #[schemars(inner(length(min = 1, max = 64)))]
    pub concepts: Vec<String>,
    /// Authored board levels that teach the same idea.
    #[schemars(length(min = 1, max = 8), extend("uniqueItems" = true))]
    #[schemars(inner(length(min = 1, max = 32)))]
    pub related_levels: Vec<String>,
    #[schemars(length(min = 1, max = 280))]
    pub brief: String,
    #[schemars(length(min = 1, max = 900))]
    pub story: String,
    #[schemars(length(min = 3, max = 12), inner(length(min = 1, max = 320)))]
    pub requirements: Vec<String>,
    #[schemars(length(min = 1, max = 8), inner(length(min = 1, max = 240)))]
    pub out_of_scope: Vec<String>,
    #[schemars(length(min = 2, max = 5))]
    pub stages: Vec<CodeStage>,
    pub writeup: CodeWriteup,
    #[schemars(length(min = 4, max = 6))]
    pub rubric: Vec<CodeRubricItem>,
    /// Seeds for the debrief questions. The grader turns 3 of them into questions about
    /// the player's own code.
    #[schemars(length(min = 4, max = 6), inner(length(min = 1, max = 240)))]
    pub debrief: Vec<String>,
    /// Three hints: area, then idea, then move.
    #[schemars(inner(length(min = 1, max = 240)))]
    pub hints: [String; 3],
    /// The offline checklist when graded practice is not available.
    #[schemars(length(min = 3, max = 12), inner(length(min = 1, max = 240)))]
    pub self_review: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
pub struct CodeStage {
    #[schemars(
        length(min = 1, max = 24),
        regex(pattern = r"^[a-z0-9]+(-[a-z0-9]+)*$")
    )]
    pub id: String,
    #[schemars(length(min = 1, max = 60))]
    pub title: String,
    #[schemars(length(min = 1, max = 480))]
    pub ask: String,
    #[schemars(length(min = 2, max = 8), inner(length(min = 1, max = 320)))]
    pub checks: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
pub struct CodeWriteup {
    #[schemars(length(min = 3, max = 14))]
    pub entities: Vec<CodeEntity>,
    /// Markdown, at most [`APPROACH_MAX_WORDS`] words.
    #[schemars(length(min = 1, max = 6000))]
    pub approach: String,
    #[schemars(length(min = 1, max = 8), inner(length(min = 1, max = 320)))]
    pub patterns: Vec<String>,
    #[schemars(length(min = 2, max = 10), inner(length(min = 1, max = 320)))]
    pub pitfalls: Vec<String>,
    #[schemars(length(min = 1, max = 8), inner(length(min = 1, max = 320)))]
    pub tradeoffs: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
pub struct CodeEntity {
    #[schemars(length(min = 1, max = 40))]
    pub name: String,
    #[schemars(length(min = 1, max = 240))]
    pub role: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
pub struct CodeRubricItem {
    pub id: CodeRubricId,
    #[schemars(length(min = 1, max = 240))]
    pub criterion: String,
    /// The share of the grade. The weights of a problem add up to 1.
    #[schemars(range(min = 0.05, max = 0.6))]
    pub weight: f64,
    pub signals: CodeRubricSignals,
}

/// What weak, solid and strong work shows for one rubric item.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
pub struct CodeRubricSignals {
    #[schemars(length(min = 1, max = 320))]
    pub weak: String,
    #[schemars(length(min = 1, max = 320))]
    pub solid: String,
    #[schemars(length(min = 1, max = 320))]
    pub strong: String,
}

fn duplicates<'a>(values: impl IntoIterator<Item = &'a str>) -> Vec<&'a str> {
    let mut seen = BTreeSet::new();
    values
        .into_iter()
        .filter(|value| !seen.insert(*value))
        .collect()
}

fn strings<'a>(value: &'a serde_json::Value, found: &mut Vec<&'a str>) {
    match value {
        serde_json::Value::String(text) => found.push(text),
        serde_json::Value::Array(items) => items.iter().for_each(|item| strings(item, found)),
        serde_json::Value::Object(map) => map.values().for_each(|item| strings(item, found)),
        _ => {}
    }
}

impl CodeProblem {
    /// Every copy string of the problem, in file order.
    pub fn texts(&self) -> Vec<String> {
        let value = serde_json::to_value(self).expect("a code problem is plain JSON");
        let mut found = vec![];
        strings(&value, &mut found);
        found.into_iter().map(str::to_owned).collect()
    }

    /// The rules that the schema cannot state. Each problem is one message.
    pub fn validate(&self) -> Vec<String> {
        let mut problems = vec![];
        let sum: f64 = self.rubric.iter().map(|item| item.weight).sum();
        if (sum - 1.0).abs() > WEIGHT_TOLERANCE {
            problems.push(format!("rubric weights add up to {sum:.3}, not 1"));
        }
        for id in duplicates(self.rubric.iter().map(|item| item.id.as_str())) {
            problems.push(format!("rubric id \"{id}\" is used more than once"));
        }
        for id in duplicates(self.stages.iter().map(|stage| stage.id.as_str())) {
            problems.push(format!("stage id \"{id}\" is used more than once"));
        }
        for name in duplicates(self.writeup.entities.iter().map(|e| e.name.as_str())) {
            problems.push(format!("entity \"{name}\" is listed more than once"));
        }
        for seed in duplicates(self.debrief.iter().map(String::as_str)) {
            problems.push(format!("debrief seed is repeated: {seed}"));
        }
        for hint in duplicates(self.hints.iter().map(String::as_str)) {
            problems.push(format!("hint is repeated: {hint}"));
        }
        let words = self.writeup.approach.split_whitespace().count();
        if words > APPROACH_MAX_WORDS {
            problems.push(format!(
                "the approach has {words} words; the limit is {APPROACH_MAX_WORDS}"
            ));
        }
        for text in self.texts() {
            if text.trim().is_empty() {
                problems.push("a text field is blank".into());
            } else if text.contains('\u{2014}') {
                problems.push(format!("em dash in: {text}"));
            }
        }
        problems
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn problem() -> CodeProblem {
        let item = |id, weight| CodeRubricItem {
            id,
            criterion: "One object owns the state.".into(),
            weight,
            signals: CodeRubricSignals {
                weak: "State is in loose maps.".into(),
                solid: "One class owns the state.".into(),
                strong: "The state moves only through checked steps.".into(),
            },
        };
        CodeProblem {
            id: "bike-dock".into(),
            title: "Bike dock".into(),
            difficulty: CodeDifficulty::Easy,
            minutes: 40,
            concepts: vec!["concurrency".into()],
            related_levels: vec!["queue-01".into()],
            brief: "Lend bikes from one dock.".into(),
            story: "A town lends bikes.".into(),
            requirements: vec!["Lend.".into(), "Return.".into(), "Count.".into()],
            out_of_scope: vec!["Payments.".into()],
            stages: vec![],
            writeup: CodeWriteup {
                entities: vec![],
                approach: "Keep one owner.".into(),
                patterns: vec!["State".into()],
                pitfalls: vec!["Two owners.".into(), "No clock.".into()],
                tradeoffs: vec!["Lock or queue.".into()],
            },
            rubric: vec![
                item(CodeRubricId::Modeling, 0.3),
                item(CodeRubricId::Correctness, 0.3),
                item(CodeRubricId::Concurrency, 0.2),
                item(CodeRubricId::Testing, 0.2),
            ],
            debrief: vec!["a".into(), "b".into(), "c".into(), "d".into()],
            hints: ["one".into(), "two".into(), "three".into()],
            self_review: vec!["x".into(), "y".into(), "z".into()],
        }
    }

    #[test]
    fn a_sound_problem_has_no_findings() {
        assert_eq!(problem().validate(), Vec::<String>::new());
    }

    #[test]
    fn weights_ids_words_and_copy_are_checked() {
        let mut bad = problem();
        bad.rubric[0].weight = 0.5;
        bad.rubric[1].id = CodeRubricId::Modeling;
        bad.writeup.approach = "word ".repeat(APPROACH_MAX_WORDS + 1);
        bad.brief = "Lend bikes \u{2014} fast.".into();
        bad.hints[2] = "one".into();
        bad.debrief[3] = " ".into();
        let found = bad.validate().join("\n");
        for part in [
            "weights add up to 1.200",
            "rubric id \"modeling\"",
            "601 words",
            "em dash",
            "hint is repeated",
            "blank",
        ] {
            assert!(found.contains(part), "{part} not in {found}");
        }
    }
}
