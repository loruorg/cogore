//! This checks fixture structure. It does not measure provider accuracy.
use cogore_llm::jev::{ConceptCandidate, Question, TASK_NAMES, expand, expand_feedback, task};
use serde::Deserialize;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Case {
    id: String,
    state: Value,
    labels: BTreeMap<String, Value>,
    source: String,
}
#[test]
fn labelled_examples_cover_each_task_without_claiming_calibration() {
    let mut ids = BTreeSet::new();
    let mut total = 0;
    for name in TASK_NAMES {
        let text = std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("evals")
                .join(format!("{name}.jsonl")),
        )
        .unwrap();
        let mut count = 0;
        for line in text.lines() {
            let case: Case = serde_json::from_str(line).unwrap();
            let questions = if ["level_concepts", "failed_run_concept"].contains(&name) {
                let candidates: Vec<_> = case.state["candidates"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|v| ConceptCandidate {
                        id: v["id"].as_str().unwrap().into(),
                        name: v["name"].as_str().unwrap().into(),
                        definition: v["definition"].as_str().unwrap().into(),
                        prerequisite: v["prerequisite"].as_bool().unwrap(),
                    })
                    .collect();
                expand(name, &candidates).unwrap().questions
            } else if name == "feedback_triage" {
                expand_feedback(&[]).unwrap().questions
            } else {
                task(name).unwrap().questions
            };
            assert!(ids.insert(case.id));
            assert!(matches!(
                case.source.as_str(),
                "authored" | "synthetic" | "redacted"
            ));
            assert!(case.state.is_object());
            assert_eq!(case.labels.len(), questions.len());
            for (key, question) in &questions {
                let expected = case
                    .labels
                    .get(key)
                    .expect("Each task question needs a label");
                match question {
                    Question::Noul { .. } => assert!(expected.is_boolean()),
                    Question::Choice { criteria, .. } => {
                        assert!(criteria.contains_key(expected.as_str().unwrap()))
                    }
                    Question::Score { criteria, .. } => {
                        assert!((expected.as_u64().unwrap() as usize) < criteria.len())
                    }
                }
            }
            count += 1;
            total += 1;
        }
        assert!(count >= 3);
    }
    assert!(total >= 60);
}
