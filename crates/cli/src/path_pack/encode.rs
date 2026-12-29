//! Keep original Path source tokens while encoding the fixed base catalog.
use crate::Result;
use cogore_content::{CorePack, LabSpec, LevelSpec};
use serde::Serialize;
use serde_json::{Value, value::RawValue};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::{self, Write},
    ops::Range,
};

pub(super) const CORE_LIMIT: usize = 32 * 1024 * 1024;

pub(super) fn bounded_json(value: &impl Serialize, limit: usize) -> Result<Vec<u8>> {
    struct Bytes {
        value: Vec<u8>,
        limit: usize,
    }
    impl Write for Bytes {
        fn write(&mut self, input: &[u8]) -> io::Result<usize> {
            if input.len() > self.limit.saturating_sub(self.value.len()) {
                return Err(io::Error::other("The JSON output exceeds its byte bound."));
            }
            self.value
                .try_reserve(input.len())
                .map_err(io::Error::other)?;
            self.value.extend_from_slice(input);
            Ok(input.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }
    let mut bytes = Bytes {
        value: Vec::new(),
        limit,
    };
    serde_json::to_writer(&mut bytes, value)?;
    Ok(bytes.value)
}

fn exact_integers(value: &mut Value) {
    match value {
        Value::Number(number) if number.is_f64() => {
            let n = number.as_f64().expect("A JSON number is finite.");
            if n.fract() == 0.0
                && n.abs() <= 9_007_199_254_740_991.0
                && !(n == 0.0 && n.is_sign_negative())
            {
                *number = serde_json::Number::from(n as i64);
            }
        }
        Value::Array(rows) => rows.iter_mut().for_each(exact_integers),
        Value::Object(rows) => rows.values_mut().for_each(exact_integers),
        _ => {}
    }
}

fn at<'a>(bytes: &'a [u8], path: &[String]) -> Result<&'a RawValue> {
    let mut value: &'a RawValue = serde_json::from_slice(bytes)?;
    for key in path {
        value = if value.get().starts_with('[') {
            let rows: Vec<&RawValue> = serde_json::from_str(value.get())?;
            *rows
                .get(key.parse::<usize>()?)
                .ok_or("A Path source location is missing.")?
        } else {
            let rows: BTreeMap<&str, &RawValue> = serde_json::from_str(value.get())?;
            *rows
                .get(key.as_str())
                .ok_or("A Path source location is missing.")?
        };
    }
    Ok(value)
}

fn location(bytes: &[u8], value: &RawValue) -> Result<Range<usize>> {
    let start = (value.get().as_ptr() as usize)
        .checked_sub(bytes.as_ptr() as usize)
        .ok_or("The source is outside the core bytes.")?;
    let end = start
        .checked_add(value.get().len())
        .ok_or("The source range overflowed.")?;
    if bytes.get(start..end) != Some(value.get().as_bytes()) {
        return Err("The source is outside the core bytes.".into());
    }
    Ok(start..end)
}

/// This is only the Path branch. Existing pack encoders do not call it.
pub(super) fn encode_core(core: &CorePack, sources: &BTreeMap<String, Vec<u8>>) -> Result<Vec<u8>> {
    let original = bounded_json(core, CORE_LIMIT)?;
    let mut replacements = Vec::new();
    let mut catalog = serde_json::to_value(&core.catalog)?;
    exact_integers(&mut catalog);
    replacements.push((
        location(&original, at(&original, &["catalog".into()])?)?,
        bounded_json(&catalog, CORE_LIMIT)?,
    ));
    let mut used = BTreeSet::new();
    let mut accept = |level: &LevelSpec, mut path: Vec<String>| -> Result<()> {
        let Some(LabSpec::Path { source }) = &level.lab else {
            return Ok(());
        };
        let bytes = sources
            .get(&level.id)
            .ok_or("An original Path source is missing.")?;
        let parsed = cogore_content::path::PathSpec::parse_json(bytes)?;
        if serde_json::to_vec(&parsed)? != serde_json::to_vec(source)? {
            return Err("The original Path source differs from the typed level.".into());
        }
        used.insert(level.id.clone());
        path.extend(["lab".into(), "source".into()]);
        replacements.push((location(&original, at(&original, &path)?)?, bytes.clone()));
        Ok(())
    };
    // Exhaustive fields make new core containers a compile-time review point.
    let CorePack {
        schema: _,
        content_version: _,
        sim_version: _,
        catalog: _,
        work_queue_v2_catalog: _,
        protocols: _,
        network: _,
        prices: _,
        levels,
        challenges,
        bosses,
        concepts,
        comparisons: _,
        daily_reserve,
        duel_pool: _,
    } = core;
    for (group, rows) in [("levels", levels), ("dailyReserve", daily_reserve)] {
        for (id, level) in rows {
            accept(&level.spec, vec![group.into(), id.clone(), "spec".into()])?;
        }
    }
    for (id, challenge) in challenges {
        for (stage_id, level) in &challenge.stages {
            accept(
                &level.spec,
                vec![
                    "challenges".into(),
                    id.clone(),
                    "stages".into(),
                    stage_id.clone(),
                    "spec".into(),
                ],
            )?;
        }
        for (index, stage) in challenge.spec.stages.iter().enumerate() {
            accept(
                &stage.level,
                vec![
                    "challenges".into(),
                    id.clone(),
                    "spec".into(),
                    "stages".into(),
                    index.to_string(),
                    "level".into(),
                ],
            )?;
        }
    }
    for (id, boss) in bosses.iter().flatten() {
        for (stage_id, level) in &boss.stages {
            accept(
                &level.spec,
                vec![
                    "bosses".into(),
                    id.clone(),
                    "stages".into(),
                    stage_id.clone(),
                    "spec".into(),
                ],
            )?;
        }
        for (index, stage) in boss.spec.stages.iter().enumerate() {
            accept(
                &stage.level,
                vec![
                    "bosses".into(),
                    id.clone(),
                    "spec".into(),
                    "stages".into(),
                    index.to_string(),
                    "level".into(),
                ],
            )?;
        }
    }
    for (id, concept) in concepts {
        accept(
            &concept.mini_board.spec,
            vec![
                "concepts".into(),
                id.clone(),
                "miniBoard".into(),
                "spec".into(),
            ],
        )?;
    }
    if used.is_empty() || used.len() != sources.len() {
        return Err("Original sources must match the Path levels exactly.".into());
    }
    replacements.sort_by_key(|(range, _)| range.start);
    let mut length = original.len();
    let mut prior_end = 0;
    for (range, bytes) in &replacements {
        if range.start < prior_end {
            return Err("Path source ranges overlap.".into());
        }
        length = length
            .checked_sub(range.len())
            .and_then(|n| n.checked_add(bytes.len()))
            .ok_or("The core byte count overflowed.")?;
        prior_end = range.end;
    }
    if length > CORE_LIMIT {
        return Err("The core output exceeds 32 MiB.".into());
    }
    let mut result = Vec::new();
    result.try_reserve_exact(length)?;
    prior_end = 0;
    for (range, replacement) in replacements {
        result.extend_from_slice(&original[prior_end..range.start]);
        result.extend_from_slice(&replacement);
        prior_end = range.end;
    }
    result.extend_from_slice(&original[prior_end..]);
    Ok(result)
}
