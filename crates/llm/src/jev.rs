use crate::{Error, Transport};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;
mod expand;
pub use expand::{ConceptCandidate, ExpandedTask, TopicCandidate, expand, expand_feedback};
mod policy;
pub use policy::*;

pub type Questions = BTreeMap<String, Question>;
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase", deny_unknown_fields)]
pub enum Question {
    Noul {
        instructions: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        criteria: Option<NoulCriteria>,
    },
    Choice {
        instructions: String,
        criteria: BTreeMap<String, String>,
    },
    Score {
        instructions: String,
        criteria: Vec<String>,
    },
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NoulCriteria {
    #[serde(rename = "true")]
    pub yes: String,
    #[serde(rename = "false")]
    pub no: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Answer {
    Noul {
        noul: f64,
    },
    Choice {
        choice: String,
        probabilities: BTreeMap<String, f64>,
        confidence: Option<f64>,
    },
    Score {
        score: f64,
        legend: BTreeMap<String, String>,
        probabilities: BTreeMap<String, f64>,
        confidence: Option<f64>,
    },
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Decisions {
    pub answers: BTreeMap<String, Answer>,
}
impl Decisions {
    pub fn needs_review(&self) -> bool {
        self.answers.values().any(|answer| {
            matches!(
                answer,
                Answer::Choice {
                    confidence: None,
                    ..
                } | Answer::Score {
                    confidence: None,
                    ..
                }
            )
        })
    }
    pub fn noul(&self, key: &str) -> Option<f64> {
        match self.answers.get(key)? {
            Answer::Noul { noul } => Some(*noul),
            _ => None,
        }
    }
    pub fn score(&self, key: &str) -> Option<(f64, Option<f64>)> {
        match self.answers.get(key)? {
            Answer::Score {
                score, confidence, ..
            } => Some((*score, *confidence)),
            _ => None,
        }
    }
    pub fn choice(&self, key: &str) -> Option<(&str, Option<f64>)> {
        match self.answers.get(key)? {
            Answer::Choice {
                choice, confidence, ..
            } => Some((choice, *confidence)),
            _ => None,
        }
    }
}
#[derive(Clone)]
pub struct JevClient {
    transport: Transport,
    url: reqwest::Url,
    model: String,
    input_price: f64,
}
impl JevClient {
    /// The price is USD per million input tokens. Jev does not charge output tokens.
    pub fn new(
        transport: Transport,
        url: &str,
        model: String,
        input_price: f64,
    ) -> Result<Self, Error> {
        if model.is_empty()
            || model.len() > 200
            || !input_price.is_finite()
            || !(0.0..=1000.).contains(&input_price)
        {
            return Err(Error::Config);
        }
        let url = transport.jev_endpoint(url)?;
        Ok(Self {
            transport,
            url,
            model,
            input_price,
        })
    }
    pub async fn decide(&self, state: Value, questions: Questions) -> Result<Decisions, Error> {
        self.decide_for("jev", state, questions).await
    }
    pub async fn decide_for(
        &self,
        purpose: &str,
        state: Value,
        questions: Questions,
    ) -> Result<Decisions, Error> {
        validate_questions(&questions)?;
        if !(state.is_string() || state.is_object() || state.is_array()) {
            return Err(Error::Request);
        }
        let body = request_body(&self.url, &self.model, state, &questions);
        let bound = serde_json::to_vec(&body).map_err(|_| Error::Request)?.len() + 4096;
        let reserve = (bound as f64 * self.input_price).ceil().max(1.) as i64;
        self.transport
            .post(
                &self.url,
                purpose,
                &self.model,
                reserve,
                crate::ledger::CallTag::default(),
                crate::chat::TokenPrices {
                    input: self.input_price,
                    output: 0.,
                },
                body,
                |value| {
                    let result: Decisions =
                        serde_json::from_value(value).map_err(|_| Error::Response)?;
                    validate_answers(&questions, &result)?;
                    Ok(result)
                },
            )
            .await
    }
}
/// The OpenRouter host gets provider routing that allows only providers with
/// zero data retention and no data collection. A self-hosted Jev server gets
/// the plain body.
fn request_body(url: &reqwest::Url, model: &str, state: Value, questions: &Questions) -> Value {
    let mut body = json!({"model":model,"state":state,"questions":questions});
    if url.host_str() == Some("openrouter.ai") {
        body["provider"] = json!({"data_collection":"deny","zdr":true});
    }
    body
}
pub fn validate_questions(questions: &Questions) -> Result<(), Error> {
    if questions.is_empty() || questions.len() > 128 {
        return Err(Error::Request);
    }
    for (key, question) in questions {
        if key.is_empty()
            || key.len() > 128
            || !key
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
        {
            return Err(Error::Request);
        }
        let instructions = match question {
            Question::Noul {
                instructions,
                criteria,
            } => {
                if criteria
                    .as_ref()
                    .is_some_and(|v| !text(&v.yes) || !text(&v.no))
                {
                    return Err(Error::Request);
                }
                instructions
            }
            Question::Choice {
                instructions,
                criteria,
            } => {
                if !(2..=128).contains(&criteria.len())
                    || criteria
                        .iter()
                        .any(|(k, v)| !text(k) || !text(v) || k.contains(['<', '>']))
                {
                    return Err(Error::Request);
                }
                instructions
            }
            Question::Score {
                instructions,
                criteria,
            } => {
                if !(2..=128).contains(&criteria.len()) || criteria.iter().any(|v| !text(v)) {
                    return Err(Error::Request);
                }
                instructions
            }
        };
        if !text(instructions) {
            return Err(Error::Request);
        }
    }
    Ok(())
}
fn text(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 4096
        && !["<conceptId>", "<concept name>", "<one-line definition>"]
            .iter()
            .any(|template| value.contains(template))
}
fn probability(value: f64) -> bool {
    value.is_finite() && (0.0..=1.0).contains(&value)
}
fn distribution(values: &BTreeMap<String, f64>) -> bool {
    values.values().all(|v| probability(*v)) && (values.values().sum::<f64>() - 1.).abs() <= 0.02
}
fn validate_answers(questions: &Questions, result: &Decisions) -> Result<(), Error> {
    if questions.len() != result.answers.len() {
        return Err(Error::Response);
    }
    for (key, question) in questions {
        let valid = match (question, result.answers.get(key)) {
            (Question::Noul { .. }, Some(Answer::Noul { noul })) => probability(*noul),
            (
                Question::Choice { criteria, .. },
                Some(Answer::Choice {
                    choice,
                    probabilities,
                    confidence,
                }),
            ) => {
                criteria.contains_key(choice)
                    && criteria.keys().eq(probabilities.keys())
                    && distribution(probabilities)
                    && confidence.is_none_or(probability)
            }
            (
                Question::Score { criteria, .. },
                Some(Answer::Score {
                    score,
                    legend,
                    probabilities,
                    confidence,
                }),
            ) => {
                let expected: BTreeMap<String, String> = criteria
                    .iter()
                    .enumerate()
                    .map(|(i, v)| (i.to_string(), v.clone()))
                    .collect();
                score.is_finite()
                    && (0.0..=(criteria.len() - 1) as f64).contains(score)
                    && legend == &expected
                    && expected.keys().eq(probabilities.keys())
                    && distribution(probabilities)
                    && confidence.is_none_or(probability)
            }
            _ => false,
        };
        if !valid {
            return Err(Error::Response);
        }
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Gate {
    Pass,
    Reject,
    Review,
}
#[derive(Deserialize)]
pub struct Task {
    pub questions: Questions,
    pub policy: Value,
}
pub const TASK_NAMES: [&str; 20] = [
    "daily_quality",
    "daily_duplicate",
    "level_concepts",
    "level_difficulty",
    "handle_moderation",
    "room_name_moderation",
    "chat_moderation",
    "user_level_review",
    "failed_run_concept",
    "explanation_grade",
    "hint_leak",
    "translation_qa",
    "feedback_triage",
    "design_style",
    "design_decisions",
    "share_text_moderation",
    "report_triage",
    "authored_level_qa",
    "duel_fit",
    "challenge_stage_fit",
];
pub fn task(name: &str) -> Result<Task, Error> {
    macro_rules! file {
        ($name:literal) => {
            include_str!(concat!("jev_tasks/", $name, ".json"))
        };
    }
    let source = match name {
        "daily_quality" => file!("daily_quality"),
        "daily_duplicate" => file!("daily_duplicate"),
        "level_concepts" => file!("level_concepts"),
        "level_difficulty" => file!("level_difficulty"),
        "handle_moderation" => file!("handle_moderation"),
        "room_name_moderation" => file!("room_name_moderation"),
        "chat_moderation" => file!("chat_moderation"),
        "user_level_review" => file!("user_level_review"),
        "failed_run_concept" => file!("failed_run_concept"),
        "explanation_grade" => file!("explanation_grade"),
        "hint_leak" => file!("hint_leak"),
        "translation_qa" => file!("translation_qa"),
        "feedback_triage" => file!("feedback_triage"),
        "design_style" => file!("design_style"),
        "design_decisions" => file!("design_decisions"),
        "share_text_moderation" => file!("share_text_moderation"),
        "report_triage" => file!("report_triage"),
        "authored_level_qa" => file!("authored_level_qa"),
        "duel_fit" => file!("duel_fit"),
        "challenge_stage_fit" => file!("challenge_stage_fit"),
        _ => return Err(Error::Request),
    };
    serde_json::from_str(source).map_err(|_| Error::Config)
}
pub fn gate(name: &str, result: &Decisions) -> Gate {
    let Ok(task) = task(name) else {
        return Gate::Review;
    };
    if validate_answers(&task.questions, result).is_err()
        || (name != "daily_duplicate" && result.needs_review())
    {
        return Gate::Review;
    }
    match name {
        "daily_quality" | "translation_qa" => {
            let Some(min) = task.policy["minimum"].as_object() else {
                return Gate::Review;
            };
            for (key, limit) in min {
                let value = result.noul(key).or_else(|| result.score(key).map(|v| v.0));
                if value.zip(limit.as_f64()).is_none_or(|(v, l)| v < l) {
                    return Gate::Reject;
                }
            }
            Gate::Pass
        }
        "daily_duplicate" => {
            let Some(Answer::Choice {
                choice,
                confidence,
                probabilities,
            }) = result.answers.get("similarity")
            else {
                return Gate::Review;
            };
            let (Some(confidence_min), Some(probability_min), Some(reject)) = (
                task.policy["minimumConfidence"].as_f64(),
                task.policy["minimumSameProbability"].as_f64(),
                task.policy["rejectChoice"].as_str(),
            ) else {
                return Gate::Review;
            };
            let duplicate = if confidence.is_some_and(|c| c >= confidence_min) {
                choice == reject
            } else {
                probabilities
                    .get(reject)
                    .is_none_or(|p| *p >= probability_min)
            };
            if duplicate { Gate::Reject } else { Gate::Pass }
        }
        "hint_leak" => assess_hint(result)
            .map(|value| value.gate)
            .unwrap_or(Gate::Review),
        "share_text_moderation" => assess_share(result)
            .map(|value| value.gate)
            .unwrap_or(Gate::Review),
        "duel_fit" => assess_fit(result)
            .map(|value| value.gate)
            .unwrap_or(Gate::Review),
        "handle_moderation" | "room_name_moderation" => {
            let worst = result
                .answers
                .keys()
                .filter_map(|key| result.noul(key))
                .fold(0.0, f64::max);
            if worst >= 0.8 {
                Gate::Reject
            } else if worst >= 0.5 {
                Gate::Review
            } else {
                Gate::Pass
            }
        }
        "chat_moderation" => {
            if result
                .answers
                .keys()
                .filter_map(|key| result.noul(key))
                .any(|v| v >= 0.85)
                || matches!(result.choice("severity"), Some(("high", _)))
            {
                Gate::Reject
            } else {
                Gate::Pass
            }
        }
        "level_difficulty" => {
            if result
                .score("difficulty")
                .is_some_and(|(_, c)| c.is_some_and(|c| c >= 0.6))
            {
                Gate::Pass
            } else {
                Gate::Review
            }
        }
        _ => Gate::Review,
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn absent_noul_criteria_is_omitted_on_the_wire() {
        let question: Question = serde_json::from_value(
            json!({"type":"noul","instructions":"Is it ready?","criteria":null}),
        )
        .unwrap();
        assert_eq!(
            serde_json::to_value(question).unwrap(),
            json!({"type":"noul","instructions":"Is it ready?"})
        );
    }
    #[test]
    fn openrouter_requests_ask_for_zero_data_retention() {
        let questions = task("room_name_moderation").unwrap().questions;
        let hosted = reqwest::Url::parse("https://openrouter.ai/api/alpha/decisions").unwrap();
        let body = request_body(
            &hosted,
            "typesafe/jev-1.13",
            json!({"text":"Team board"}),
            &questions,
        );
        assert_eq!(
            body["provider"],
            json!({"data_collection":"deny","zdr":true})
        );
        assert_eq!(body["model"], "typesafe/jev-1.13");
        assert_eq!(body["state"], json!({"text":"Team board"}));
        assert_eq!(body["questions"], serde_json::to_value(&questions).unwrap());
        let wire: Value = serde_json::from_slice(&serde_json::to_vec(&body).unwrap()).unwrap();
        assert_eq!(wire["provider"]["data_collection"], "deny");
        assert_eq!(wire["provider"]["zdr"], true);
        for url in [
            "http://localhost:8099/v1/systemone",
            "https://jev.example/v1/systemone",
            "https://openrouter.ai.other.test/api/alpha/decisions",
        ] {
            let body = request_body(
                &reqwest::Url::parse(url).unwrap(),
                "local",
                json!("text"),
                &questions,
            );
            assert!(body.get("provider").is_none(), "{url}");
        }
    }
    #[test]
    fn tasks_and_missing_confidence() {
        for name in TASK_NAMES {
            let task = task(name).unwrap();
            if ["level_concepts", "failed_run_concept", "feedback_triage"].contains(&name) {
                assert!(validate_questions(&task.questions).is_err());
            } else {
                validate_questions(&task.questions).unwrap();
            }
        }
        let task = task("daily_duplicate").unwrap();
        let decisions:Decisions=serde_json::from_value(json!({"answers":{"similarity":{"type":"choice","choice":"different","probabilities":{"same":0.,"related":0.,"different":1.}}}})).unwrap();
        validate_answers(&task.questions, &decisions).unwrap();
        assert_eq!(gate("daily_duplicate", &decisions), Gate::Pass);
    }
    #[test]
    fn gates_use_exact_thresholds() {
        let result = Decisions {
            answers: BTreeMap::from([
                ("leak".into(), Answer::Noul { noul: 0.5 }),
                ("relevant".into(), Answer::Noul { noul: 1. }),
                ("actionable".into(), Answer::Noul { noul: 1. }),
                ("tone".into(), Answer::Noul { noul: 1. }),
            ]),
        };
        assert_eq!(gate("hint_leak", &result), Gate::Reject);
        let mut result = result;
        result
            .answers
            .insert("leak".into(), Answer::Noul { noul: 0.499 });
        assert_eq!(gate("hint_leak", &result), Gate::Pass);
    }

    #[test]
    fn duplicate_gate_uses_confidence_then_same_probability() {
        for (choice, confidence, same, expected) in [
            ("same", Some(0.7), 0.2, Gate::Reject),
            ("different", Some(0.7), 0.5, Gate::Pass),
            ("same", Some(0.699), 0.499, Gate::Pass),
            ("different", Some(0.699), 0.5, Gate::Reject),
            ("different", None, 0.499, Gate::Pass),
            ("same", None, 0.5, Gate::Reject),
        ] {
            let result = Decisions {
                answers: BTreeMap::from([(
                    "similarity".into(),
                    Answer::Choice {
                        choice: choice.into(),
                        confidence,
                        probabilities: BTreeMap::from([
                            ("same".into(), same),
                            ("related".into(), 0.),
                            ("different".into(), 1. - same),
                        ]),
                    },
                )]),
            };
            assert_eq!(gate("daily_duplicate", &result), expected);
        }
    }
}
