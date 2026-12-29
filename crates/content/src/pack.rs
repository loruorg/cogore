use crate::{
    BoardSnapshot, ChallengeSpec, ChallengeText, ComparisonSpec, ComparisonText, ConceptSpec,
    ConceptText, CoreBossSpec, CoreBossText, LevelSpec, LevelText, NetworkDefaults, PartCatalog,
    PriceTable, ProtocolTable,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use ts_rs::TS;

#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema, TS,
)]
#[serde(rename_all = "lowercase")]
pub enum Locale {
    En,
    Fr,
    De,
    Es,
    Pt,
    It,
    Ru,
    Tr,
    Zh,
    Ja,
    Ko,
}
impl Locale {
    pub const ALL: [Self; 11] = [
        Self::En,
        Self::Fr,
        Self::De,
        Self::Es,
        Self::Pt,
        Self::It,
        Self::Ru,
        Self::Tr,
        Self::Zh,
        Self::Ja,
        Self::Ko,
    ];
}
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PackManifest {
    pub schema: u32,
    pub content_version: String,
    pub sim_version: String,
    pub core: PackAsset,
    pub locales: BTreeMap<Locale, PackAsset>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "path_asset"
    )]
    #[schemars(with = "PackAsset")]
    #[ts(optional)]
    pub path: Option<PackAsset>,
}

fn path_asset<'de, D: serde::Deserializer<'de>>(decoder: D) -> Result<Option<PackAsset>, D::Error> {
    PackAsset::deserialize(decoder).map(Some)
}
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PackAsset {
    pub path: String,
    pub sha256: String,
    #[ts(type = "number")]
    pub bytes: u64,
}
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CorePack {
    pub schema: u32,
    pub content_version: String,
    pub sim_version: String,
    pub catalog: PartCatalog,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub work_queue_v2_catalog: Option<PartCatalog>,
    pub protocols: ProtocolTable,
    pub network: NetworkDefaults,
    pub prices: BTreeMap<String, PriceTable>,
    pub levels: BTreeMap<String, BuiltLevel>,
    pub challenges: BTreeMap<String, BuiltChallenge>,
    /// Three-stage core bosses in the challenge stage shape. Older packs have none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub bosses: Option<BTreeMap<String, BuiltBoss>>,
    pub concepts: BTreeMap<String, ConceptSpec>,
    pub comparisons: BTreeMap<String, ComparisonSpec>,
    pub daily_reserve: BTreeMap<String, BuiltLevel>,
    pub duel_pool: Vec<String>,
}
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BuiltLevel {
    pub spec: LevelSpec,
    pub par: ParValues,
    pub boards: BTreeMap<String, BoardSnapshot>,
}
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ParValues {
    pub cost_usd_month: f64,
    pub p99_ms: f64,
    pub parts: u32,
}
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BuiltChallenge {
    pub spec: ChallengeSpec,
    pub stages: BTreeMap<String, BuiltLevel>,
}
/// A core boss with the par of each stage. Its stages use the challenge stage rules:
/// a carried board adds the given items that are not on it, and the burn-in runs the
/// final stage with the burn-in seed and the burn-in events.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BuiltBoss {
    pub spec: CoreBossSpec,
    pub stages: BTreeMap<String, BuiltLevel>,
}
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LocalePack {
    pub schema: u32,
    pub content_version: String,
    pub locale: Locale,
    pub levels: BTreeMap<String, LevelText>,
    pub challenges: BTreeMap<String, ChallengeText>,
    /// Core boss texts. A locale without its own boss text uses English.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub bosses: Option<BTreeMap<String, CoreBossText>>,
    pub concepts: BTreeMap<String, ConceptText>,
    pub comparisons: BTreeMap<String, ComparisonText>,
    pub daily_reserve: BTreeMap<String, LevelText>,
}

pub fn sha256(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}
