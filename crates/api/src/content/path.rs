//! Path authority comes only from the configured local build, never a request.
use cogore_content::{
    CorePack, Locale, LocalePack, PackAsset, PackManifest, PartCatalog, PathModuleAssets,
    PathPackResources,
};
use cogore_sim::labs::path::{CheckedPathPack, PathDeployment};
use cogore_sim::{
    SimError, SimInput, TestReport,
    report::{ReportDifference, Verdict},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::File,
    io::Read,
    path::{Component, Path, PathBuf},
    sync::Arc,
};

type Error = Box<dyn std::error::Error + Send + Sync>;
const META_LIMIT: usize = 64 * 1024;
const CORE_LIMIT: usize = 32 * 1024 * 1024;
// The checked Path publisher already bounds each locale as a resource asset.
const LOCALE_LIMIT: usize = 2 * 1024 * 1024;
/// A module pair with this path prefix is stored once for all packs (tools/path-publish.mjs).
const SHARED_MODULES: &str = "path/modules/";

/// The folder of shared modules: the content root. An indexed pack is in
/// `<content root>/path/<version>/`; a main Path pack is its own content root.
fn content_root(root: &Path, version: &str) -> PathBuf {
    match (root.file_name(), root.parent()) {
        (Some(name), Some(parent))
            if name == version && parent.file_name().is_some_and(|name| name == "path") =>
        {
            parent.parent().unwrap_or(root).to_path_buf()
        }
        _ => root.to_path_buf(),
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct DeploymentRecord {
    schema: u32,
    manifest: PackAsset,
    modules: PathModuleAssets,
}

pub struct PathContent {
    checked: CheckedPathPack,
    catalog: PartCatalog,
    locales: BTreeMap<Locale, LocalePack>,
    pub(crate) core: Arc<CorePack>,
}

fn bounded(path: &Path, limit: usize) -> Result<Vec<u8>, Error> {
    let file = File::open(path)?;
    if file.metadata()?.len() > limit as u64 {
        return Err("A Path file exceeds its read limit.".into());
    }
    let mut bytes = Vec::new();
    file.take(limit as u64 + 1).read_to_end(&mut bytes)?;
    if bytes.len() > limit {
        return Err("A Path file exceeds its read limit.".into());
    }
    Ok(bytes)
}

fn asset(root: &Path, row: &PackAsset, limit: usize) -> Result<Vec<u8>, Error> {
    let relative = Path::new(&row.path);
    if relative.as_os_str().is_empty()
        || relative
            .components()
            .any(|p| !matches!(p, Component::Normal(_)))
    {
        return Err("The Path asset path is invalid.".into());
    }
    let path = root.join(relative).canonicalize()?;
    if !path.starts_with(root) || row.bytes == 0 || row.bytes > limit as u64 {
        return Err("The Path asset leaves its configured directory or exceeds its limit.".into());
    }
    let bytes = bounded(&path, limit)?;
    if bytes.len() as u64 != row.bytes || cogore_content::sha256(&bytes) != row.sha256 {
        return Err("The Path asset differs from its fixed descriptor.".into());
    }
    Ok(bytes)
}

fn load_locales(
    root: &Path,
    manifest: &PackManifest,
) -> Result<BTreeMap<Locale, LocalePack>, Error> {
    let mut locales = BTreeMap::new();
    for (&locale, descriptor) in &manifest.locales {
        let pack: LocalePack = serde_json::from_slice(&asset(root, descriptor, LOCALE_LIMIT)?)?;
        if pack.schema != 1
            || pack.locale != locale
            || pack.content_version != manifest.content_version
        {
            return Err("The Path locale metadata differs from its manifest.".into());
        }
        locales.insert(locale, pack);
    }
    Ok(locales)
}

fn locale_title<'a>(
    locales: &'a BTreeMap<Locale, LocalePack>,
    locale: Locale,
    level: &str,
) -> Option<&'a str> {
    locales
        .get(&locale)
        .and_then(|pack| pack.levels.get(level))
        .or_else(|| {
            locales
                .get(&Locale::En)
                .and_then(|pack| pack.levels.get(level))
        })
        .map(|text| text.title.as_str())
}

pub(super) fn load(
    manifest_path: &Path,
    manifest_bytes: &[u8],
    manifest: &PackManifest,
) -> Result<(Arc<CorePack>, Arc<PathContent>), Error> {
    let root = manifest_path
        .parent()
        .ok_or("The content directory is missing.")?
        .canonicalize()?;
    let record: DeploymentRecord =
        serde_json::from_slice(&bounded(&root.join("path-deployment.json"), META_LIMIT)?)?;
    if record.schema != 1
        || record.manifest.path != "manifest.json"
        || record.manifest.bytes != manifest_bytes.len() as u64
        || record.manifest.sha256 != cogore_content::sha256(manifest_bytes)
    {
        return Err("The Path manifest differs from the configured build record.".into());
    }
    let resource: PathPackResources = serde_json::from_slice(&asset(
        &root,
        manifest
            .path
            .as_ref()
            .ok_or("The Path descriptor is missing.")?,
        META_LIMIT,
    )?)?;
    let core: CorePack = serde_json::from_slice(&asset(&root, &manifest.core, CORE_LIMIT)?)?;
    cogore_sim::resources::Resources::validate_pack(&core)?;
    let shared_root = content_root(&root, &manifest.content_version);
    let shared: BTreeSet<String> = [
        &record.modules.core_js,
        &record.modules.core_wasm,
        &record.modules.labs_js,
        &record.modules.labs_wasm,
    ]
    .into_iter()
    .chain(record.modules.grade.iter().flat_map(|g| [&g.js, &g.wasm]))
    .filter(|row| row.path.starts_with(SHARED_MODULES))
    .map(|row| row.path.clone())
    .collect();
    let deployment = PathDeployment::from_build(
        cogore_content::path::PhysicsHash::new(record.manifest.sha256)?,
        record.modules,
    )?;
    let checked = deployment.load(manifest_bytes, |row, limit| {
        let base = if shared.contains(&row.path) {
            &shared_root
        } else {
            &root
        };
        asset(base, row, limit)
            .map_err(|e| cogore_content::path::PathError::at("deployment", e.to_string()))
    })?;
    // The checked loader has proved that this extension agrees with the fixed map.
    // It is used here only for the existing canonical board hash.
    let extension: PartCatalog =
        serde_json::from_slice(&asset(&root, &resource.parts_extension, 2 * 1024 * 1024)?)?;
    let mut catalog = core.catalog.clone();
    catalog.parts.extend(extension.parts);
    let locales = load_locales(&root, manifest)?;
    let core = Arc::new(core);
    Ok((
        Arc::clone(&core),
        Arc::new(PathContent {
            checked,
            catalog,
            locales,
            core,
        }),
    ))
}

pub(super) fn add_levels(
    paths: &mut super::PathContents,
    pack: Arc<PathContent>,
    main: Option<&CorePack>,
) -> Result<(), Error> {
    for (id, built) in &pack.core.levels {
        if !matches!(built.spec.lab, Some(cogore_content::LabSpec::Path { .. })) {
            continue;
        }
        if main.is_some_and(|m| m.levels.contains_key(id))
            || paths.insert(id.clone(), Arc::clone(&pack)).is_some()
        {
            return Err("A Path level has more than one deployment owner.".into());
        }
    }
    Ok(())
}

pub(super) fn load_index(
    manifest_path: &Path,
    main: &CorePack,
    paths: &mut super::PathContents,
) -> Result<(), Error> {
    if !manifest_path
        .file_name()
        .is_some_and(|name| name == "manifest.json")
    {
        return Ok(());
    }
    let root = manifest_path
        .parent()
        .ok_or("Missing content directory")?
        .canonicalize()?;
    let file = root.join("path-builds.json");
    if !file.exists() {
        return Ok(());
    }
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Index {
        schema: u32,
        packs: Vec<PackAsset>,
    }
    let index: Index = serde_json::from_slice(&bounded(&file, META_LIMIT)?)?;
    if index.schema != 1 || index.packs.len() > 1024 {
        return Err("The Path build index is invalid.".into());
    }
    let mut names = std::collections::BTreeSet::new();
    for row in index.packs {
        if !names.insert(row.path.clone()) || !row.path.ends_with("/manifest.json") {
            return Err("A Path build manifest repeats or has an invalid name.".into());
        }
        let bytes = asset(&root, &row, META_LIMIT)?;
        let manifest: PackManifest = serde_json::from_slice(&bytes)?;
        if row.path != format!("path/{}/manifest.json", manifest.content_version) {
            return Err("A Path index directory differs from its content version.".into());
        }
        let (_, pack) = load(&root.join(&row.path), &bytes, &manifest)?;
        add_levels(paths, pack, Some(main))?;
    }
    Ok(())
}

impl PathContent {
    pub(crate) fn title(&self, locale: Locale, level: &str) -> Option<&str> {
        locale_title(&self.locales, locale, level)
    }

    pub(crate) fn check_board_tokens(
        &self,
        raw: &serde_json::value::RawValue,
    ) -> Result<(), SimError> {
        self.checked
            .check_player_board_tokens(raw.get().as_bytes())
            .map_err(|e| SimError::Invalid(e.to_string()))
    }

    pub(crate) fn board_hash(
        &self,
        board: &cogore_content::BoardSnapshot,
    ) -> Result<String, SimError> {
        let json = cogore_content::board::canonical_json(board, &self.catalog)
            .map_err(|e| SimError::Invalid(e.to_string()))?;
        Ok(blake3::hash(json.as_bytes()).to_hex().to_string())
    }

    pub(crate) fn grade(
        &self,
        input: &SimInput,
        selection: Option<&cogore_content::path::PathSelection>,
        raw_board: Option<&serde_json::value::RawValue>,
    ) -> Result<cogore_sim::labs::path::PathGrade, SimError> {
        if input.lab.is_some()
            || !input.checkpoints.is_empty()
            || input.options.sandbox
            || input.options.edits.is_some()
        {
            return Err(SimError::Invalid(
                "Path runs do not accept lab overrides, checkpoints, edits or sandbox grading."
                    .into(),
            ));
        }
        #[derive(Serialize)]
        struct Request<'a> {
            board: &'a serde_json::value::RawValue,
            #[serde(with = "cogore_content::seed")]
            seed: u64,
            options: &'a cogore_sim::SimOptions,
            #[serde(skip_serializing_if = "Option::is_none")]
            selection: Option<&'a cogore_content::path::PathSelection>,
        }
        let options = cogore_sim::SimOptions {
            hint_tier: input.options.hint_tier,
            ..Default::default()
        };
        let board = serde_json::value::to_raw_value(&input.board)
            .map_err(|e| SimError::Invalid(e.to_string()))?;
        let raw = serde_json::to_vec(&Request {
            board: raw_board.unwrap_or(&board),
            seed: input.seed,
            options: &options,
            selection,
        })
        .map_err(|e| SimError::Invalid(e.to_string()))?;
        let session = self
            .checked
            .session(&input.level.id, 1)
            .map_err(|e| SimError::Invalid(e.to_string()))?;
        session
            .grade(&raw, input.answer.as_ref())
            .map_err(|e| SimError::Invalid(e.to_string()))
    }

    pub(crate) fn catalog(&self) -> &PartCatalog {
        &self.catalog
    }

    pub(crate) fn verify(
        &self,
        input: &SimInput,
        claimed: &TestReport,
        selection: Option<&cogore_content::path::PathSelection>,
        raw_board: Option<&serde_json::value::RawValue>,
    ) -> Result<Verdict, SimError> {
        let grade = self.grade(input, selection, raw_board)?;
        let report = grade.report().clone();
        let actual = serde_json::to_value(&report).map_err(|e| SimError::Invalid(e.to_string()))?;
        let claimed =
            serde_json::to_value(claimed).map_err(|e| SimError::Invalid(e.to_string()))?;
        let mut differences = Vec::new();
        for (path, value) in actual
            .as_object()
            .ok_or_else(|| SimError::Invalid("The Path report is invalid.".into()))?
        {
            if claimed.get(path) != Some(value) {
                differences.push(ReportDifference {
                    path: path.clone(),
                    claimed: claimed
                        .get(path)
                        .unwrap_or(&serde_json::Value::Null)
                        .to_string(),
                    actual: value.to_string(),
                });
            }
        }
        let mut hash = [0; 32];
        for (i, pair) in grade
            .grade_hash()
            .as_str()
            .as_bytes()
            .as_chunks::<2>()
            .0
            .iter()
            .enumerate()
        {
            let nibble = |b: u8| if b <= b'9' { b - b'0' } else { b - b'a' + 10 };
            hash[i] = (nibble(pair[0]) << 4) | nibble(pair[1]);
        }
        Ok(Verdict {
            accepted: differences.is_empty() && report.pass,
            report,
            hash,
            differences,
        })
    }
}

#[cfg(test)]
#[path = "path_tests.rs"]
mod tests;

#[cfg(test)]
mod locale_tests {
    use super::*;
    use serde_json::{Value, json};

    struct Fixture {
        root: std::path::PathBuf,
        manifest: PackManifest,
    }
    impl Fixture {
        fn new() -> Self {
            let root =
                std::env::temp_dir().join(format!("cogore-path-locale-{}", uuid::Uuid::now_v7()));
            std::fs::create_dir_all(&root).unwrap();
            Self {
                root: root.canonicalize().unwrap(),
                manifest: serde_json::from_value(json!({
                    "schema":1, "contentVersion":"checked-locale", "simVersion":"1.1.0",
                    "core":{"path":"core.json","bytes":1,"sha256":"0".repeat(64)}, "locales":{}
                }))
                .unwrap(),
            }
        }
        fn write(&mut self, value: &Value) {
            let bytes = serde_json::to_vec(value).unwrap();
            std::fs::write(self.root.join("en.json"), &bytes).unwrap();
            self.manifest.locales.insert(
                Locale::En,
                PackAsset {
                    path: "en.json".into(),
                    bytes: bytes.len() as u64,
                    sha256: cogore_content::sha256(&bytes),
                },
            );
        }
        fn value(&self) -> Value {
            json!({"schema":1,"contentVersion":self.manifest.content_version,"locale":"en",
                "levels":{},"challenges":{},"concepts":{},"comparisons":{},"dailyReserve":{}})
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.root);
        }
    }

    #[test]
    fn path_locales_require_exact_bytes_bounds_and_metadata() {
        let mut fixture = Fixture::new();
        let valid = fixture.value();
        fixture.write(&valid);
        assert!(
            load_locales(&fixture.root, &fixture.manifest)
                .unwrap()
                .contains_key(&Locale::En)
        );
        for (field, value) in [
            ("schema", json!(2)),
            ("locale", json!("fr")),
            ("contentVersion", json!("foreign")),
        ] {
            let mut changed = valid.clone();
            changed[field] = value;
            fixture.write(&changed);
            assert!(
                load_locales(&fixture.root, &fixture.manifest)
                    .unwrap_err()
                    .to_string()
                    .contains("locale metadata")
            );
        }
        fixture.write(&valid);
        std::fs::write(fixture.root.join("en.json"), b"{}").unwrap();
        assert!(load_locales(&fixture.root, &fixture.manifest).is_err());
        fixture.write(&valid);
        fixture
            .manifest
            .locales
            .get_mut(&Locale::En)
            .unwrap()
            .sha256 = "0".repeat(64);
        assert!(load_locales(&fixture.root, &fixture.manifest).is_err());
        fixture.write(&valid);
        fixture.manifest.locales.get_mut(&Locale::En).unwrap().bytes = (LOCALE_LIMIT + 1) as u64;
        assert!(load_locales(&fixture.root, &fixture.manifest).is_err());
        fixture.write(&valid);
        fixture.manifest.locales.get_mut(&Locale::En).unwrap().path = "../en.json".into();
        assert!(load_locales(&fixture.root, &fixture.manifest).is_err());
    }

    #[test]
    fn path_title_uses_requested_level_text_then_checked_english() {
        let mut fixture = Fixture::new();
        let mut value = fixture.value();
        value["levels"]["light-02"] = serde_json::from_str(include_str!(
            "../../../../packages/content/text/en/levels/light/light-02.json"
        ))
        .unwrap();
        fixture.write(&value);
        let mut locales = load_locales(&fixture.root, &fixture.manifest).unwrap();
        let mut french = locales[&Locale::En].clone();
        french.locale = Locale::Fr;
        french.levels.clear();
        locales.insert(Locale::Fr, french);
        assert_eq!(
            locale_title(&locales, Locale::Fr, "light-02"),
            Some("Rank long paths")
        );
        assert_eq!(
            locale_title(&locales, Locale::De, "light-02"),
            Some("Rank long paths")
        );
        let mut translated = locales[&Locale::En].levels["light-02"].clone();
        translated.title = "Chemins longs".into();
        locales
            .get_mut(&Locale::Fr)
            .unwrap()
            .levels
            .insert("light-02".into(), translated);
        assert_eq!(
            locale_title(&locales, Locale::Fr, "light-02"),
            Some("Chemins longs")
        );
        assert_eq!(locale_title(&locales, Locale::Fr, "foreign"), None);
    }
}
