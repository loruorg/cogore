//! Lazy Path asset records. The checked loader establishes resource authority.
use crate::{PackAsset, path::PhysicsVersion};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema, TS)]
pub enum PathCapability {
    #[serde(rename = "path-v1")]
    V1,
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PathModuleAssets {
    pub core_js: PackAsset,
    pub core_wasm: PackAsset,
    pub labs_js: PackAsset,
    pub labs_wasm: PackAsset,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "grade_assets"
    )]
    #[schemars(with = "PathGradeModuleAssets")]
    #[ts(optional)]
    pub grade: Option<PathGradeModuleAssets>,
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
pub struct PathGradeModuleAssets {
    pub js: PackAsset,
    pub wasm: PackAsset,
}
fn grade_assets<'de, D: serde::Deserializer<'de>>(
    decoder: D,
) -> Result<Option<PathGradeModuleAssets>, D::Error> {
    PathGradeModuleAssets::deserialize(decoder).map(Some)
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PathPackResources {
    #[serde(deserialize_with = "schema_one")]
    #[schemars(extend("const" = 1))]
    #[ts(type = "1")]
    pub schema: u32,
    pub capability: PathCapability,
    pub content_version: String,
    pub sim_version: String,
    pub core: PackAsset,
    pub catalog_version: PhysicsVersion,
    pub physics: PackAsset,
    pub parts_extension: PackAsset,
    pub part_map: PackAsset,
    pub board_policies: PackAsset,
    pub modules: PathModuleAssets,
}

fn schema_one<'de, D: serde::Deserializer<'de>>(decoder: D) -> Result<u32, D::Error> {
    let version = u32::deserialize(decoder)?;
    if version != 1 {
        return Err(serde::de::Error::custom("Path resource schema must be 1."));
    }
    Ok(version)
}
