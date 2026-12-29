use crate::{
    Result, expected,
    source::{LOCALES, Source, json_files, read_json},
    text::validate_translation,
};
use cogore_content::*;
use std::{collections::BTreeMap, path::Path};

fn load_release_concepts(folder: &Path) -> Result<BTreeMap<String, ConceptSpec>> {
    let taxonomy_path = folder.join("taxonomy.json");
    let taxonomy: ConceptTaxonomy = read_json(&taxonomy_path)?;
    taxonomy
        .validate()
        .map_err(|error| format!("{}: {error}", taxonomy_path.display()))?;
    let mut concepts = BTreeMap::new();
    for path in json_files(folder)? {
        if path.file_name().is_some_and(|name| name == "taxonomy.json") {
            continue;
        }
        let concept: ConceptSpec = read_json(&path)?;
        if concepts.insert(concept.id.clone(), concept).is_some() {
            return Err("Duplicate concept id".into());
        }
    }
    if concepts.len() < 160 {
        return Err(format!(
            "Release has {} concept pages; at least 160 are required",
            concepts.len()
        )
        .into());
    }
    Ok(concepts)
}

pub fn check_release(source: &Source) -> Result<()> {
    let inventory = source.inventory();
    if !inventory.complete {
        return Err(format!("Release is incomplete: {}/{} levels, {}/{} challenges, {} missing data or locale files. Use `content inventory --json` for the exact list. A selector validates a partial scope only.",inventory.levels,inventory.expected_levels,inventory.challenges,inventory.expected_challenges,inventory.missing.len()).into());
    }
    // This also checks every reference and checkpoint against palette unlocks.
    for row in expected::LEVELS {
        source.load_level(row.id)?;
    }
    for id in expected::CORE_BOSSES {
        let boss = source.load_core_boss(id)?;
        let english = source.core_boss_text(&boss, "en")?;
        for locale in LOCALES {
            let text = source.core_boss_text(&boss, locale)?;
            validate_translation(
                &serde_json::to_value(&english)?,
                &serde_json::to_value(&text)?,
                locale,
            )?;
        }
    }
    let concepts = load_release_concepts(&source.content.join("concepts"))?;
    let map: BTreeMap<String, String> = read_json(&source.content.join("concept-map.json"))?;
    for row in expected::LEVELS {
        for tag in row.concepts {
            if !map.get(*tag).is_some_and(|id| concepts.contains_key(id)) {
                return Err(format!("Concept label {tag:?} has no concept page mapping").into());
            }
        }
    }
    for concept in concepts.values() {
        if !concept.related.iter().all(|id| concepts.contains_key(id)) {
            return Err(format!("{} has an unknown related concept", concept.id).into());
        }
        let source_text: ConceptText = read_json(
            &source
                .content
                .join("text/en/concepts")
                .join(format!("{}.json", concept.id)),
        )?;
        if source_text.title.chars().count() > 40
            || source_text.definition.chars().count() > 300
            || source_text.body.split_whitespace().count() > 250
        {
            return Err(format!("{}: concept text exceeds its length limit", concept.id).into());
        }
        for locale in LOCALES {
            let text: ConceptText = read_json(
                &source
                    .content
                    .join("text")
                    .join(locale)
                    .join("concepts")
                    .join(format!("{}.json", concept.id)),
            )?;
            validate_translation(
                &serde_json::to_value(&source_text)?,
                &serde_json::to_value(text)?,
                locale,
            )?;
        }
    }
    let comparisons = json_files(&source.content.join("comparisons"))?;
    if comparisons.len() < 60 {
        return Err(format!(
            "Release has {} comparisons; at least 60 are required",
            comparisons.len()
        )
        .into());
    }
    for path in comparisons {
        let comparison: ComparisonSpec = read_json(&path)?;
        if comparison.a == comparison.b || comparison.cases.is_empty() {
            return Err(format!(
                "{}: comparison needs two choices and at least one case",
                comparison.id
            )
            .into());
        }
        let english: ComparisonText = read_json(
            &source
                .content
                .join("text/en/comparisons")
                .join(format!("{}.json", comparison.id)),
        )?;
        for locale in LOCALES {
            let text: ComparisonText = read_json(
                &source
                    .content
                    .join("text")
                    .join(locale)
                    .join("comparisons")
                    .join(format!("{}.json", comparison.id)),
            )?;
            validate_translation(
                &serde_json::to_value(&english)?,
                &serde_json::to_value(text)?,
                locale,
            )?;
        }
    }
    for level in source.daily_reserve()? {
        crate::verify::validate_level_runs(source, &level)?;
        let english = source.text(&level, "en")?;
        for locale in LOCALES {
            let text = source.text(&level, locale)?;
            validate_translation(
                &serde_json::to_value(&english)?,
                &serde_json::to_value(text)?,
                locale,
            )?;
        }
    }
    let duel = source.duel_pool()?;
    if duel.len() != 60 {
        return Err("Release needs 60 distinct duel levels".into());
    }
    for id in expected::CHALLENGES {
        let challenge = source.challenge(id)?;
        let english: ChallengeText = read_json(
            &source
                .content
                .join("text/en/challenges")
                .join(format!("{id}.json")),
        )?;
        for locale in LOCALES {
            let text: ChallengeText = read_json(
                &source
                    .content
                    .join("text")
                    .join(locale)
                    .join("challenges")
                    .join(format!("{id}.json")),
            )?;
            validate_translation(
                &serde_json::to_value(&english)?,
                &serde_json::to_value(&text)?,
                locale,
            )?;
            for stage in &challenge.stages {
                let text = text
                    .stages
                    .get(&stage.id)
                    .ok_or_else(|| format!("{id}/{locale}: stage text is missing"))?;
                validate::validate_level_text(&stage.level, text)?;
            }
            if text.attribution.is_empty() {
                return Err(format!("{id}/{locale}: product attribution is missing").into());
            }
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "release_tests.rs"]
mod tests;
