//! Local format checks only. No provider client or key is read by this command.
use cogore_llm::jev::{self, ConceptCandidate, Question, TopicCandidate};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::PathBuf,
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Case {
    id: String,
    state: Value,
    labels: BTreeMap<String, Value>,
    source: String,
}

fn main() {
    if let Err(error) = run() {
        eprintln!("{error}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let mut task_name = None;
    let mut input = None;
    let mut output = None;
    let mut dry = false;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--task" => task_name = Some(args.next().ok_or("--task needs a task name")?),
            "--input" => input = Some(PathBuf::from(args.next().ok_or("--input needs a path")?)),
            "--output" => output = Some(PathBuf::from(args.next().ok_or("--output needs a path")?)),
            "--dry-run" => dry = true,
            "--budget-usd" => {
                let budget: f64 = args.next().ok_or("--budget-usd needs a value")?.parse()?;
                if !budget.is_finite() || !(0.0..=0.50).contains(&budget) {
                    return Err("The budget must be between 0 and 0.50 USD".into());
                }
            }
            _ => return Err("Use --task NAME --dry-run [--input PATH] [--output PATH]".into()),
        }
    }
    if !dry {
        return Err("Only --dry-run is enabled. No paid calibration run is authorized.".into());
    }
    let name = task_name.ok_or("--task is required")?;
    if !jev::TASK_NAMES.contains(&name.as_str()) {
        return Err("The task name is not valid".into());
    }
    let path = input.unwrap_or_else(|| {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("evals")
            .join(format!("{name}.jsonl"))
    });
    let bytes = std::fs::read(path)?;
    let report = check(&name, &bytes)?;
    let text = serde_json::to_string_pretty(&report)? + "\n";
    if let Some(path) = output {
        // Never replace an earlier measured result with a format-only report.
        use std::io::Write;
        std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)?
            .write_all(text.as_bytes())?;
    }
    print!("{text}");
    Ok(())
}

fn check(name: &str, bytes: &[u8]) -> Result<Value, Box<dyn std::error::Error>> {
    if bytes.len() > 8 * 1024 * 1024 {
        return Err("The calibration file is too large".into());
    }
    let text = std::str::from_utf8(bytes)?;
    let mut ids = BTreeSet::new();
    let mut positives = BTreeMap::<String, u32>::new();
    let mut count = 0;
    for (line, text) in text.lines().enumerate() {
        let case: Case = serde_json::from_str(text)
            .map_err(|_| format!("Line {} does not match the case format", line + 1))?;
        if case.id.is_empty()
            || case.id.len() > 128
            || !ids.insert(case.id)
            || !case.state.is_object()
            || !["authored", "synthetic", "redacted"].contains(&case.source.as_str())
        {
            return Err(format!("Line {} has an invalid ID, state or source", line + 1).into());
        }
        let questions = if ["level_concepts", "failed_run_concept"].contains(&name) {
            let candidates = case.state["candidates"]
                .as_array()
                .ok_or("Concept cases need candidate data")?
                .iter()
                .map(|value| {
                    Ok(ConceptCandidate {
                        id: value["id"]
                            .as_str()
                            .ok_or("Candidate id is missing")?
                            .into(),
                        name: value["name"]
                            .as_str()
                            .ok_or("Candidate name is missing")?
                            .into(),
                        definition: value["definition"]
                            .as_str()
                            .ok_or("Candidate definition is missing")?
                            .into(),
                        prerequisite: value["prerequisite"]
                            .as_bool()
                            .ok_or("Candidate role is missing")?,
                    })
                })
                .collect::<Result<Vec<_>, &str>>()?;
            jev::expand(name, &candidates)?.questions
        } else if name == "feedback_triage" {
            let topics = case.state["open_topics"]
                .as_object()
                .ok_or("Feedback cases need open_topics")?
                .iter()
                .map(|(key, value)| {
                    Ok(TopicCandidate {
                        id: key.clone(),
                        title: value.as_str().ok_or("Topic title must be text")?.into(),
                    })
                })
                .collect::<Result<Vec<_>, &str>>()?;
            jev::expand_feedback(&topics)?.questions
        } else {
            jev::task(name)?.questions
        };
        jev::validate_questions(&questions)?;
        if questions.len() != case.labels.len() {
            return Err(format!("Line {} has missing or extra labels", line + 1).into());
        }
        for (key, question) in questions {
            let value = case.labels.get(&key).ok_or("A question label is missing")?;
            let valid = match question {
                Question::Noul { .. } => {
                    let positive = positives.entry(key).or_default();
                    if value == true {
                        *positive += 1;
                    }
                    value.is_boolean()
                }
                Question::Choice { criteria, .. } => {
                    value.as_str().is_some_and(|v| criteria.contains_key(v))
                }
                Question::Score { criteria, .. } => {
                    value.as_u64().is_some_and(|v| v < (criteria.len() as u64))
                }
            };
            if !valid {
                return Err(
                    format!("Line {} has a label with the wrong type or range", line + 1).into(),
                );
            }
        }
        count += 1;
    }
    if count == 0 {
        return Err("The calibration file is empty".into());
    }
    let task = jev::task(name)?;
    let task_data = serde_json::to_vec(&json!({"questions":task.questions,"policy":task.policy}))?;
    Ok(
        json!({"task":name,"taskHash":cogore_content::sha256(&task_data),"inputHash":cogore_content::sha256(bytes),"formatValid":true,"caseCount":count,"requiredCaseCount":150,"positiveCounts":positives,"requiredPositivesPerNoul":30,"sampleCountReady":count>=150 && positives.values().all(|n|*n>=30),"calibrationMeasured":false,"calibrationPassed":false,"model":null,"precision":null,"recall":null,"costUsd":0.0,"providerCalls":0,"thresholds":task.policy}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_committed_task_is_format_valid_but_not_calibrated() {
        for name in jev::TASK_NAMES {
            let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("evals")
                .join(format!("{name}.jsonl"));
            let result = check(name, &std::fs::read(path).unwrap()).unwrap();
            assert_eq!(result["caseCount"], 3);
            assert_eq!(result["formatValid"], true);
            assert_eq!(result["sampleCountReady"], false);
            assert_eq!(result["calibrationPassed"], false);
            assert_eq!(result["providerCalls"], 0);
        }
    }
    #[test]
    fn duplicate_ids_and_wrong_labels_fail_before_any_provider_work() {
        let row=json!({"id":"case","state":{},"labels":{"fast":true,"tradeoff":true,"fair":true},"source":"synthetic"}).to_string();
        assert!(check("duel_fit", format!("{row}\n{row}\n").as_bytes()).is_err());
        assert!(check("duel_fit", row.replace("true", "0.8").as_bytes()).is_err());
    }
}
