//! Shared closed build bootstrap. The exact module and resource closure is checked.
use cogore_content::{
    PathModuleAssets,
    path::{PathError, PhysicsHash, decode_path_integer_json},
};
use cogore_sim::labs::path::{CheckedPathPack, PathDeployment};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
const META_LIMIT: usize = 64 * 1024;
const PAYLOAD_LIMIT: usize = (32 + 3 * 2 + 8 + 4 * 2) * 1024 * 1024 + META_LIMIT;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Authority {
    manifest_sha256: PhysicsHash,
    modules: PathModuleAssets,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Index {
    schema: u32,
    assets: Vec<Asset>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Asset {
    path: String,
    start: usize,
    bytes: usize,
}
fn error(message: impl std::fmt::Display) -> PathError {
    PathError::at("pathBrowser", message.to_string())
}

pub(crate) fn checked_pack(
    authority_json: &[u8],
    manifest: &[u8],
    index_json: &[u8],
    payload: &[u8],
    generation: u32,
) -> Result<CheckedPathPack, PathError> {
    if generation == 0
        || authority_json.len() > META_LIMIT
        || manifest.len() > META_LIMIT
        || index_json.len() > META_LIMIT
        || payload.len() > PAYLOAD_LIMIT
    {
        return Err(error("The browser bootstrap exceeds its bound."));
    }
    let authority: Authority = decode_path_integer_json(authority_json)?;
    let index: Index = decode_path_integer_json(index_json)?;
    if index.schema != 1
        || index.assets.len()
            != if authority.modules.grade.is_some() {
                12
            } else {
                10
            }
    {
        return Err(error("The exact Path asset closure is required."));
    }
    let mut files = BTreeMap::new();
    let mut end = 0usize;
    for asset in index.assets {
        if asset.start != end || asset.bytes == 0 {
            return Err(error("An asset range is empty or not contiguous."));
        }
        end = end
            .checked_add(asset.bytes)
            .filter(|end| *end <= payload.len())
            .ok_or_else(|| error("An asset range exceeds the payload."))?;
        if files.insert(asset.path, asset.start..end).is_some() {
            return Err(error("An asset path is repeated."));
        }
    }
    if end != payload.len() {
        return Err(error("The payload contains unbound bytes."));
    }
    let checked = PathDeployment::from_build(authority.manifest_sha256, authority.modules)?;
    let mut used = BTreeSet::new();
    let pack = checked.load(manifest, |asset, limit| {
        let range = files
            .get(&asset.path)
            .ok_or_else(|| error("A required asset is missing."))?;
        if range.len() > limit {
            return Err(error("An asset exceeds its checked byte limit."));
        }
        used.insert(asset.path.clone());
        let mut bytes = Vec::new();
        bytes
            .try_reserve_exact(range.len())
            .map_err(|_| error("Asset storage is unavailable."))?;
        bytes.extend_from_slice(&payload[range.clone()]);
        Ok(bytes)
    })?;
    if used.len() != files.len() {
        return Err(error("The payload contains an unused asset."));
    }
    Ok(pack)
}
