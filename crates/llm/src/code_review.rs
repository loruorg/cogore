//! Code practice review. A session makes at most two chat calls: debrief
//! questions after the upload, then the grade after the answers. Both calls
//! start with the same system and prefix text, so the second call can read the
//! provider prompt cache.
//!
//! Uploaded code is player text. Player text stays away from chat
//! models; code practice is an opt-in exception. The upload needs consent, the
//! local filter runs before storage, and the provider must not keep data.
use crate::{chat::TokenPrices, ledger::Slice};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[path = "code_review/bundle.rs"]
mod bundle;
#[path = "code_review/problems.rs"]
mod problems;
#[path = "code_review/prompt.rs"]
mod prompt;

pub use bundle::{Bundle, BundleError, MAX_RAW_BYTES, MAX_TOKENS, SourceFile, filter, scrub_text};
pub use problems::{Problem, problem, problems};
pub use prompt::{
    DEBRIEF_SCHEMA_NAME, DebriefReply, GRADE_SCHEMA_NAME, SYSTEM, check_feedback, debrief_schema,
    debrief_task, grade_schema, grade_task, prefix, questions, seed_questions,
};

/// The OpenRouter id of DeepSeek V4.1 Flash.
pub const MODEL: &str = "deepseek/deepseek-v4.1-flash";
/// Price ceilings in USD per million tokens. Requests send them as
/// `provider.max_price`, so no provider above them gets the call.
pub const PRICES: TokenPrices = TokenPrices {
    input: 0.09,
    output: 0.50,
};
/// Code review may spend at most 1.00 USD per UTC day.
pub const SLICE: Slice = Slice {
    name: "code_review",
    cap_micro_usd: 1_000_000,
};
pub const DEBRIEF_PURPOSE: &str = "code_review.debrief";
pub const GRADE_PURPOSE: &str = "code_review.grade";
pub const DEBRIEF_MAX_TOKENS: u32 = 400;
pub const GRADE_MAX_TOKENS: u32 = 1500;
/// Input tokens of the system text, the problem and the task text, on top of the bundle.
pub const FRAME_TOKENS: u64 = 8_000;
/// Answers: three answers of at most `MAX_ANSWER_CHARS` characters.
pub const MAX_ANSWER_CHARS: usize = 1_500;
/// Graded sessions per UTC day.
pub const GUEST_DAILY: u64 = 1;
pub const ACCOUNT_DAILY: u64 = 3;

/// The highest possible cost of one session in micro-USD: two calls at the
/// price ceilings with no cache hit, the largest bundle and full output.
pub fn session_ceiling_micro_usd() -> i64 {
    let input = (MAX_TOKENS as u64 + FRAME_TOKENS) as f64;
    let calls =
        2. * input * PRICES.input + (DEBRIEF_MAX_TOKENS + GRADE_MAX_TOKENS) as f64 * PRICES.output;
    calls as i64 + 1
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
#[schemars(rename = "CodeLevel")]
pub enum Level {
    Junior,
    Mid,
    Senior,
    Staff,
    Principal,
}
impl Level {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Junior => "junior",
            Self::Mid => "mid",
            Self::Senior => "senior",
            Self::Staff => "staff",
            Self::Principal => "principal",
        }
    }
    pub fn parse(value: &str) -> Option<Self> {
        serde_json::from_value(serde_json::Value::String(value.into())).ok()
    }
}

/// One debrief question. Ids are `q1`, `q2` and `q3`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "CodeQuestion")]
pub struct Question {
    pub id: String,
    pub question: String,
}

/// One debrief answer after the local filter.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "CodeAnswer")]
pub struct Answer {
    pub id: String,
    pub answer: String,
}

/// The result compared with the target level.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
#[schemars(rename = "CodeVerdict")]
pub enum Verdict {
    Below,
    At,
    Above,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "CodeRubricScore")]
pub struct RubricScore {
    pub id: String,
    /// 1 weak, 2 partial, 3 solid, 4 strong.
    #[schemars(range(min = 1, max = 4))]
    pub score: u8,
    pub note: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "CodeDebriefNote")]
pub struct DebriefNote {
    pub id: String,
    pub note: String,
}

/// Rubric feedback for one session. One score for each rubric item of the
/// problem and one note for each debrief question.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "CodeFeedback")]
pub struct Feedback {
    pub verdict: Verdict,
    pub summary: String,
    pub rubric: Vec<RubricScore>,
    pub strengths: Vec<String>,
    pub improvements: Vec<String>,
    pub debrief: Vec<DebriefNote>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_session_costs_less_than_one_cent_in_the_worst_case() {
        let ceiling = session_ceiling_micro_usd();
        assert!(ceiling < 10_000, "{ceiling} micro-USD");
        assert!(SLICE.cap_micro_usd / ceiling >= 100);
    }

    #[test]
    fn levels_use_the_contract_names() {
        for level in [
            Level::Junior,
            Level::Mid,
            Level::Senior,
            Level::Staff,
            Level::Principal,
        ] {
            assert_eq!(Level::parse(level.as_str()), Some(level));
            assert_eq!(
                serde_json::to_value(level).unwrap(),
                serde_json::json!(level.as_str())
            );
        }
        assert_eq!(Level::parse("lead"), None);
    }
}
