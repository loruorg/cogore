//! Private byte bridge. Only the build-owned worker loader constructs this host.
use super::{
    host::{Detail, PathHost},
    input::PreparationTarget,
    loader::{DeploymentAuthority, ModuleAssets, TrustedPathPack},
};
use cogore_content::path::{PathError, PathId, PhysicsHash, decode_path_integer_json};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
const META_LIMIT: usize = 64 * 1024;
// Core + three resources + policies + four module files + resource metadata.
const PAYLOAD_LIMIT: usize = (32 + 3 * 2 + 8 + 4 * 2) * 1024 * 1024 + META_LIMIT;
fn error(message: impl std::fmt::Display) -> PathError {
    PathError::at("pathBrowser", message.to_string())
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Authority {
    manifest_sha256: PhysicsHash,
    modules: ModuleAssets,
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
pub(super) struct BrowserPathHost {
    pack: TrustedPathPack,
    host: PathHost,
}
impl BrowserPathHost {
    pub fn new(
        authority_json: &[u8],
        manifest: &[u8],
        index_json: &[u8],
        payload: &[u8],
        generation: u32,
    ) -> Result<Self, PathError> {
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
        if index.schema != 1 || index.assets.len() != 10 {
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
        let checked = DeploymentAuthority::new(authority.manifest_sha256, authority.modules)?;
        let mut used = BTreeSet::new();
        let pack = TrustedPathPack::load(&checked, manifest, |asset, limit| {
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
        Ok(Self {
            pack,
            host: PathHost::new(u64::from(generation)),
        })
    }
    pub fn select_level(&self, id: &str) -> Result<(), PathError> {
        if !self.pack.contains_level(id) {
            return Err(error("The selected Path level is not in this pack."));
        }
        Ok(())
    }
    pub fn open(
        &mut self,
        level: &str,
        request: &[u8],
        path_set: &str,
    ) -> Result<Vec<u8>, PathError> {
        let set = PathId::new(path_set).map_err(error)?;
        let run = self
            .pack
            .prepare(level, request, PreparationTarget::OpenSet(&set))?;
        self.host.open(run)
    }
    pub fn run(&self, level: &str, request: &[u8], detail: &str) -> Result<Vec<u8>, PathError> {
        let detail = match detail {
            "full" => Detail::Full,
            "summary" => Detail::Summary,
            _ => return Err(error("The Path detail is invalid.")),
        };
        let run = self
            .pack
            .prepare(level, request, PreparationTarget::FullRun)?;
        PathHost::run(&run, detail)
    }
    pub fn command(&mut self, raw: &[u8]) -> Result<Vec<u8>, PathError> {
        self.host.command(raw)
    }
}
