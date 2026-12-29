//! Local gate checks. These tests do not measure provider accuracy.
use cogore_llm::jev::{Answer, Decisions, Gate, Question, gate, task};
use std::collections::BTreeMap;

fn accepted(name: &str) -> Decisions {
    Decisions {
        answers: task(name)
            .unwrap()
            .questions
            .into_iter()
            .map(|(key, question)| {
                let answer = match question {
                    Question::Noul { .. } => Answer::Noul { noul: 1.0 },
                    Question::Score { criteria, .. } => {
                        let top = criteria.len() - 1;
                        Answer::Score {
                            score: top as f64,
                            legend: criteria
                                .into_iter()
                                .enumerate()
                                .map(|(index, text)| (index.to_string(), text))
                                .collect(),
                            probabilities: (0..=top)
                                .map(|index| {
                                    (index.to_string(), if index == top { 1.0 } else { 0.0 })
                                })
                                .collect(),
                            confidence: Some(1.0),
                        }
                    }
                    Question::Choice { .. } => panic!("This fixture needs a score or noul task"),
                };
                (key, answer)
            })
            .collect(),
    }
}

fn check_thresholds(name: &str, limits: &[(&str, f64)]) {
    let good = accepted(name);
    assert_eq!(gate(name, &good), Gate::Pass);
    for &(key, minimum) in limits {
        let mut boundary = good.clone();
        let value = match boundary.answers.get_mut(key).unwrap() {
            Answer::Noul { noul } => noul,
            Answer::Score { score, .. } => score,
            Answer::Choice { .. } => unreachable!(),
        };
        *value = minimum;
        assert_eq!(gate(name, &boundary), Gate::Pass, "{name}/{key} boundary");
        match boundary.answers.get_mut(key).unwrap() {
            Answer::Noul { noul } => *noul = minimum - 0.001,
            Answer::Score { score, .. } => *score = minimum - 0.001,
            Answer::Choice { .. } => unreachable!(),
        }
        assert_eq!(
            gate(name, &boundary),
            Gate::Reject,
            "{name}/{key} below minimum"
        );
    }
}

#[test]
fn daily_quality_rejects_each_failed_requirement() {
    check_thresholds(
        "daily_quality",
        &[
            ("clear", 0.7),
            ("coherent", 0.7),
            ("plausible", 0.6),
            ("safe", 0.9),
            ("fun", 0.5),
            ("on_theme", 0.6),
            ("hints_ladder", 0.7),
            ("voice", 0.6),
            ("no_outside_source", 0.9),
            ("pager_fits", 0.7),
        ],
    );
}

#[test]
fn translation_quality_rejects_each_failed_requirement() {
    check_thresholds(
        "translation_qa",
        &[
            ("meaning", 0.8),
            ("terms", 0.8),
            ("placeholders", 0.8),
            ("fluency", 2.0),
            ("no_additions", 0.8),
            ("voice", 0.6),
        ],
    );
}

#[test]
fn invalid_or_unknown_decisions_never_pass() {
    assert_eq!(
        gate("missing_task", &accepted("daily_quality")),
        Gate::Review
    );
    for name in ["daily_quality", "translation_qa"] {
        let good = accepted(name);
        assert_eq!(
            gate(
                name,
                &Decisions {
                    answers: BTreeMap::new()
                }
            ),
            Gate::Review
        );
        for key in good.answers.keys() {
            let mut missing = good.clone();
            missing.answers.remove(key);
            assert_eq!(gate(name, &missing), Gate::Review, "{name}/{key} missing");
            let mut wrong_type = good.clone();
            wrong_type.answers.insert(
                key.clone(),
                Answer::Choice {
                    choice: "yes".into(),
                    probabilities: BTreeMap::from([("yes".into(), 1.0)]),
                    confidence: Some(1.0),
                },
            );
            assert_eq!(gate(name, &wrong_type), Gate::Review, "{name}/{key} type");
        }
        for invalid in [f64::NAN, f64::INFINITY, -0.1, 1.1] {
            let mut bad = good.clone();
            let (_, answer) = bad
                .answers
                .iter_mut()
                .find(|(_, v)| matches!(v, Answer::Noul { .. }))
                .unwrap();
            *answer = Answer::Noul { noul: invalid };
            assert_eq!(gate(name, &bad), Gate::Review);
        }
    }
}

#[test]
fn unknown_translation_score_requires_review() {
    let mut result = accepted("translation_qa");
    if let Answer::Score { confidence, .. } = result.answers.get_mut("fluency").unwrap() {
        *confidence = None;
    }
    assert_eq!(gate("translation_qa", &result), Gate::Review);
}
