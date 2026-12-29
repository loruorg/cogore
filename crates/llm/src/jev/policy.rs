use super::{Decisions, ExpandedTask, Gate, task, validate_answers};
use crate::Error;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

fn checked(name: &str, result: &Decisions) -> Result<Value, Error> {
    let task = task(name)?;
    validate_answers(&task.questions, result)?;
    Ok(task.policy)
}
fn threshold(policy: &Value, pointer: &str) -> Result<f64, Error> {
    policy
        .pointer(pointer)
        .and_then(Value::as_f64)
        .ok_or(Error::Config)
}
fn noul(result: &Decisions, key: &str) -> Result<f64, Error> {
    result.noul(key).ok_or(Error::Response)
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HintAssessment {
    pub gate: Gate,
    pub leak: f64,
    pub relevant: f64,
    pub actionable: f64,
    pub tone: f64,
}
pub fn assess_hint(result: &Decisions) -> Result<HintAssessment, Error> {
    let policy = checked("hint_leak", result)?;
    let (leak, relevant, actionable, tone) = (
        noul(result, "leak")?,
        noul(result, "relevant")?,
        noul(result, "actionable")?,
        noul(result, "tone")?,
    );
    let reject = leak >= threshold(&policy, "/maximumExclusive/leak")?
        || relevant < threshold(&policy, "/minimum/relevant")?
        || tone < threshold(&policy, "/minimum/tone")?;
    Ok(HintAssessment {
        gate: if reject { Gate::Reject } else { Gate::Pass },
        leak,
        relevant,
        actionable,
        tone,
    })
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum MainMove {
    ScaleOut,
    ScaleUp,
    Cache,
    Async,
    Partition,
    Replicate,
    Edge,
    Protocol,
    Simplify,
    Other,
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DesignAssessment {
    pub display: bool,
    pub main_move: MainMove,
    pub hit_first_limit: f64,
    pub overbuilt: f64,
    pub new_risk: f64,
}
pub fn assess_design(result: &Decisions) -> Result<DesignAssessment, Error> {
    let policy = checked("design_decisions", result)?;
    let (choice, confidence) = result.choice("main_move").ok_or(Error::Response)?;
    let minimum = threshold(&policy, "/displayConfidenceMinimum")?;
    Ok(DesignAssessment {
        display: confidence.is_some_and(|value| value >= minimum),
        main_move: serde_json::from_value(Value::String(choice.into()))
            .map_err(|_| Error::Response)?,
        hit_first_limit: noul(result, "hit_first_limit")?,
        overbuilt: noul(result, "overbuilt")?,
        new_risk: noul(result, "new_risk")?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::jev::{Answer, Question, Questions, TopicCandidate, expand_feedback};

    fn fixture(questions: &Questions) -> Decisions {
        Decisions {
            answers: questions
                .iter()
                .map(|(key, q)| {
                    let answer = match q {
                        Question::Noul { .. } => Answer::Noul { noul: 1.0 },
                        Question::Choice { criteria, .. } => Answer::Choice {
                            choice: criteria.keys().next().unwrap().clone(),
                            probabilities: criteria
                                .keys()
                                .enumerate()
                                .map(|(i, k)| (k.clone(), if i == 0 { 1.0 } else { 0.0 }))
                                .collect(),
                            confidence: Some(1.0),
                        },
                        Question::Score { criteria, .. } => Answer::Score {
                            score: (criteria.len() - 1) as f64,
                            legend: criteria
                                .iter()
                                .enumerate()
                                .map(|(i, v)| (i.to_string(), v.clone()))
                                .collect(),
                            probabilities: criteria
                                .iter()
                                .enumerate()
                                .map(|(i, _)| {
                                    (
                                        i.to_string(),
                                        if i == criteria.len() - 1 { 1.0 } else { 0.0 },
                                    )
                                })
                                .collect(),
                            confidence: Some(1.0),
                        },
                    };
                    (key.clone(), answer)
                })
                .collect(),
        }
    }
    fn set(result: &mut Decisions, key: &str, value: f64) {
        result
            .answers
            .insert(key.into(), Answer::Noul { noul: value });
    }

    #[test]
    fn new_task_policy_boundaries_are_read_from_files() {
        let mut hint = fixture(&task("hint_leak").unwrap().questions);
        set(&mut hint, "leak", 0.499);
        set(&mut hint, "relevant", 0.5);
        set(&mut hint, "tone", 0.5);
        assert_eq!(assess_hint(&hint).unwrap().gate, Gate::Pass);
        for key in ["relevant", "tone"] {
            let mut bad = hint.clone();
            set(&mut bad, key, 0.499);
            assert_eq!(assess_hint(&bad).unwrap().gate, Gate::Reject);
        }
        let mut share = fixture(&task("share_text_moderation").unwrap().questions);
        for key in share.answers.clone().keys() {
            set(&mut share, key, 0.);
        }
        for (value, gate) in [
            (0.499, Gate::Pass),
            (0.5, Gate::Review),
            (0.8, Gate::Reject),
        ] {
            set(&mut share, "misleading", value);
            assert_eq!(assess_share(&share).unwrap().gate, gate);
        }
        let mut fit = fixture(&task("duel_fit").unwrap().questions);
        for (value, gate) in [(0.7, Gate::Pass), (0.699, Gate::Reject)] {
            set(&mut fit, "fair", value);
            assert_eq!(assess_fit(&fit).unwrap().gate, gate);
        }
        for name in ["authored_level_qa", "challenge_stage_fit"] {
            let mut value = fixture(&task(name).unwrap().questions);
            let key = value.answers.keys().next().unwrap().clone();
            set(&mut value, &key, 0.7);
            assert!(assess_lint(name, &value).unwrap().warnings.is_empty());
            set(&mut value, &key, 0.699);
            assert_eq!(assess_lint(name, &value).unwrap().warnings, vec![key]);
        }
        let mut design = fixture(&task("design_decisions").unwrap().questions);
        for (confidence, display) in [(Some(0.6), true), (Some(0.599), false), (None, false)] {
            if let Answer::Choice { confidence: c, .. } =
                design.answers.get_mut("main_move").unwrap()
            {
                *c = confidence;
            }
            assert_eq!(assess_design(&design).unwrap().display, display);
        }
        let mut report = fixture(&task("report_triage").unwrap().questions);
        if let Answer::Score { score, .. } = report.answers.get_mut("severity").unwrap() {
            *score = 2.5;
        }
        set(&mut report, "breaks_rules", 0.9);
        assert!(assess_report(&report).unwrap().hide);
        set(&mut report, "breaks_rules", 0.899);
        assert!(!assess_report(&report).unwrap().hide);
        assert_eq!(assess_report(&report).unwrap().priority, 0.899 * 2.5);
    }

    #[test]
    fn feedback_handles_no_topic_and_bounded_topic_attachment() {
        let empty = expand_feedback(&[]).unwrap();
        assert!(!empty.questions.contains_key("same_as"));
        let result = fixture(&empty.questions);
        assert!(assess_feedback(&result, &empty).unwrap().topic_id.is_none());
        let expanded = expand_feedback(&[TopicCandidate {
            id: "queue-stall".into(),
            title: "Queue does not drain".into(),
        }])
        .unwrap();
        let mut result = fixture(&expanded.questions);
        if let Answer::Choice {
            choice,
            probabilities,
            confidence,
        } = result.answers.get_mut("same_as").unwrap()
        {
            *choice = "t_queue-stall".into();
            *confidence = Some(0.7);
            *probabilities = BTreeMap::from([("new".into(), 0.), ("t_queue-stall".into(), 1.)]);
        }
        set(&mut result, "abuse", 0.8);
        let assessment = assess_feedback(&result, &expanded).unwrap();
        assert_eq!(assessment.topic_id.as_deref(), Some("queue-stall"));
        assert!(assessment.hidden);
        if let Answer::Choice { confidence, .. } = result.answers.get_mut("same_as").unwrap() {
            *confidence = Some(0.699);
        }
        assert!(
            assess_feedback(&result, &expanded)
                .unwrap()
                .topic_id
                .is_none()
        );
    }
}

#[derive(Debug, Serialize)]
pub struct ShareAssessment {
    pub gate: Gate,
    pub offensive: f64,
    pub impersonation: f64,
    pub spam: f64,
    pub misleading: f64,
}
pub fn assess_share(result: &Decisions) -> Result<ShareAssessment, Error> {
    let policy = checked("share_text_moderation", result)?;
    let (offensive, impersonation, spam, misleading) = (
        noul(result, "offensive")?,
        noul(result, "impersonation")?,
        noul(result, "spam")?,
        noul(result, "misleading")?,
    );
    let worst = [offensive, impersonation, spam, misleading]
        .into_iter()
        .fold(0., f64::max);
    let gate = if worst >= threshold(&policy, "/blockMinimum")? {
        Gate::Reject
    } else if worst >= threshold(&policy, "/reviewMinimum")? {
        Gate::Review
    } else {
        Gate::Pass
    };
    Ok(ShareAssessment {
        gate,
        offensive,
        impersonation,
        spam,
        misleading,
    })
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ReportCategory {
    Harassment,
    Hate,
    Sexual,
    Spam,
    Impersonation,
    PersonalData,
    Cheating,
    None,
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReportAssessment {
    pub hide: bool,
    pub needs_review: bool,
    pub category: ReportCategory,
    pub breaks_rules: f64,
    pub severity: f64,
    pub priority: f64,
}
pub fn assess_report(result: &Decisions) -> Result<ReportAssessment, Error> {
    let policy = checked("report_triage", result)?;
    let breaks_rules = noul(result, "breaks_rules")?;
    let severity = result.score("severity").ok_or(Error::Response)?.0;
    let category = result.choice("category").ok_or(Error::Response)?.0;
    Ok(ReportAssessment {
        hide: !result.needs_review()
            && breaks_rules >= threshold(&policy, "/hideMinimum/breaks_rules")?
            && severity >= threshold(&policy, "/hideMinimum/severity")?,
        needs_review: result.needs_review(),
        category: serde_json::from_value(Value::String(category.into()))
            .map_err(|_| Error::Response)?,
        breaks_rules,
        severity,
        priority: breaks_rules * severity,
    })
}

#[derive(Debug, Serialize)]
pub struct LintAssessment {
    pub warnings: Vec<String>,
    pub values: BTreeMap<String, f64>,
}
pub fn assess_lint(name: &str, result: &Decisions) -> Result<LintAssessment, Error> {
    if !["authored_level_qa", "challenge_stage_fit"].contains(&name) {
        return Err(Error::Request);
    }
    let policy = checked(name, result)?;
    let minimum = threshold(&policy, "/warningMinimum")?;
    let values = result
        .answers
        .keys()
        .map(|key| Ok((key.clone(), noul(result, key)?)))
        .collect::<Result<BTreeMap<_, _>, Error>>()?;
    let warnings = values
        .iter()
        .filter(|(_, value)| **value < minimum)
        .map(|(key, _)| key.clone())
        .collect();
    Ok(LintAssessment { warnings, values })
}

#[derive(Debug, Serialize)]
pub struct FitAssessment {
    pub gate: Gate,
    pub fast: f64,
    pub tradeoff: f64,
    pub fair: f64,
}
pub fn assess_fit(result: &Decisions) -> Result<FitAssessment, Error> {
    let policy = checked("duel_fit", result)?;
    let (fast, tradeoff, fair) = (
        noul(result, "fast")?,
        noul(result, "tradeoff")?,
        noul(result, "fair")?,
    );
    let pass = fast >= threshold(&policy, "/minimum/fast")?
        && tradeoff >= threshold(&policy, "/minimum/tradeoff")?
        && fair >= threshold(&policy, "/minimum/fair")?;
    Ok(FitAssessment {
        gate: if pass { Gate::Pass } else { Gate::Reject },
        fast,
        tradeoff,
        fair,
    })
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum FeedbackKind {
    Bug,
    Content,
    Idea,
    Praise,
    Abuse,
    Other,
}
#[derive(Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum FeedbackArea {
    Board,
    Simulation,
    Level,
    Daily,
    Hints,
    Account,
    Sync,
    Translation,
    Performance,
    Other,
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FeedbackAssessment {
    pub kind: FeedbackKind,
    pub urgency: f64,
    pub area: FeedbackArea,
    pub abuse: f64,
    pub actionable: f64,
    pub hidden: bool,
    pub needs_review: bool,
    pub topic_id: Option<String>,
}
pub fn assess_feedback(
    result: &Decisions,
    expanded: &ExpandedTask,
) -> Result<FeedbackAssessment, Error> {
    validate_answers(&expanded.questions, result)?;
    let policy = task("feedback_triage")?.policy;
    let abuse = noul(result, "abuse")?;
    let topic_id = if let Some((key, Some(confidence))) = result.choice("same_as") {
        if key != "new" && confidence >= threshold(&policy, "/topicConfidenceMinimum")? {
            Some(expanded.key_to_id.get(key).ok_or(Error::Response)?.clone())
        } else {
            None
        }
    } else {
        None
    };
    Ok(FeedbackAssessment {
        kind: serde_json::from_value(Value::String(
            result.choice("kind").ok_or(Error::Response)?.0.into(),
        ))
        .map_err(|_| Error::Response)?,
        area: serde_json::from_value(Value::String(
            result.choice("area").ok_or(Error::Response)?.0.into(),
        ))
        .map_err(|_| Error::Response)?,
        urgency: result.score("urgency").ok_or(Error::Response)?.0,
        abuse,
        actionable: noul(result, "actionable")?,
        hidden: abuse >= threshold(&policy, "/hideAbuseMinimum")?,
        needs_review: result.needs_review(),
        topic_id,
    })
}
