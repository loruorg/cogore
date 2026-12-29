//! Code practice problems (`/code/{id}/`): `code/{id}.json`, English only. The lint checks
//! the schema and its text limits, the rules of `CodeProblem::validate`, the file name,
//! the concept and level links, and the forbidden terms.
use crate::{
    Result,
    source::{json_files, read_json},
};
use cogore_content::{CodeProblem, ConceptId};
use serde_json::Value;
use std::{collections::BTreeSet, fs, path::Path};

/// The IDs that a problem can link to.
#[derive(Clone, Debug, Default)]
pub struct Links {
    /// The taxonomy IDs and the concept page IDs.
    pub concepts: BTreeSet<String>,
    /// The authored level IDs (`levels/{world}/{id}.json`).
    pub levels: BTreeSet<String>,
}

impl Links {
    pub fn load(content: &Path) -> Result<Self> {
        let mut links = Self {
            concepts: ConceptId::ALL
                .iter()
                .map(|id| id.as_str().to_owned())
                .collect(),
            ..Self::default()
        };
        // `taxonomy.json` is not a page. A board or other data file has a dot in its stem.
        let id = |path: &Path| {
            path.file_stem()
                .and_then(|stem| stem.to_str())
                .filter(|stem| !stem.contains('.') && *stem != "taxonomy")
                .map(str::to_owned)
        };
        links.concepts.extend(
            json_files(&content.join("concepts"))?
                .iter()
                .filter_map(|path| id(path)),
        );
        for world in fs::read_dir(content.join("levels"))? {
            let world = world?.path();
            if world.is_dir() {
                links
                    .levels
                    .extend(json_files(&world)?.iter().filter_map(|path| id(path)));
            }
        }
        Ok(links)
    }
}

/// The forbidden terms: one for each line of `FORBIDDEN_TERMS` (a CI secret), as in the
/// copy lint. The list is empty on a machine without the secret.
pub fn forbidden_terms() -> Vec<String> {
    std::env::var("FORBIDDEN_TERMS")
        .unwrap_or_default()
        .lines()
        .map(str::trim)
        .filter(|term| !term.is_empty())
        .map(str::to_owned)
        .collect()
}

#[derive(Clone, Debug, Default, serde::Serialize)]
pub struct Summary {
    /// The IDs of the problems that pass.
    pub passed: Vec<String>,
    /// Every failed check, as `{file}: {message}`. The lint fails when this is not empty.
    pub errors: Vec<String>,
}

fn validator() -> Result<jsonschema::Validator> {
    let schema = serde_json::to_value(schemars::schema_for!(CodeProblem))?;
    jsonschema::validator_for(&schema)
        .map_err(|error| format!("The code problem schema is invalid: {error}").into())
}

fn check_file(
    path: &Path,
    validator: &jsonschema::Validator,
    links: &Links,
    forbidden: &[String],
) -> Vec<String> {
    let raw: Value = match read_json(path) {
        Ok(raw) => raw,
        Err(error) => return vec![error.to_string()],
    };
    let mut errors: Vec<String> = validator
        .iter_errors(&raw)
        .map(|error| match error.instance_path().to_string() {
            path if path.is_empty() => error.masked().to_string(),
            path => format!("{path} {}", error.masked()),
        })
        .collect();
    if !errors.is_empty() {
        return errors;
    }
    let problem: CodeProblem = match serde_json::from_value(raw) {
        Ok(problem) => problem,
        Err(error) => return vec![error.to_string()],
    };
    if path.file_stem().and_then(|stem| stem.to_str()) != Some(problem.id.as_str()) {
        errors.push(format!(
            "the ID \"{}\" must match the file name",
            problem.id
        ));
    }
    errors.extend(problem.validate());
    for concept in problem
        .concepts
        .iter()
        .filter(|id| !links.concepts.contains(*id))
    {
        errors.push(format!(
            "concept \"{concept}\" is not a taxonomy ID or a concept page"
        ));
    }
    for level in problem
        .related_levels
        .iter()
        .filter(|id| !links.levels.contains(*id))
    {
        errors.push(format!("level \"{level}\" is not an authored level"));
    }
    let texts = problem.texts().join("\n").to_lowercase();
    if forbidden.iter().any(|term| texts.contains(term)) {
        // Never print the term: the list is a secret.
        errors.push("the copy uses a forbidden term".into());
    }
    errors
}

/// Checks every `*.json` file in `folder`. A missing folder has no problems.
pub fn check(folder: &Path, links: &Links, forbidden: &[String]) -> Result<Summary> {
    let validator = validator()?;
    let forbidden: Vec<_> = forbidden.iter().map(|term| term.to_lowercase()).collect();
    let mut summary = Summary::default();
    for path in json_files(folder)? {
        let errors = check_file(&path, &validator, links, &forbidden);
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("?");
        if errors.is_empty() {
            summary
                .passed
                .push(name.trim_end_matches(".json").to_owned());
        }
        summary
            .errors
            .extend(errors.into_iter().map(|error| format!("{name}: {error}")));
    }
    Ok(summary)
}

/// Checks `code/` of a content root against its own concepts and levels.
pub fn lint(content: &Path) -> Result<Summary> {
    check(
        &content.join("code"),
        &Links::load(content)?,
        &forbidden_terms(),
    )
}
