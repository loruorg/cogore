//! Option sources are read only from the checked policy asset.
use super::part_map::FixedBoardPolicy;
use cogore_content::{BoardSnapshot, ChoosePuzzle, LevelType, path::PathError};
use serde::{
    Deserialize, Deserializer,
    de::{MapAccess, Visitor},
};
use serde_json::value::RawValue;
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt,
};

const POLICY_LIMIT: usize = 8 * 1024 * 1024;
const SOURCE_LIMIT: usize = 2 * 1024 * 1024;
fn error(message: impl fmt::Display) -> PathError {
    PathError::at("pathPack.choiceSources", message.to_string())
}
struct UniqueMap<'a>(BTreeMap<String, &'a RawValue>);
fn unique_map(raw: &[u8], limit: usize) -> Result<UniqueMap<'_>, serde_json::Error> {
    struct Rows(usize);
    impl<'de> serde::de::DeserializeSeed<'de> for Rows {
        type Value = UniqueMap<'de>;
        fn deserialize<D: Deserializer<'de>>(self, decoder: D) -> Result<Self::Value, D::Error> {
            decoder.deserialize_map(self)
        }
    }
    impl<'de> Visitor<'de> for Rows {
        type Value = UniqueMap<'de>;
        fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("a bounded object with unique keys")
        }
        fn visit_map<A: MapAccess<'de>>(self, mut rows: A) -> Result<Self::Value, A::Error> {
            let mut out = BTreeMap::new();
            while let Some(key) = rows.next_key::<String>()? {
                if out.len() == self.0 || out.contains_key(&key) {
                    return Err(serde::de::Error::custom(
                        "Repeated key or too many records.",
                    ));
                }
                out.insert(key, rows.next_value::<&'de RawValue>()?);
            }
            Ok(UniqueMap(out))
        }
    }
    let mut decoder = serde_json::Deserializer::from_slice(raw);
    let rows = serde::de::DeserializeSeed::deserialize(Rows(limit), &mut decoder)?;
    decoder.end()?;
    Ok(rows)
}

/// Return the old policy bytes unchanged when there is no option extension.
/// Raw values keep source numbers intact when the extension is present.
pub(super) fn split_policy(raw: &[u8]) -> Result<(Vec<u8>, Option<Box<RawValue>>), PathError> {
    if raw.len() > POLICY_LIMIT {
        return Err(error("The policy exceeds its byte limit."));
    }
    let UniqueMap(mut fields) = unique_map(raw, 16).map_err(error)?;
    let Some(choices) = fields.remove("choiceSources") else {
        return Ok((raw.to_vec(), None));
    };
    let choices = choices.to_owned();
    let policy = serde_json::to_vec(&fields).map_err(error)?;
    Ok((policy, Some(choices)))
}

/// Remove one extension field (such as the round C1 `build` record).
/// Return the old policy bytes unchanged when the field is absent.
#[allow(dead_code, reason = "Only the pack loader splits the Build record.")]
pub(super) fn split_field(
    raw: &[u8],
    key: &str,
) -> Result<(Vec<u8>, Option<Box<RawValue>>), PathError> {
    if raw.len() > POLICY_LIMIT {
        return Err(error("The policy exceeds its byte limit."));
    }
    let UniqueMap(mut fields) = unique_map(raw, 16).map_err(error)?;
    let Some(value) = fields.remove(key) else {
        return Ok((raw.to_vec(), None));
    };
    let value = value.to_owned();
    Ok((serde_json::to_vec(&fields).map_err(error)?, Some(value)))
}

pub(super) fn split_answer_measure(
    raw: &[u8],
) -> Result<(Vec<u8>, Option<Box<RawValue>>), PathError> {
    if raw.len() > POLICY_LIMIT {
        return Err(error("The policy exceeds its byte limit."));
    }
    let UniqueMap(mut fields) = unique_map(raw, 16).map_err(error)?;
    let Some(measure) = fields.remove("answerMeasure") else {
        return Ok((raw.to_vec(), None));
    };
    check_answer_measure(measure.get().as_bytes())?;
    Ok((
        serde_json::to_vec(&fields).map_err(error)?,
        Some(measure.to_owned()),
    ))
}

/// Check the closed raw boundary here. Typed ownership belongs to grade data.
pub(super) fn check_answer_measure(raw: &[u8]) -> Result<(), PathError> {
    if raw.len() > 1024 {
        return Err(error("The answer measure exceeds its byte limit."));
    }
    let UniqueMap(mut fields) = unique_map(raw, 3).map_err(error)?;
    let kind: String = serde_json::from_slice(
        fields
            .remove("kind")
            .ok_or_else(|| error("The measure kind is missing."))?
            .get()
            .as_bytes(),
    )
    .map_err(error)?;
    let id = |raw: &RawValue| -> Result<cogore_content::path::PathId, PathError> {
        serde_json::from_slice(raw.get().as_bytes()).map_err(error)
    };
    match kind.as_str() {
        "latencyDifference" | "latencyLessThan" => {
            let (left, right) = if kind == "latencyDifference" {
                ("minuendSource", "subtrahendSource")
            } else {
                ("leftSource", "rightSource")
            };
            let left = id(fields
                .remove(left)
                .ok_or_else(|| error("The left source is missing."))?)?;
            let right = id(fields
                .remove(right)
                .ok_or_else(|| error("The right source is missing."))?)?;
            if !fields.is_empty() || left == right {
                return Err(error("A comparison needs exactly two distinct sources."));
            }
        }
        "latencyOrder" => {
            let rows: Vec<&RawValue> = serde_json::from_slice(
                fields
                    .remove("sources")
                    .ok_or_else(|| error("The order sources are missing."))?
                    .get()
                    .as_bytes(),
            )
            .map_err(error)?;
            if !fields.is_empty() || rows.len() != 6 {
                return Err(error("An order needs exactly six source records."));
            }
            let mut steps = BTreeSet::new();
            let mut sources = BTreeSet::new();
            for row in rows {
                let UniqueMap(mut fields) = unique_map(row.get().as_bytes(), 2).map_err(error)?;
                let step = id(fields
                    .remove("stepId")
                    .ok_or_else(|| error("The order step is missing."))?)?;
                let source = id(fields
                    .remove("sourceId")
                    .ok_or_else(|| error("The order source is missing."))?)?;
                if !fields.is_empty() || !steps.insert(step) || !sources.insert(source) {
                    return Err(error("Order steps and sources must be distinct."));
                }
            }
        }
        _ => return Err(error("Unknown answer measure kind.")),
    }
    Ok(())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Record<'a> {
    board: String,
    #[serde(borrow)]
    source: &'a RawValue,
    #[serde(borrow)]
    policy: &'a RawValue,
}
#[derive(Deserialize)]
struct Baseline<'a> {
    #[serde(borrow)]
    baseline: &'a RawValue,
}

pub(super) struct CheckedChoiceSource {
    pub board_reference: String,
    pub board: BoardSnapshot,
    pub source: Vec<u8>,
    pub policy: FixedBoardPolicy,
}
pub(super) struct CheckedChoiceSources(BTreeMap<String, CheckedChoiceSource>);
impl CheckedChoiceSources {
    /// Both callbacks use the pack's checked map and physics. The caller must
    /// run this once at load, before it permits selection of any option.
    pub fn check(
        raw: &RawValue,
        level_type: LevelType,
        choose: Option<&ChoosePuzzle>,
        boards: &BTreeMap<String, BoardSnapshot>,
        mut check_board_tokens: impl FnMut(&RawValue) -> Result<(), PathError>,
        mut validate: impl FnMut(&[u8], &FixedBoardPolicy, &BoardSnapshot) -> Result<(), PathError>,
    ) -> Result<Self, PathError> {
        if raw.get().len() > POLICY_LIMIT || level_type != LevelType::Choose {
            return Err(error("Option sources require a bounded Choose policy."));
        }
        let choose = choose.ok_or_else(|| error("The Choose contract is missing."))?;
        let options: BTreeSet<_> = choose.options.iter().collect();
        if options.iter().any(|id| id.is_empty())
            || !(3..=4).contains(&options.len())
            || options.len() != choose.options.len()
            || !options.contains(&choose.correct)
            || options != choose.simulate.keys().collect()
        {
            return Err(error("The Choose options and simulations differ."));
        }
        let UniqueMap(rows) = unique_map(raw.get().as_bytes(), 4).map_err(error)?;
        if options != rows.keys().collect() {
            return Err(error(
                "Option sources must cover exactly the declared choices.",
            ));
        }
        let mut out = BTreeMap::new();
        for (id, raw) in rows {
            let row: Record<'_> = serde_json::from_slice(raw.get().as_bytes()).map_err(error)?;
            if row.board != choose.simulate[&id].board.board
                || row.source.get().len() > SOURCE_LIMIT
            {
                return Err(error("The option board reference or source bound differs."));
            }
            let board = boards
                .get(&row.board)
                .ok_or_else(|| error("The sealed option board is missing."))?;
            let baseline: Baseline<'_> =
                serde_json::from_slice(row.policy.get().as_bytes()).map_err(error)?;
            check_board_tokens(baseline.baseline)?;
            let policy: FixedBoardPolicy =
                serde_json::from_slice(row.policy.get().as_bytes()).map_err(error)?;
            if &policy.baseline != board {
                return Err(error("The option policy differs from its sealed board."));
            }
            validate(row.source.get().as_bytes(), &policy, board)?;
            out.insert(
                id,
                CheckedChoiceSource {
                    board_reference: row.board,
                    board: board.clone(),
                    source: row.source.get().as_bytes().to_vec(),
                    policy,
                },
            );
        }
        Ok(Self(out))
    }
    pub fn get(&self, option: &str) -> Result<&CheckedChoiceSource, PathError> {
        self.0
            .get(option)
            .ok_or_else(|| error("The selected option is not in this pack."))
    }
}
