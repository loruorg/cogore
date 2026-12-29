//! Private checked pack loader. Only deployment code can supply its authority.
use super::{
    input::{PreparationTarget, PreparedPathRun, TrustedPathRunContext},
    part_map::{FixedBoardPolicy, PathPartMap, ValidatedPathPartMap, validate_path_part_map},
    request::{check_altitude_tokens, prepare_level_request},
};
use cogore_content::{
    BoardSnapshot, Locale, NetworkDefaults, PackAsset, ParValues, PartCatalog, PhysicsCatalog,
    PriceTable, ProtocolTable,
    path::{PathError, PathId, PhysicsHash, PhysicsVersion},
};
use serde::{
    Deserialize, Deserializer, Serialize,
    de::{MapAccess, Visitor},
};
use serde_json::value::RawValue;
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt,
    ops::Range,
};

const META_LIMIT: usize = 64 * 1024;
const RESOURCE_LIMIT: usize = 2 * 1024 * 1024;
const POLICY_LIMIT: usize = 8 * 1024 * 1024;
const CORE_LIMIT: usize = 32 * 1024 * 1024;
const MODULE_TOTAL_LIMIT: usize = 8 * 1024 * 1024;
const MAX_PATH_LEVELS: usize = 1024;
fn error(value: impl fmt::Display) -> PathError {
    PathError::at("pathPack", value.to_string())
}
fn check(ok: bool, message: &str) -> Result<(), PathError> {
    if ok { Ok(()) } else { Err(error(message)) }
}
fn same_asset(a: &PackAsset, b: &PackAsset) -> bool {
    a.path == b.path && a.sha256 == b.sha256 && a.bytes == b.bytes
}
fn asset_valid(asset: &PackAsset, limit: usize) -> Result<(), PathError> {
    check(
        !asset.path.is_empty()
            && asset.path.len() <= 512
            && asset
                .path
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"_./-".contains(&b))
            && asset
                .path
                .split('/')
                .all(|part| !part.is_empty() && part != "." && part != "..")
            && (1..=limit as u64).contains(&asset.bytes)
            && asset.sha256.len() == 64
            && asset
                .sha256
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)),
        "The asset descriptor is invalid or exceeds its bound.",
    )
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ModuleAssets {
    pub core_js: PackAsset,
    pub core_wasm: PackAsset,
    pub labs_js: PackAsset,
    pub labs_wasm: PackAsset,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub grade: Option<cogore_content::PathGradeModuleAssets>,
}
// Both trusted build and raw pack records have the same closed module wire.
// Share its decoder, then keep all authority checks in this private loader.
impl<'de> Deserialize<'de> for ModuleAssets {
    fn deserialize<D: Deserializer<'de>>(decoder: D) -> Result<Self, D::Error> {
        let modules = cogore_content::PathModuleAssets::deserialize(decoder)?;
        Ok(Self {
            core_js: modules.core_js,
            core_wasm: modules.core_wasm,
            labs_js: modules.labs_js,
            labs_wasm: modules.labs_wasm,
            grade: modules.grade,
        })
    }
}
impl ModuleAssets {
    fn rows(&self) -> impl Iterator<Item = &PackAsset> {
        [
            &self.core_js,
            &self.core_wasm,
            &self.labs_js,
            &self.labs_wasm,
        ]
        .into_iter()
        .chain(self.grade.iter().flat_map(|grade| [&grade.js, &grade.wasm]))
    }
    fn validate(&self) -> Result<(), PathError> {
        let mut total = 0u64;
        let mut paths = BTreeSet::new();
        for row in self.rows() {
            asset_valid(row, RESOURCE_LIMIT)?;
            check(
                paths.insert(&row.path),
                "Module asset paths must be distinct.",
            )?;
            total = total
                .checked_add(row.bytes)
                .ok_or_else(|| error("Module bytes overflowed."))?;
        }
        check(
            total <= MODULE_TOTAL_LIMIT as u64,
            "The module closure exceeds 8 MiB.",
        )?;
        check(
            self.core_js.path.ends_with(".js")
                && self.labs_js.path.ends_with(".js")
                && self.core_wasm.path.ends_with(".wasm")
                && self.labs_wasm.path.ends_with(".wasm")
                && self.grade.as_ref().is_none_or(|grade| {
                    grade.js.path.ends_with(".js") && grade.wasm.path.ends_with(".wasm")
                }),
            "A module slot has the wrong file type.",
        )
    }
    fn agrees(&self, other: &Self) -> bool {
        self.grade.is_some() == other.grade.is_some()
            && self.rows().zip(other.rows()).all(|(a, b)| same_asset(a, b))
    }
}

/// This type has no wire decoder. The app build or configured native deployment
/// supplies the expected digest and the module closure checked by the build tool.
pub(super) struct DeploymentAuthority {
    manifest_sha256: PhysicsHash,
    modules: ModuleAssets,
}
impl DeploymentAuthority {
    pub fn new(manifest_sha256: PhysicsHash, modules: ModuleAssets) -> Result<Self, PathError> {
        modules.validate()?;
        Ok(Self {
            manifest_sha256,
            modules,
        })
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Manifest {
    schema: u32,
    content_version: String,
    sim_version: String,
    core: PackAsset,
    locales: BTreeMap<Locale, PackAsset>,
    path: PackAsset,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct PathPackResources {
    schema: u32,
    capability: String,
    content_version: String,
    sim_version: String,
    core: PackAsset,
    catalog_version: PhysicsVersion,
    physics: PackAsset,
    parts_extension: PackAsset,
    part_map: PackAsset,
    board_policies: PackAsset,
    modules: ModuleAssets,
}

/// Duplicate keys must fail before a map can discard one authority record.
struct UniqueMap<T>(BTreeMap<String, T>);
impl<'de, T: Deserialize<'de>> Deserialize<'de> for UniqueMap<T> {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct Rows<T>(std::marker::PhantomData<T>);
        impl<'de, T: Deserialize<'de>> Visitor<'de> for Rows<T> {
            type Value = UniqueMap<T>;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a bounded object with unique keys")
            }
            fn visit_map<A: MapAccess<'de>>(self, mut rows: A) -> Result<Self::Value, A::Error> {
                let mut values = BTreeMap::new();
                while let Some((key, value)) = rows.next_entry::<String, T>()? {
                    if values.len() >= MAX_PATH_LEVELS || values.insert(key, value).is_some() {
                        return Err(serde::de::Error::custom(
                            "Repeated key or too many records.",
                        ));
                    }
                }
                Ok(UniqueMap(values))
            }
        }
        d.deserialize_map(Rows(std::marker::PhantomData))
    }
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct BuiltLevel<'a> {
    #[serde(borrow)]
    spec: &'a RawValue,
    par: ParValues,
    #[serde(borrow)]
    boards: UniqueMap<&'a RawValue>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct BuiltChallenge<'a> {
    // Stage levels are read below. The Path module skips the typed challenge record.
    #[serde(rename = "spec")]
    _spec: serde::de::IgnoredAny,
    #[serde(borrow)]
    stages: UniqueMap<BuiltLevel<'a>>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Core<'a> {
    schema: u32,
    content_version: String,
    sim_version: String,
    catalog: PartCatalog,
    // Only grade data reads protocols and network (GradeCore below).
    #[serde(default)]
    #[serde(rename = "workQueueV2Catalog")]
    _work_queue_v2_catalog: Option<serde::de::IgnoredAny>,
    #[serde(rename = "protocols")]
    _protocols: serde::de::IgnoredAny,
    #[serde(rename = "network")]
    _network: serde::de::IgnoredAny,
    prices: BTreeMap<String, PriceTable>,
    #[serde(borrow)]
    levels: UniqueMap<BuiltLevel<'a>>,
    #[serde(borrow)]
    challenges: UniqueMap<BuiltChallenge<'a>>,
    // The Path module never reads concept pages or comparisons. The manifest
    // digest already binds these bytes, so the module skips their typed form
    // (a full LevelSpec and every lab codec) to stay under its 2 MiB bound.
    #[serde(rename = "concepts")]
    _concepts: serde::de::IgnoredAny,
    #[serde(rename = "comparisons")]
    _comparisons: serde::de::IgnoredAny,
    #[serde(borrow)]
    daily_reserve: UniqueMap<BuiltLevel<'a>>,
    #[serde(rename = "duelPool")]
    _duel_pool: Vec<String>,
}
/// The typed resources that only a grade reads.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct GradeCore {
    protocols: ProtocolTable,
    network: NetworkDefaults,
}
#[derive(Deserialize)]
struct LabProbe<'a> {
    #[serde(borrow)]
    lab: Option<&'a RawValue>,
}
#[derive(Deserialize)]
struct KindProbe {
    kind: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PathLab<'a> {
    kind: String,
    #[serde(borrow)]
    source: &'a RawValue,
}
#[derive(Deserialize)]
struct GivenProbe<'a> {
    #[serde(borrow)]
    given: &'a RawValue,
}
#[derive(Deserialize)]
struct BaselineProbe<'a> {
    #[serde(borrow)]
    baseline: &'a RawValue,
}
fn check_board_tokens(map: &ValidatedPathPartMap, board: &RawValue) -> Result<(), PathError> {
    check_altitude_tokens(board, |part_type| {
        Ok(match &map.mapping(part_type)?.altitude {
            super::part_map::AltitudeSource::Property { key } => Some(key.as_str()),
            super::part_map::AltitudeSource::Fixed { .. } => None,
        })
    })
}
struct LevelRecord {
    header: Range<usize>,
    lab: Range<usize>,
    source: Range<usize>,
    par: ParValues,
    policy: FixedBoardPolicy,
    choices: Option<super::choice_sources::CheckedChoiceSources>,
    answer_measure: Option<Box<RawValue>>,
    build: Option<super::build_choice::BuildChoices>,
}

pub(super) struct GradeData {
    pub header: super::header::Header,
    pub par: ParValues,
    pub resources: crate::resources::Resources,
    pub boards: BTreeMap<String, BoardSnapshot>,
    pub manifest_sha256: PhysicsHash,
    pub answer_measure: Option<super::answer_measure::AnswerMeasure>,
    pub build: Option<super::build_choice::BuildChoices>,
    /// The round C1 scenario of the level source, if any.
    pub scenario: Option<cogore_content::path::PathScenario>,
}

pub(super) struct TrustedPathPack {
    manifest_sha256: PhysicsHash,
    core_bytes: Box<[u8]>,
    resources: PathPackResources,
    map: ValidatedPathPartMap,
    levels: BTreeMap<String, LevelRecord>,
}
fn read(
    asset: &PackAsset,
    limit: usize,
    fetch: &mut impl FnMut(&PackAsset, usize) -> Result<Vec<u8>, PathError>,
) -> Result<Vec<u8>, PathError> {
    asset_valid(asset, limit)?;
    let bytes = fetch(asset, limit)?;
    check(
        bytes.len() == asset.bytes as usize
            && bytes.len() <= limit
            && cogore_content::sha256(&bytes) == asset.sha256,
        "Asset bytes do not match their checked descriptor.",
    )?;
    Ok(bytes)
}
fn json<T: serde::de::DeserializeOwned>(bytes: &[u8]) -> Result<T, PathError> {
    serde_json::from_slice(bytes).map_err(error)
}
fn range(parent: &[u8], child: &str) -> Result<Range<usize>, PathError> {
    let start = (child.as_ptr() as usize)
        .checked_sub(parent.as_ptr() as usize)
        .ok_or_else(|| error("The source is not part of the checked core bytes."))?;
    let end = start
        .checked_add(child.len())
        .ok_or_else(|| error("The source range overflowed."))?;
    check(
        end <= parent.len() && parent[start..end] == *child.as_bytes(),
        "The source is not part of the checked core bytes.",
    )?;
    Ok(start..end)
}
fn header_bytes(
    core: &[u8],
    header: &Range<usize>,
    lab: &Range<usize>,
) -> Result<Vec<u8>, PathError> {
    check(
        header.start <= lab.start && lab.end <= header.end && header.len() <= RESOURCE_LIMIT,
        "The level header or lab range is invalid.",
    )?;
    let mut bytes = Vec::new();
    bytes
        .try_reserve_exact(header.len())
        .map_err(|_| error("Header storage is unavailable."))?;
    bytes.extend_from_slice(&core[header.start..lab.start]);
    bytes.extend_from_slice(b"null");
    bytes.extend_from_slice(&core[lab.end..header.end]);
    Ok(bytes)
}
// Replace only the checked board value. Keep all other original header tokens.
fn header_with_given(header: &[u8], board: &BoardSnapshot) -> Result<Vec<u8>, PathError> {
    let given: GivenProbe<'_> = serde_json::from_slice(header).map_err(error)?;
    let given = range(header, given.given.get())?;
    let board = super::identity::canonical_bytes(board, RESOURCE_LIMIT)?;
    let size = header
        .len()
        .checked_sub(given.len())
        .and_then(|n| n.checked_add(board.len()))
        .ok_or_else(|| error("The option header size overflowed."))?;
    check(
        size <= RESOURCE_LIMIT,
        "The option header exceeds its byte limit.",
    )?;
    let mut bytes = Vec::new();
    bytes
        .try_reserve_exact(size)
        .map_err(|_| error("Header storage is unavailable."))?;
    bytes.extend_from_slice(&header[..given.start]);
    bytes.extend_from_slice(&board);
    bytes.extend_from_slice(&header[given.end..]);
    Ok(bytes)
}
impl TrustedPathPack {
    pub fn load(
        authority: &DeploymentAuthority,
        manifest_bytes: &[u8],
        mut fetch: impl FnMut(&PackAsset, usize) -> Result<Vec<u8>, PathError>,
    ) -> Result<Self, PathError> {
        check(
            manifest_bytes.len() <= META_LIMIT
                && cogore_content::sha256(manifest_bytes) == authority.manifest_sha256.as_str(),
            "The manifest does not match deployment authority.",
        )?;
        let manifest: Manifest = json(manifest_bytes)?;
        check(
            manifest.schema == 1 && manifest.sim_version == crate::SIM_VERSION,
            "The manifest schema or simulator version differs.",
        )?;
        let resources: PathPackResources = json(&read(&manifest.path, META_LIMIT, &mut fetch)?)?;
        check(
            resources.schema == 1
                && resources.capability == "path-v1"
                && resources.content_version == manifest.content_version
                && resources.sim_version == manifest.sim_version
                && same_asset(&resources.core, &manifest.core),
            "The Path resource identity differs from the manifest.",
        )?;
        resources.modules.validate()?;
        check(
            resources.modules.agrees(&authority.modules),
            "The module closure differs from deployment authority.",
        )?;
        let mut paths = BTreeSet::new();
        for descriptor in [
            &manifest.path,
            &manifest.core,
            &resources.physics,
            &resources.parts_extension,
            &resources.part_map,
            &resources.board_policies,
        ]
        .into_iter()
        .chain(resources.modules.rows())
        .chain(manifest.locales.values())
        {
            check(
                paths.insert(&descriptor.path),
                "Resource asset paths must be distinct.",
            )?;
            asset_valid(descriptor, CORE_LIMIT)?;
        }
        // Verify module bytes from the build-approved closure. Do not run or parse
        // arbitrary JavaScript here. The browser uses its generated import registry.
        for descriptor in resources.modules.rows() {
            read(descriptor, RESOURCE_LIMIT, &mut fetch)?;
        }
        let core_bytes = read(&manifest.core, CORE_LIMIT, &mut fetch)?.into_boxed_slice();
        let core: Core<'_> = serde_json::from_slice(&core_bytes).map_err(error)?;
        check(
            core.schema == 1
                && core.content_version == manifest.content_version
                && core.sim_version == manifest.sim_version,
            "The core identity differs from the manifest.",
        )?;
        // This fixed build digest covers the complete typed catalog, with all
        // defaults. The player and pack cannot choose this expected identity.
        check(
            cogore_content::sha256(&serde_json::to_vec(&core.catalog).map_err(error)?)
                == include_str!(concat!(env!("OUT_DIR"), "/catalog-sha256.txt")),
            "The fixed base catalog differs.",
        )?;
        let physics_bytes = read(&resources.physics, RESOURCE_LIMIT, &mut fetch)?;
        let physics =
            PhysicsCatalog::parse_json(std::str::from_utf8(&physics_bytes).map_err(error)?)
                .map_err(error)?;
        let extension: PartCatalog = json(&read(
            &resources.parts_extension,
            RESOURCE_LIMIT,
            &mut fetch,
        )?)?;
        let part_map =
            PathPartMap::parse_json(&read(&resources.part_map, RESOURCE_LIMIT, &mut fetch)?)?;
        let map = validate_path_part_map(
            &part_map,
            &core.catalog,
            &extension,
            &resources.catalog_version,
            &physics,
        )?;
        let policy_bytes = read(&resources.board_policies, POLICY_LIMIT, &mut fetch)?;
        let UniqueMap(raw_policies): UniqueMap<&RawValue> =
            serde_json::from_slice(&policy_bytes).map_err(error)?;
        let mut policies = BTreeMap::new();
        for (id, raw) in raw_policies {
            let (policy, answer_measure) =
                super::choice_sources::split_answer_measure(raw.get().as_bytes())?;
            let (base_policy, choices) = super::choice_sources::split_policy(&policy)?;
            let (base_policy, build) = super::choice_sources::split_field(&base_policy, "build")?;
            let build = build
                .map(|raw| {
                    serde_json::from_slice::<super::build_choice::BuildChoices>(
                        raw.get().as_bytes(),
                    )
                    .map_err(error)
                })
                .transpose()?;
            let probe: BaselineProbe<'_> = serde_json::from_slice(&base_policy).map_err(error)?;
            check_board_tokens(&map, probe.baseline)?;
            policies.insert(
                id,
                (
                    serde_json::from_slice::<FixedBoardPolicy>(&base_policy).map_err(error)?,
                    choices,
                    answer_measure,
                    build,
                ),
            );
        }
        let mut levels = BTreeMap::new();
        let mut seen_ids = BTreeSet::new();
        let mut accept = |level: &BuiltLevel<'_>, key: Option<&str>| -> Result<(), PathError> {
            let probe: LabProbe<'_> =
                serde_json::from_slice(level.spec.get().as_bytes()).map_err(error)?;
            let Some(lab) = probe.lab else {
                let typed = super::header::other_level(level.spec.get().as_bytes())?;
                check(
                    key.is_none_or(|key| key == typed.id) && seen_ids.insert(typed.id),
                    "A level key is different or repeated.",
                )?;
                return Ok(());
            };
            let kind: KindProbe = serde_json::from_slice(lab.get().as_bytes()).map_err(error)?;
            if kind.kind != "path" {
                let typed = super::header::other_level(level.spec.get().as_bytes())?;
                check(
                    key.is_none_or(|key| key == typed.id) && seen_ids.insert(typed.id),
                    "A level key is different or repeated.",
                )?;
                return Ok(());
            }
            let lab_value: PathLab<'_> =
                serde_json::from_slice(lab.get().as_bytes()).map_err(error)?;
            check(lab_value.kind == "path", "The selected lab kind differs.")?;
            let given: GivenProbe<'_> =
                serde_json::from_slice(level.spec.get().as_bytes()).map_err(error)?;
            check_board_tokens(&map, given.given)?;
            #[derive(Deserialize)]
            struct ChoiceMap<'a> {
                #[serde(borrow, rename = "simulate")]
                _simulate: UniqueMap<&'a RawValue>,
            }
            #[derive(Deserialize)]
            struct ChoiceProbe<'a> {
                #[serde(borrow, rename = "choose")]
                _choose: Option<ChoiceMap<'a>>,
            }
            // Check escaped aliases before a typed consequence map can discard a key.
            let _: ChoiceProbe<'_> =
                serde_json::from_slice(level.spec.get().as_bytes()).map_err(error)?;
            let header = range(&core_bytes, level.spec.get())?;
            let lab_range = range(&core_bytes, lab.get())?;
            let source = range(&core_bytes, lab_value.source.get())?;
            let header_value = header_bytes(&core_bytes, &header, &lab_range)?;
            let typed = super::header::path_level(&header_value)?;
            check(
                key.is_none_or(|key| key == typed.id) && seen_ids.insert(typed.id.clone()),
                "A Path level key is different or repeated.",
            )?;
            check(
                levels.len() < MAX_PATH_LEVELS,
                "The pack has too many Path levels.",
            )?;
            let prices = core
                .prices
                .get(&typed.price_table)
                .ok_or_else(|| error("The Path price table is missing."))?;
            check(
                prices.version == typed.price_table,
                "The Path price version differs.",
            )?;
            let (policy, raw_choices, answer_measure, build) = policies
                .remove(&typed.id)
                .ok_or_else(|| error("The exact Path board policy is missing."))?;
            // This parses the original source slice and checks every static product.
            TrustedPathRunContext::from_checked_build(
                &header_value,
                &core_bytes[source.clone()],
                Some(level.par.clone()),
                &policy,
                map.clone(),
                build.as_ref(),
            )?;
            // Keep original board tokens until all Path altitude checks finish.
            let mut boards = BTreeMap::new();
            for (reference, raw) in &level.boards.0 {
                check_board_tokens(&map, raw)?;
                boards.insert(
                    reference.clone(),
                    serde_json::from_slice(raw.get().as_bytes()).map_err(error)?,
                );
            }
            let choices = raw_choices
                .as_ref()
                .map(|raw| {
                    super::choice_sources::CheckedChoiceSources::check(
                        raw,
                        typed.level_type,
                        typed.choose.as_ref(),
                        &boards,
                        |board| check_board_tokens(&map, board),
                        |source, policy, board| {
                            let header = header_with_given(&header_value, board)?;
                            TrustedPathRunContext::from_checked_content(
                                &header,
                                source,
                                Some(level.par.clone()),
                                policy,
                                map.clone(),
                            )
                            .map(|_| ())
                        },
                    )
                })
                .transpose()?;
            levels.insert(
                typed.id,
                LevelRecord {
                    header,
                    lab: lab_range,
                    source,
                    par: level.par.clone(),
                    policy,
                    choices,
                    answer_measure,
                    build,
                },
            );
            Ok(())
        };
        for (id, level) in &core.levels.0 {
            accept(level, Some(id))?;
        }
        for (id, level) in &core.daily_reserve.0 {
            accept(level, Some(id))?;
        }
        for challenge in core.challenges.0.values() {
            for level in challenge.stages.0.values() {
                accept(level, None)?;
            }
        }
        check(
            !levels.is_empty() && policies.is_empty(),
            "Policies must match exactly the checked Path levels.",
        )?;
        Ok(Self {
            manifest_sha256: authority.manifest_sha256.clone(),
            core_bytes,
            resources,
            map,
            levels,
        })
    }
    /// The checked context of one level (with its Build choices, if any).
    pub(super) fn context(&self, level_id: &str) -> Result<TrustedPathRunContext, PathError> {
        let row = self
            .levels
            .get(level_id)
            .ok_or_else(|| error("The selected Path level is not in this pack."))?;
        let header = header_bytes(&self.core_bytes, &row.header, &row.lab)?;
        TrustedPathRunContext::from_checked_build(
            &header,
            &self.core_bytes[row.source.clone()],
            Some(row.par.clone()),
            &row.policy,
            self.map.clone(),
            row.build.as_ref(),
        )
    }
    pub fn physics(&self) -> &PhysicsCatalog {
        self.map.physics()
    }
    pub fn prepare(
        &self,
        level_id: &str,
        player_request: &[u8],
        target: PreparationTarget<'_>,
    ) -> Result<PreparedPathRun, PathError> {
        let context = self.context(level_id)?;
        prepare_level_request(&context, player_request, target)
    }
    pub(super) fn prepare_grade(
        &self,
        level_id: &str,
        request: &[u8],
    ) -> Result<PreparedPathRun, PathError> {
        let context = self.context(level_id)?;
        super::request::prepare_grade_request(&context, request)
    }
    /// A round C1 scenario run. The engine checks the variant against the level.
    pub(super) fn prepare_variant(
        &self,
        level_id: &str,
        request: &[u8],
        variant: &super::scenario::RunVariant,
    ) -> Result<PreparedPathRun, PathError> {
        let context = self.context(level_id)?;
        super::request::prepare_variant_request(&context, request, variant)
    }
    pub(super) fn player_board(&self, raw: &[u8]) -> Result<BoardSnapshot, PathError> {
        check(
            raw.len() <= RESOURCE_LIMIT,
            "The player board exceeds its byte limit.",
        )?;
        let raw: &RawValue = serde_json::from_slice(raw).map_err(error)?;
        check_board_tokens(&self.map, raw)?;
        serde_json::from_slice(raw.get().as_bytes()).map_err(error)
    }
    pub(super) fn prepare_puzzle(
        &self,
        level_id: &str,
        request: &[u8],
        board: &BoardSnapshot,
    ) -> Result<super::input::PreparedPathRun, PathError> {
        self.prepare_puzzle_variant(level_id, request, board, None)
    }
    pub(super) fn prepare_puzzle_variant(
        &self,
        level_id: &str,
        request: &[u8],
        board: &BoardSnapshot,
        variant: Option<&super::scenario::RunVariant>,
    ) -> Result<super::input::PreparedPathRun, PathError> {
        let context = self.context(level_id)?;
        super::request::prepare_puzzle_variant_request(&context, request, board, variant)
    }
    /// A selected option can use only its complete sealed source and policy.
    pub(super) fn prepare_choose_option(
        &self,
        level_id: &str,
        option: &str,
        request: &[u8],
    ) -> Result<PreparedPathRun, PathError> {
        self.prepare_choice::<true>(level_id, option, request, PreparationTarget::FullRun, None)
    }
    /// A scenario run of a Choose option (grade and grade execution).
    pub(super) fn prepare_choose_variant(
        &self,
        level_id: &str,
        option: &str,
        request: &[u8],
        variant: &super::scenario::RunVariant,
        puzzle: bool,
    ) -> Result<PreparedPathRun, PathError> {
        if puzzle {
            self.prepare_choice::<true>(
                level_id,
                option,
                request,
                PreparationTarget::FullRun,
                Some(variant),
            )
        } else {
            self.prepare_choice::<false>(
                level_id,
                option,
                request,
                PreparationTarget::FullRun,
                Some(variant),
            )
        }
    }
    // The fixed grade callback has already checked answer and puzzle rules.
    // This entry still binds the exact sealed option and compiles all physics.
    pub(super) fn prepare_choose_execution(
        &self,
        level_id: &str,
        option: &str,
        request: &[u8],
    ) -> Result<PreparedPathRun, PathError> {
        self.prepare_choice::<false>(level_id, option, request, PreparationTarget::FullRun, None)
    }
    pub(super) fn prepare_choose_open(
        &self,
        level_id: &str,
        option: &str,
        request: &[u8],
        path_set: &PathId,
    ) -> Result<PreparedPathRun, PathError> {
        self.prepare_choice::<false>(
            level_id,
            option,
            request,
            PreparationTarget::OpenSet(path_set),
            None,
        )
    }
    fn prepare_choice<const PUZZLE: bool>(
        &self,
        level_id: &str,
        option: &str,
        request: &[u8],
        target: PreparationTarget<'_>,
        variant: Option<&super::scenario::RunVariant>,
    ) -> Result<PreparedPathRun, PathError> {
        let row = self
            .levels
            .get(level_id)
            .ok_or_else(|| error("The choice level is not in this pack."))?;
        let header_bytes = header_bytes(&self.core_bytes, &row.header, &row.lab)?;
        let header = super::header::path_level(&header_bytes)?;
        if header.level_type != cogore_content::LevelType::Choose {
            return Err(error("Only a Choose level can select an option."));
        }
        let simulation = header
            .choose
            .as_ref()
            .and_then(|puzzle| puzzle.simulate.get(option))
            .ok_or_else(|| error("The selected choice is not in this pack."))?;
        if let Some(choices) = &row.choices {
            let choice = choices.get(option)?;
            check(
                choice.board_reference == simulation.board.board,
                "The selected option board differs.",
            )?;
            let header = header_with_given(&header_bytes, &choice.board)?;
            let context = TrustedPathRunContext::from_checked_content(
                &header,
                &choice.source,
                Some(row.par.clone()),
                &choice.policy,
                self.map.clone(),
            )?;
            if PUZZLE {
                super::request::prepare_puzzle_variant_request(
                    &context,
                    request,
                    &choice.board,
                    variant,
                )
            } else {
                let input = match variant {
                    Some(variant) => {
                        super::request::prepare_variant_request(&context, request, variant)?
                    }
                    None => prepare_level_request(&context, request, target)?,
                };
                self.check_choice_board(&input, &choice.board)?;
                Ok(input)
            }
        } else {
            // Engine selection needs one sealed board, never the grader's full
            // resource clone or all typed author boards.
            let core: Core<'_> = serde_json::from_slice(&self.core_bytes).map_err(error)?;
            let built = core
                .levels
                .0
                .values()
                .chain(core.daily_reserve.0.values())
                .chain(core.challenges.0.values().flat_map(|c| c.stages.0.values()))
                .find(|built| {
                    range(&self.core_bytes, built.spec.get()).ok().as_ref() == Some(&row.header)
                })
                .ok_or_else(|| error("The selected board record is missing."))?;
            let raw = built
                .boards
                .0
                .get(&simulation.board.board)
                .ok_or_else(|| error("The chosen consequence board is missing."))?;
            let board: BoardSnapshot =
                serde_json::from_slice(raw.get().as_bytes()).map_err(error)?;
            if PUZZLE {
                self.prepare_puzzle_variant(level_id, request, &board, variant)
            } else {
                let input = match variant {
                    Some(variant) => self.prepare_variant(level_id, request, variant)?,
                    None => self.prepare(level_id, request, target)?,
                };
                self.check_choice_board(&input, &board)?;
                Ok(input)
            }
        }
    }
    fn check_choice_board(
        &self,
        input: &PreparedPathRun,
        expected: &BoardSnapshot,
    ) -> Result<(), PathError> {
        let canonical =
            |board| cogore_content::canonicalize(board, self.map.parts()).map_err(error);
        check(
            canonical(&input.level_input()?.board)? == canonical(expected)?,
            "The grade execution board differs from its sealed option.",
        )
    }
    /// Local author proof selects only boards already sealed into this pack.
    pub(super) fn prepare_estimate_author(
        &self,
        level_id: &str,
        request: &[u8],
        reference: &str,
    ) -> Result<super::input::PreparedPathRun, PathError> {
        let data = self.grade_data(level_id)?;
        if data.header.level_type != cogore_content::LevelType::Estimate
            || !std::iter::once(&data.header.reference)
                .chain(std::iter::once(&data.header.naive))
                .chain(&data.header.alternatives)
                .any(|row| row.board == reference)
        {
            return Err(error("The author board is not a declared Estimate design."));
        }
        let board = data
            .boards
            .get(reference)
            .ok_or_else(|| error("The sealed Estimate design is missing."))?;
        self.prepare_puzzle(level_id, request, board)
    }
    pub(super) fn grade_data(&self, level_id: &str) -> Result<GradeData, PathError> {
        let row = self
            .levels
            .get(level_id)
            .ok_or_else(|| error("The grade level is not in this pack."))?;
        let header =
            super::header::path_level(&header_bytes(&self.core_bytes, &row.header, &row.lab)?)?;
        let core: Core<'_> = serde_json::from_slice(&self.core_bytes).map_err(error)?;
        let prices = core
            .prices
            .get(&header.price_table)
            .ok_or_else(|| error("The grade price table is missing."))?
            .clone();
        let built = core
            .levels
            .0
            .values()
            .chain(core.daily_reserve.0.values())
            .chain(
                core.challenges
                    .0
                    .values()
                    .flat_map(|challenge| challenge.stages.0.values()),
            )
            .find(|built| {
                range(&self.core_bytes, built.spec.get()).ok().as_ref() == Some(&row.header)
            })
            .ok_or_else(|| error("The grade board record is missing."))?;
        Ok(GradeData {
            boards: built
                .boards
                .0
                .iter()
                .map(|(key, raw)| {
                    Ok((
                        key.clone(),
                        serde_json::from_slice(raw.get().as_bytes()).map_err(error)?,
                    ))
                })
                .collect::<Result<_, PathError>>()?,
            manifest_sha256: self.manifest_sha256.clone(),
            answer_measure: row
                .answer_measure
                .as_ref()
                .map(|raw| super::answer_measure::AnswerMeasure::parse(raw.get().as_bytes()))
                .transpose()?,
            scenario: cogore_content::path::PathSpec::parse_json(
                &self.core_bytes[row.source.clone()],
            )?
            .scenario,
            header,
            par: row.par.clone(),
            build: row.build.clone(),
            resources: {
                let typed: GradeCore = serde_json::from_slice(&self.core_bytes).map_err(error)?;
                crate::resources::Resources {
                    catalog: self.map.parts().clone(),
                    protocols: typed.protocols,
                    network: typed.network,
                    prices,
                }
            },
        })
    }
    pub fn contains_level(&self, id: &str) -> bool {
        self.levels.contains_key(id)
    }
    pub fn retained_core_bytes(&self) -> usize {
        self.core_bytes.len()
    }
    pub fn module_assets(&self) -> &ModuleAssets {
        &self.resources.modules
    }
}
