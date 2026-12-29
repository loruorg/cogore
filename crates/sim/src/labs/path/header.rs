//! Generated from shared content header fields. Run python3 tools/path-header-fields.py --check before use.
//! Other lab bodies remain raw; the deployment pack validator owns their model rules.
use cogore_content::path::PathError;
use cogore_content::*;
use serde::{Deserialize, Deserializer, de};
use serde_json::value::RawValue;
use std::collections::BTreeMap;
/// Fluid traffic in a Path header. A valid Path level has no class; test
/// packs can carry classes. Each class stays one JSON value, so its canonical
/// identity bytes equal the shared typed record (sorted keys, same values)
/// without the large fluid traffic decoder in the 2 MiB Path module.
#[derive(Clone, Debug, Default, serde::Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct PathTraffic {
    pub classes: Vec<serde_json::Value>,
    pub primary_class: String,
}
/// A non-Path level in the same pack: only its ID and lab kind are read.
#[derive(Deserialize)]
pub(super) struct OtherLevel {
    pub id: String,
    #[serde(default, deserialize_with = "raw_lab", rename = "lab")]
    _lab: Option<Box<RawValue>>,
}
fn raw_lab<'de, D: Deserializer<'de>>(decoder: D) -> Result<Option<Box<RawValue>>, D::Error> {
    let lab = Option::<Box<RawValue>>::deserialize(decoder)?;
    if let Some(raw) = &lab {
        #[derive(Deserialize)]
        struct Kind {
            kind: String,
        }
        let probe: Kind = serde_json::from_str(raw.get()).map_err(de::Error::custom)?;
        if !matches!(
            probe.kind.as_str(),
            "path" | "workQueue" | "tx" | "raft" | "clock"
        ) {
            return Err(de::Error::custom("The unrelated lab kind is unknown."));
        }
    }
    Ok(lab)
}
#[derive(Clone, Debug, serde::Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct LevelInput {
    pub level: Header,
    pub board: BoardSnapshot,
    #[serde(with = "cogore_content::seed")]
    pub seed: u64,
    #[serde(default)]
    pub options: crate::SimOptions,
    #[serde(default)]
    pub answer: Option<PlayerAnswer>,
    #[serde(default)]
    pub checkpoints: Vec<BoardCheckpoint>,
    #[serde(default)]
    pub lab: Option<()>,
    #[serde(default)]
    pub par: Option<ParValues>,
}
#[derive(Clone, Debug, serde::Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Header {
    pub id: String,
    pub slug: String,
    pub world: World,
    #[serde(default, skip_serializing_if = "cogore_content::Span::is_region")]
    pub span: cogore_content::Span,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "cogore_content::link_physics::present"
    )]
    pub geo: Option<cogore_content::GeoMode>,
    pub order: u32,
    #[serde(rename = "type")]
    pub level_type: LevelType,
    pub difficulty: u8,
    pub concepts: Vec<String>,
    pub price_table: String,
    pub sim_version: String,
    #[serde(with = "cogore_content::seed")]
    pub seed: u64,
    pub time: TimeSpec,
    pub traffic: PathTraffic,
    pub limits: Limits,
    pub targets: Vec<Target>,
    #[serde(default)]
    pub events: Vec<Event>,
    pub given: BoardSnapshot,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tune_controls: Option<Box<RawValue>>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub replication_timing: BTreeMap<String, cogore_content::ReplicaTiming>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub isolation_rules: Vec<cogore_content::IsolationRule>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub region_rtt: Vec<RegionRtt>,
    pub stars: Stars,
    pub reference: BoardReference,
    pub naive: BoardReference,
    #[serde(default)]
    pub alternatives: Vec<BoardReference>,
    #[serde(default, deserialize_with = "raw_lab")]
    pub lab: Option<Box<RawValue>>,
    #[serde(default)]
    pub estimate: Option<EstimatePuzzle>,
    #[serde(default)]
    pub order_puzzle: Option<OrderPuzzle>,
    #[serde(default)]
    pub choose: Option<ChoosePuzzle>,
    #[serde(default)]
    pub survive: Option<SurviveSpec>,
}
fn parse(bytes: &[u8]) -> Result<Header, PathError> {
    serde_json::from_slice(bytes).map_err(|error| PathError::at("level", error.to_string()))
}
pub(super) fn path_level(bytes: &[u8]) -> Result<Header, PathError> {
    let header = parse(bytes)?;
    if header.lab.is_some() {
        return Err(PathError::at(
            "level.lab",
            "Only the checked removed Path lab is permitted.",
        ));
    }
    Ok(header)
}
pub(super) fn other_level(bytes: &[u8]) -> Result<OtherLevel, PathError> {
    serde_json::from_slice(bytes).map_err(|error| PathError::at("level", error.to_string()))
}
