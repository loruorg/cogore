//! The code practice problems, embedded at build time from
//! `packages/content/code/<slug>.json`. `cogore_content::CodeProblem` owns
//! the format and its checks.
use cogore_content::CodeProblem;
use std::{collections::BTreeMap, sync::OnceLock};

include!(concat!(env!("OUT_DIR"), "/code_problems.rs"));

#[derive(Debug)]
pub struct Problem {
    pub spec: CodeProblem,
    /// The fixed problem text of the prompt prefix: compact JSON of the fields
    /// that the reviewer reads, in a fixed order. Story, hints and the
    /// self-review stay out.
    pub prompt: String,
}

fn parse(slug: &str, text: &str) -> Result<Problem, String> {
    let spec: CodeProblem = serde_json::from_str(text).map_err(|error| error.to_string())?;
    let findings = spec.validate();
    if spec.id != slug || !findings.is_empty() || spec.debrief.len() < 3 {
        return Err(format!(
            "The problem needs its slug as id, 3 debrief seeds and no findings: {}",
            findings.join("; ")
        ));
    }
    let field = |value: serde_json::Result<String>| value.expect("a problem field is JSON");
    let parts = [
        ("id", field(serde_json::to_string(&spec.id))),
        ("title", field(serde_json::to_string(&spec.title))),
        ("brief", field(serde_json::to_string(&spec.brief))),
        (
            "requirements",
            field(serde_json::to_string(&spec.requirements)),
        ),
        (
            "outOfScope",
            field(serde_json::to_string(&spec.out_of_scope)),
        ),
        ("stages", field(serde_json::to_string(&spec.stages))),
        ("writeup", field(serde_json::to_string(&spec.writeup))),
        ("rubric", field(serde_json::to_string(&spec.rubric))),
    ];
    let prompt = format!(
        "{{{}}}",
        parts
            .iter()
            .map(|(key, value)| format!("\"{key}\":{value}"))
            .collect::<Vec<_>>()
            .join(",")
    );
    Ok(Problem { spec, prompt })
}

fn catalog() -> &'static BTreeMap<String, Problem> {
    static CATALOG: OnceLock<BTreeMap<String, Problem>> = OnceLock::new();
    CATALOG.get_or_init(|| {
        let mut problems = BTreeMap::new();
        for (slug, text) in SOURCES {
            match parse(slug, text) {
                Ok(problem) => {
                    problems.insert(problem.spec.id.clone(), problem);
                }
                Err(error) => tracing::warn!(slug, error, "Code problem skipped"),
            }
        }
        problems
    })
}

pub fn problem(id: &str) -> Option<&'static Problem> {
    catalog().get(id)
}

pub fn problems() -> impl Iterator<Item = &'static Problem> {
    catalog().values()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_embedded_problem_parses() {
        assert!(!SOURCES.is_empty(), "packages/content/code has no problem");
        for (slug, text) in SOURCES {
            let problem = parse(slug, text).unwrap_or_else(|error| panic!("{slug}: {error}"));
            assert!(
                problem.prompt.len() < 24 * 1024,
                "{slug} prompt is too long"
            );
            assert!(problem.prompt.starts_with(&format!("{{\"id\":\"{slug}\"")));
            let value: serde_json::Value = serde_json::from_str(&problem.prompt).unwrap();
            assert!(value.get("story").is_none() && value.get("hints").is_none());
            assert_eq!(parse(slug, text).unwrap().prompt, problem.prompt);
        }
        assert_eq!(problems().count(), SOURCES.len());
        assert!(parse("other", SOURCES[0].1).is_err());
    }
}
