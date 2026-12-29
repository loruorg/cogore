//! Curriculum lints in the content check.
//! Each finding names the file and the reason.
use crate::{
    Result, expected,
    source::{LoadedLevel, Source, read_json},
};
use cogore_content::{
    LevelSpec, LevelText,
    curriculum_lint::{self, LintFinding, LintSource},
};
use std::{collections::BTreeSet, path::PathBuf};

pub struct CampaignEntry {
    pub id: String,
    pub spec_path: PathBuf,
    pub text_path: PathBuf,
    pub spec: LevelSpec,
    pub text: LevelText,
}

/// Every campaign level on disk that has English text. The JSON is read
/// directly, so Path lab levels are linted too.
pub fn campaign_on_disk(source: &Source) -> Result<Vec<CampaignEntry>> {
    let mut entries = vec![];
    for row in expected::LEVELS {
        let spec_path = source
            .content
            .join("levels")
            .join(row.world)
            .join(format!("{}.json", row.id));
        let text_path = source
            .content
            .join("text/en/levels")
            .join(row.world)
            .join(format!("{}.json", row.id));
        if !spec_path.exists() || !text_path.exists() {
            continue;
        }
        let spec: LevelSpec =
            read_json(&spec_path).map_err(|e| format!("{}: {e}", spec_path.display()))?;
        let text: LevelText =
            read_json(&text_path).map_err(|e| format!("{}: {e}", text_path.display()))?;
        entries.push(CampaignEntry {
            id: row.id.to_owned(),
            spec_path,
            text_path,
            spec,
            text,
        });
    }
    Ok(entries)
}

/// Findings as "file: rule: reason". With `selected`, only findings of those
/// levels are kept; pager pairs count when either level is selected.
pub fn findings(
    source: &Source,
    entries: &[CampaignEntry],
    selected: Option<&BTreeSet<String>>,
) -> Vec<String> {
    let wanted = |id: &str| selected.is_none_or(|ids| ids.contains(id));
    let file = |finding: &LintFinding| {
        let entry = entries.iter().find(|entry| entry.id == finding.level);
        let path = entry.map(|entry| match finding.source {
            LintSource::Spec => &entry.spec_path,
            LintSource::Text => &entry.text_path,
        });
        path.map(|path| {
            path.strip_prefix(&source.root)
                .unwrap_or(path)
                .display()
                .to_string()
        })
        .unwrap_or_else(|| finding.level.clone())
    };
    let mut out: Vec<String> = curriculum_lint::lint_expected_concepts();
    for entry in entries.iter().filter(|entry| wanted(&entry.id)) {
        for finding in curriculum_lint::lint_level(&entry.spec, &entry.text) {
            out.push(format!(
                "{}: {}: {}",
                file(&finding),
                finding.rule,
                finding.message
            ));
        }
    }
    let pagers =
        curriculum_lint::lint_pagers(entries.iter().map(|entry| (entry.id.as_str(), &entry.text)));
    for finding in pagers {
        let first = finding.message.rsplit(' ').next().unwrap_or_default();
        if wanted(&finding.level) || wanted(first) {
            out.push(format!(
                "{}: {}: {}",
                file(&finding),
                finding.rule,
                finding.message
            ));
        }
    }
    out
}

/// The content check for `content lint` and `content validate`: campaign
/// levels in the selection must pass every curriculum lint.
pub fn check(source: &Source, levels: &[LoadedLevel]) -> Result<()> {
    let selected: BTreeSet<String> = levels
        .iter()
        .map(|level| level.spec.id.clone())
        .filter(|id| expected::LEVELS.iter().any(|row| row.id == id))
        .collect();
    if selected.is_empty() {
        return Ok(());
    }
    let entries = campaign_on_disk(source)?;
    let out = findings(source, &entries, Some(&selected));
    if out.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "{} curriculum lint finding(s):\n{}",
            out.len(),
            out.join("\n")
        )
        .into())
    }
}
