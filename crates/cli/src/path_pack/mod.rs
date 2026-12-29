//! Local Path asset preparation. This does not grant content publication.
//!
//! The checked native engine validates resources and source semantics. A later
//! writer must also prove reference, naive, blank, alternative and par checks,
//! then pass these exact module bytes through the build registry closure check.
//! No command or file writer calls this module until those gates are complete.
mod author;
mod encode;
pub mod publish;
pub use author::{PathAuthorFixtures, ValidatedPathAuthorPack};
mod grade;
pub use grade::{PathGrade, PathGrader};

use crate::Result;
use cogore_content::{
    CorePack, PackAsset, PackManifest, PathCapability, PathModuleAssets, PathPackResources,
    path::{PathError, PhysicsHash, PhysicsVersion},
    sha256,
};
use cogore_sim::labs::path::{CheckedPathPack, PathDeployment};
use std::collections::{BTreeMap, BTreeSet};

const META_LIMIT: usize = 64 * 1024;
const RESOURCE_LIMIT: usize = 2 * 1024 * 1024;
const POLICY_LIMIT: usize = 8 * 1024 * 1024;

/// Trusted author/build inputs, never a player request or imported saved board.
/// Original source values come from each authored level's raw `lab.source` slice.
pub struct PathDraftInput<'a> {
    pub core: &'a CorePack,
    pub original_sources: &'a BTreeMap<String, Vec<u8>>,
    pub catalog_version: PhysicsVersion,
    pub physics: &'a [u8],
    pub parts_extension: &'a [u8],
    pub part_map: &'a [u8],
    pub board_policies: &'a [u8],
    pub modules: PathModuleAssets,
    pub module_bytes: &'a BTreeMap<String, Vec<u8>>,
}

/// Immutable native-checked draft. It has no publication or registry writer.
pub struct DraftPathPack {
    manifest: PackManifest,
    manifest_bytes: Vec<u8>,
    files: BTreeMap<String, Vec<u8>>,
    native: CheckedPathPack,
}

fn module_rows(modules: &PathModuleAssets) -> impl Iterator<Item = &PackAsset> {
    [
        &modules.core_js,
        &modules.core_wasm,
        &modules.labs_js,
        &modules.labs_wasm,
    ]
    .into_iter()
    .chain(
        modules
            .grade
            .iter()
            .flat_map(|grade| [&grade.js, &grade.wasm]),
    )
}

fn insert(
    files: &mut BTreeMap<String, Vec<u8>>,
    path: String,
    bytes: &[u8],
    limit: usize,
) -> Result<PackAsset> {
    if bytes.is_empty() || bytes.len() > limit || files.contains_key(&path) {
        return Err("An asset is empty, too large, or has a repeated path.".into());
    }
    let asset = PackAsset {
        path: path.clone(),
        sha256: sha256(bytes),
        bytes: bytes.len() as u64,
    };
    let mut copy = Vec::new();
    copy.try_reserve_exact(bytes.len())?;
    copy.extend_from_slice(bytes);
    files.insert(path, copy);
    Ok(asset)
}

impl DraftPathPack {
    pub fn prepare(input: PathDraftInput<'_>) -> Result<Self> {
        let version = &input.core.content_version;
        if version.is_empty()
            || version.len() > 128
            || !version
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
            || matches!(version.as_str(), "." | "..")
        {
            return Err("The draft content version is not a safe folder name.".into());
        }
        if input.core.schema != 1 || input.core.sim_version != cogore_sim::SIM_VERSION {
            return Err("The draft core schema or simulator version differs.".into());
        }
        // Concepts have no BuiltLevel par or checked policy entry in the loader.
        // Reject them until their full author/runtime contract is implemented.
        if input.core.concepts.values().any(|v| {
            matches!(
                v.mini_board.spec.lab,
                Some(cogore_content::LabSpec::Path { .. })
            )
        }) {
            return Err("A Path concept needs its checked author and runtime adapter.".into());
        }
        cogore_sim::resources::Resources::validate_pack(input.core)?;
        let core_bytes = encode::encode_core(input.core, input.original_sources)?;
        // Check the actual bytes too. A typed check alone cannot prove that the
        // next native reader preserves the exact mixed-pack resource values.
        let decoded: CorePack = serde_json::from_slice(&core_bytes)?;
        cogore_sim::resources::Resources::validate_pack(&decoded)?;
        let mut files = BTreeMap::new();
        let core = insert(
            &mut files,
            format!("{version}/core.json"),
            &core_bytes,
            encode::CORE_LIMIT,
        )?;
        let physics = insert(
            &mut files,
            format!("{version}/physics.json"),
            input.physics,
            RESOURCE_LIMIT,
        )?;
        let parts_extension = insert(
            &mut files,
            format!("{version}/parts.json"),
            input.parts_extension,
            RESOURCE_LIMIT,
        )?;
        let part_map = insert(
            &mut files,
            format!("{version}/part-map.json"),
            input.part_map,
            RESOURCE_LIMIT,
        )?;
        let board_policies = insert(
            &mut files,
            format!("{version}/board-policies.json"),
            input.board_policies,
            POLICY_LIMIT,
        )?;
        let mut module_paths = BTreeSet::new();
        for row in module_rows(&input.modules) {
            if !module_paths.insert(&row.path) {
                return Err("Module paths must be distinct.".into());
            }
            let bytes = input
                .module_bytes
                .get(&row.path)
                .ok_or("A module file is missing.")?;
            let actual = insert(&mut files, row.path.clone(), bytes, RESOURCE_LIMIT)?;
            if actual.bytes != row.bytes || actual.sha256 != row.sha256 {
                return Err("A module differs from its fixed build descriptor.".into());
            }
        }
        if input.module_bytes.len() != module_paths.len() {
            return Err("The module file set has an undeclared asset.".into());
        }
        let resources = PathPackResources {
            schema: 1,
            capability: PathCapability::V1,
            content_version: version.clone(),
            sim_version: input.core.sim_version.clone(),
            core: core.clone(),
            catalog_version: input.catalog_version,
            physics,
            parts_extension,
            part_map,
            board_policies,
            modules: input.modules.clone(),
        };
        let resource_bytes = encode::bounded_json(&resources, META_LIMIT)?;
        let path = insert(
            &mut files,
            format!("{version}/path.json"),
            &resource_bytes,
            META_LIMIT,
        )?;
        let manifest = PackManifest {
            schema: 1,
            content_version: version.clone(),
            sim_version: input.core.sim_version.clone(),
            core,
            locales: BTreeMap::new(),
            path: Some(path),
        };
        let manifest_bytes = encode::bounded_json(&manifest, META_LIMIT)?;
        let deployment =
            PathDeployment::from_build(PhysicsHash::new(sha256(&manifest_bytes))?, input.modules)?;
        let mut read_paths = BTreeSet::new();
        let native = deployment.load(&manifest_bytes, |asset, limit| {
            let bytes = files
                .get(&asset.path)
                .ok_or_else(|| PathError::at("draft", "An asset is missing."))?;
            if bytes.len() > limit {
                return Err(PathError::at("draft", "An asset exceeds its read bound."));
            }
            read_paths.insert(asset.path.clone());
            let mut copy = Vec::new();
            copy.try_reserve_exact(bytes.len())
                .map_err(|_| PathError::at("draft", "Asset storage is unavailable."))?;
            copy.extend_from_slice(bytes);
            Ok(copy)
        })?;
        if read_paths.len() != files.len() {
            return Err("The native loader did not check the complete draft asset set.".into());
        }
        Ok(Self {
            manifest,
            manifest_bytes,
            files,
            native,
        })
    }

    pub fn manifest(&self) -> &PackManifest {
        &self.manifest
    }
    pub fn manifest_bytes(&self) -> &[u8] {
        &self.manifest_bytes
    }
    pub fn files(&self) -> &BTreeMap<String, Vec<u8>> {
        &self.files
    }
    pub fn native(&self) -> &CheckedPathPack {
        &self.native
    }
}

#[cfg(test)]
mod tests;
