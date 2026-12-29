pub mod path_parts;
use crate::{Result, expected};
use cogore_content::*;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};

pub const LOCALES: [&str; 11] = [
    "en", "fr", "de", "es", "pt", "it", "ru", "tr", "zh", "ja", "ko",
];

#[derive(Clone)]
pub struct Source {
    pub root: PathBuf,
    pub content: PathBuf,
    pub catalog: PartCatalog,
    pub protocols: ProtocolTable,
    pub network: NetworkDefaults,
    pub prices: BTreeMap<String, PriceTable>,
}
#[derive(Clone)]
pub struct LoadedLevel {
    pub path: PathBuf,
    pub spec: LevelSpec,
}
#[derive(Clone)]
pub struct LoadedCoreBoss {
    pub path: PathBuf,
    pub spec: CoreBossSpec,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RunFixture {
    #[serde(default)]
    pub answer: Option<PlayerAnswer>,
    #[serde(default)]
    pub checkpoints: Vec<BoardCheckpoint>,
    #[serde(default)]
    pub lab: Option<LabSpec>,
    #[serde(default)]
    pub edits: Option<u32>,
    #[serde(default)]
    pub expected_failure: Option<ExpectedFailure>,
    /// Localized reason key for an intentional choice between designs whose
    /// measured physical targets both pass. This is author evidence only.
    #[serde(default)]
    pub physical_pass_reason: Option<String>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ExpectedFailure {
    pub concept: String,
    #[serde(default)]
    pub part: Option<String>,
    #[serde(default)]
    pub metric: Option<String>,
    #[serde(default)]
    pub text_key: Option<String>,
}
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Inventory {
    pub complete: bool,
    pub levels: usize,
    pub expected_levels: usize,
    pub challenges: usize,
    pub expected_challenges: usize,
    pub missing: Vec<String>,
}

pub fn read_json<T: DeserializeOwned>(path: &Path) -> Result<T> {
    let bytes = fs::read(path).map_err(|error| format!("{}: {error}", path.display()))?;
    serde_json::from_slice(&bytes).map_err(|error| format!("{}: {error}", path.display()).into())
}
pub fn write_json<T: Serialize>(path: &Path, value: &T) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let bytes = serde_json::to_vec_pretty(value)?;
    let temporary = path.with_extension("json.tmp");
    fs::write(&temporary, bytes)?;
    fs::rename(temporary, path)?;
    Ok(())
}
pub fn json_files(path: &Path) -> Result<Vec<PathBuf>> {
    if !path.exists() {
        return Ok(vec![]);
    }
    let mut files = vec![];
    for entry in fs::read_dir(path)? {
        let path = entry?.path();
        if path.extension().is_some_and(|value| value == "json") {
            files.push(path);
        }
    }
    files.sort();
    Ok(files)
}
pub fn find_root(start: &Path) -> Result<PathBuf> {
    let mut path = start.canonicalize()?;
    loop {
        if path.join("Cargo.toml").is_file() && path.join("packages/content").is_dir() {
            return Ok(path);
        }
        if !path.pop() {
            return Err("Cannot find the Cogore project root".into());
        }
    }
}
impl Source {
    /// Explicit Path author data. This does not change the normal catalog or prices.
    pub fn load_path_author_resources(&self) -> Result<path_parts::PathAuthorResources> {
        path_parts::PathAuthorResources::load(&self.content.join("catalog/path"), &self.catalog)
    }

    pub fn load(root: &Path) -> Result<Self> {
        let root = root.canonicalize()?;
        let content = root.join("packages/content");
        let mut catalog = PartCatalog {
            version: "1".into(),
            ..Default::default()
        };
        let mut queue_parts = BTreeMap::new();
        for path in json_files(&content.join("catalog/parts"))? {
            let part: PartSpec = read_json(&path)?;
            if !expected::LEVELS
                .iter()
                .any(|row| row.world == part.unlock_world)
            {
                return Err(format!("{} has an unknown unlock world", part.id).into());
            }
            if path.file_stem().and_then(|v| v.to_str()) != Some(&part.id) {
                return Err(format!("Catalog file name does not match {}", part.id).into());
            }
            let mut defaults = BTreeMap::new();
            part.fill_and_validate(&mut defaults)?;
            if part.latency.median < 0.0 || part.latency.p99 < part.latency.median {
                return Err(format!("Invalid latency for {}", part.id).into());
            }
            let destination = if lab_scope::lab_part_scope(&part.id)
                == Some(lab_scope::LabPartScope::WorkQueueV2)
            {
                &mut queue_parts
            } else {
                &mut catalog.parts
            };
            if destination.insert(part.id.clone(), part).is_some() {
                return Err("Duplicate part id".into());
            }
        }
        if !queue_parts.is_empty() && queue_parts.len() != 6 {
            return Err("The V2 catalog must contain all six role files or none.".into());
        }
        let protocols: ProtocolTable = read_json(&content.join("catalog/protocols.json"))?;
        let protocol_ids: BTreeSet<_> = protocols.protocols.iter().map(|p| p.id).collect();
        if protocol_ids.len() != 20 || protocols.protocols.len() != 20 {
            return Err("The protocol table must contain all 20 protocols once".into());
        }
        let network = read_json(&content.join("catalog/network.json"))?;
        let mut prices = BTreeMap::new();
        for path in json_files(&content.join("prices"))? {
            let table: PriceTable = read_json(&path)?;
            if table.currency != "USD"
                || table
                    .items
                    .values()
                    .any(|p| !p.usd.is_finite() || p.usd < 0.0)
            {
                return Err(format!("Invalid price table {}", table.version).into());
            }
            if prices.insert(table.version.clone(), table).is_some() {
                return Err("Duplicate price table version".into());
            }
        }
        for part in catalog.parts.values().chain(queue_parts.values()) {
            if !prices
                .values()
                .any(|table| table.items.contains_key(&part.price_item))
            {
                return Err(format!("Missing price item {}", part.price_item).into());
            }
        }
        if catalog.parts.len() != expected::PART_IDS.len() {
            return Err(format!(
                "Expected {} catalog parts; found {}",
                expected::PART_IDS.len(),
                catalog.parts.len()
            )
            .into());
        }
        let expected: BTreeSet<_> = expected::PART_IDS.iter().copied().collect();
        let actual: BTreeSet<_> = catalog.parts.keys().map(String::as_str).collect();
        if expected != actual {
            return Err(format!(
                "Catalog IDs differ from Appendix C. Missing: {:?}. Unknown: {:?}.",
                expected.difference(&actual).collect::<Vec<_>>(),
                actual.difference(&expected).collect::<Vec<_>>()
            )
            .into());
        }
        Ok(Self {
            root,
            content,
            catalog,
            protocols,
            network,
            prices,
        })
    }
    /// Load the exact native V2 resource view for a trusted authored level.
    /// This does not select resources for ordinary levels or create a mixed pack.
    pub fn load_work_queue_v2(root: &Path, level: &LevelSpec) -> Result<Self> {
        if !matches!(level.lab, Some(LabSpec::WorkQueueV2 { .. })) {
            return Err("The V2 source loader requires a trusted V2 level.".into());
        }
        let mut source = Self::load(root)?;
        if level.given.catalog_version == source.catalog.version {
            return Err("The V2 catalog needs its own identity.".into());
        }
        let fixed = cogore_sim::resources::Resources::builtin();
        if serde_json::to_vec(&source.catalog)? != serde_json::to_vec(&fixed.catalog)?
            || serde_json::to_vec(&source.protocols)? != serde_json::to_vec(&fixed.protocols)?
            || serde_json::to_vec(&source.network)? != serde_json::to_vec(&fixed.network)?
        {
            return Err("The source base differs from the compiled native resources.".into());
        }
        let mut selected = PartCatalog {
            version: level.given.catalog_version.clone(),
            ..Default::default()
        };
        for (id, scope) in lab_scope::LAB_ONLY_PARTS {
            if scope != lab_scope::LabPartScope::WorkQueueV2 {
                continue;
            }
            let part: PartSpec = read_json(
                &source
                    .content
                    .join("catalog/parts")
                    .join(format!("{id}.json")),
            )?;
            if part.id != id || source.catalog.parts.contains_key(id) {
                return Err(format!("Invalid V2 role identity: {id}.").into());
            }
            selected.parts.insert(id.into(), part);
        }
        let prices = source
            .prices
            .get(&level.price_table)
            .ok_or("Missing V2 prices.")?;
        // Reuse the checked byte, role, port, default, price and given-board boundary.
        cogore_sim::session::ControlSession::load_work_queue_v2(
            &serde_json::to_string(level)?,
            &serde_json::to_string(prices)?,
            &serde_json::to_string(&selected)?,
        )?;
        source.catalog.version = selected.version;
        source.catalog.parts.extend(selected.parts);
        source.check_level(level)?;
        Ok(source)
    }
    /// Select an authored challenge from its trusted raw source before validation.
    /// A caller that already supplies a selected catalog keeps that explicit view;
    /// final pack assembly still requires the exact fixed base plus six roles.
    pub fn queue_challenge_source(&self, id: &str) -> Result<Option<Self>> {
        if id != "work-queue" || self.catalog.version != "1" {
            return Ok(None);
        }
        let challenge: ChallengeSpec = read_json(&self.content.join("challenges/work-queue.json"))?;
        let first = challenge
            .stages
            .first()
            .ok_or("Challenge stages are missing.")?;
        if !matches!(first.level.lab, Some(LabSpec::WorkQueueV2 { .. })) {
            return Ok(None);
        }
        if challenge.stages.iter().any(|stage| {
            !matches!(stage.level.lab, Some(LabSpec::WorkQueueV2 { .. }))
                || stage.level.given.catalog_version != first.level.given.catalog_version
        }) {
            return Err("Queue stages must select one V2 catalog.".into());
        }
        Ok(Some(Self::load_work_queue_v2(&self.root, &first.level)?))
    }
    /// A partial pool is valid for local use. Release checks require 60 IDs.
    pub fn duel_pool(&self) -> Result<Vec<String>> {
        let ids: Vec<String> = read_json(&self.content.join("duel-pool.json"))?;
        self.validate_duel_pool(&ids)?;
        Ok(ids)
    }
    pub fn validate_duel_pool(&self, ids: &[String]) -> Result<()> {
        if ids.is_empty() || ids.len() > 60 {
            return Err("A duel pool needs 1 to 60 distinct board levels".into());
        }
        let mut seen = BTreeSet::new();
        for id in ids {
            if !seen.insert(id) {
                return Err(format!("Duplicate duel level {id}").into());
            }
            let level = self.load_level(id)?;
            if !matches!(
                level.spec.level_type,
                LevelType::Build | LevelType::Fix | LevelType::Tune
            ) {
                return Err(format!("Duel level {id} is not a board task").into());
            }
        }
        Ok(())
    }
    pub fn load_level(&self, id: &str) -> Result<LoadedLevel> {
        if id.starts_with("reserve-") {
            return self.load_reserve(id);
        }
        let row = expected::LEVELS
            .iter()
            .find(|row| row.id == id)
            .ok_or_else(|| format!("Unknown campaign level {id}"))?;
        let path = self
            .content
            .join("levels")
            .join(row.world)
            .join(format!("{id}.json"));
        let spec: LevelSpec = read_json(&path)?;
        self.check_level(&spec)?;
        if spec.id != id
            || spec.level_type != row.level_type
            || spec.order != row.order
            || spec.span != row.span
            || serde_json::to_value(spec.world)? != serde_json::json!(row.world)
            || spec.concepts != row.concepts
        {
            return Err(format!(
                "{id}: id, world, order, span, type, or concepts do not match the campaign catalog"
            )
            .into());
        }
        let level = LoadedLevel { path, spec };
        self.check_reference_unlocks(&level)?;
        Ok(level)
    }
    /// Load text source with its local Path parts. This grants no run or pack authority.
    pub(crate) fn load_translation_level(&self, id: &str) -> Result<LoadedLevel> {
        if id.starts_with("reserve-") {
            return self.load_reserve(id);
        }
        let row = expected::LEVELS
            .iter()
            .find(|row| row.id == id)
            .ok_or_else(|| format!("Unknown campaign level {id}"))?;
        let spec: LevelSpec = read_json(
            &self
                .content
                .join("levels")
                .join(row.world)
                .join(format!("{id}.json")),
        )?;
        if !matches!(spec.lab, Some(LabSpec::Path { .. })) {
            return self.load_level(id);
        }
        fn bounded<T: DeserializeOwned>(path: &Path) -> Result<T> {
            use std::io::Read;
            let mut bytes = Vec::new();
            fs::File::open(path)?
                .take(2 * 1024 * 1024 + 1)
                .read_to_end(&mut bytes)?;
            if bytes.is_empty() || bytes.len() > 2 * 1024 * 1024 {
                return Err("A Path text resource is empty or exceeds its byte limit.".into());
            }
            Ok(serde_json::from_slice(&bytes)?)
        }
        let local = self.content.join("path").join(id).join("extension.json");
        let extension: PartCatalog = bounded(&if local.exists() {
            local
        } else {
            self.content.join("catalog/path/extension.json")
        })?;
        let mut selected = self.clone();
        for (id, part) in extension.parts {
            if id != part.id
                || part.behaviour != BehaviourKind::Path
                || selected.catalog.parts.insert(id, part).is_some()
            {
                return Err("A Path text extension has an invalid or repeated part.".into());
            }
        }
        for path in json_files(&self.content.join("catalog/path/prices"))? {
            let prices: PriceTable = bounded(&path)?;
            if prices.currency != "USD"
                || prices
                    .items
                    .values()
                    .any(|item| !item.usd.is_finite() || item.usd < 0.0)
                || selected
                    .prices
                    .insert(prices.version.clone(), prices)
                    .is_some()
            {
                return Err("A Path text price table is invalid or repeated.".into());
            }
        }
        selected.load_level(id)
    }
    /// Load an authored three-stage boss without treating it as a depth level.
    pub fn load_core_boss(&self, id: &str) -> Result<LoadedCoreBoss> {
        if !expected::CORE_BOSSES.contains(&id) {
            return Err(format!("Unknown core boss {id}").into());
        }
        let path = self.content.join("core").join(format!("{id}.json"));
        let spec: CoreBossSpec = read_json(&path)?;
        if spec.id.as_str() != id {
            return Err("Core boss ID does not match its file name".into());
        }
        let mut teaching_concepts = BTreeMap::new();
        for review_id in spec.review_levels.values() {
            // A review level can be a Path level. Load it with its own Path parts;
            // this checks its concepts only and grants no run or pack authority.
            let review = self.load_translation_level(review_id.as_str())?;
            let mut taught = BTreeSet::new();
            for concept in &review.spec.concepts {
                let id = ConceptId::ALL
                    .iter()
                    .find(|id| id.as_str() == concept)
                    .ok_or_else(|| {
                        format!(
                            "{}: boss review concepts must use the current taxonomy",
                            review.spec.id
                        )
                    })?;
                taught.insert(*id);
            }
            teaching_concepts.insert(*review_id, taught);
        }
        spec.validate(&self.catalog, &teaching_concepts)?;
        for stage in &spec.stages {
            self.check_level(&stage.level)?;
            self.check_reference_unlocks(&LoadedLevel {
                path: path.clone(),
                spec: stage.level.clone(),
            })?;
        }
        Ok(LoadedCoreBoss { path, spec })
    }

    pub fn core_boss_text(&self, boss: &LoadedCoreBoss, locale: &str) -> Result<CoreBossText> {
        if !LOCALES.contains(&locale) {
            return Err(format!("Unknown locale {locale}").into());
        }
        let text: CoreBossText = read_json(
            &self
                .content
                .join("text")
                .join(locale)
                .join("levels/core")
                .join(format!("{}.json", boss.spec.id.as_str())),
        )?;
        boss.spec.validate_text(&text)?;
        Ok(text)
    }

    pub fn is_reserve(&self, level: &LoadedLevel) -> bool {
        level.path.parent() == Some(self.content.join("daily-reserve").as_path())
    }
    pub fn load_reserve(&self, id: &str) -> Result<LoadedLevel> {
        let order = (1..=30)
            .find(|number| id == format!("reserve-{number:02}"))
            .ok_or_else(|| format!("Unknown daily reserve {id}"))?;
        let path = self
            .content
            .join("daily-reserve")
            .join(format!("{id}.json"));
        let spec: LevelSpec = read_json(&path)?;
        self.check_level(&spec)?;
        if spec.id != id
            || spec.order != order
            || !matches!(
                spec.level_type,
                LevelType::Build | LevelType::Fix | LevelType::Tune | LevelType::Survive
            )
        {
            return Err(format!("{id}: reserve ID, order, or board task type is invalid").into());
        }
        let level = LoadedLevel { path, spec };
        self.check_reference_unlocks(&level)?;
        Ok(level)
    }
    /// The full reserve selector requires exactly 30 named scenarios. An author
    /// can select one reserve ID while a batch is still in work.
    pub fn daily_reserve(&self) -> Result<Vec<LoadedLevel>> {
        let files: BTreeSet<_> = json_files(&self.content.join("daily-reserve"))?
            .into_iter()
            .filter_map(|path| {
                let name = path.file_stem()?.to_str()?;
                (!name.contains('.')).then(|| name.to_owned())
            })
            .collect();
        let required: BTreeSet<_> = (1..=30)
            .map(|number| format!("reserve-{number:02}"))
            .collect();
        if files != required {
            return Err(format!(
                "Daily reserve needs exactly 30 scenarios. Missing: {:?}. Unknown: {:?}.",
                required.difference(&files).collect::<Vec<_>>(),
                files.difference(&required).collect::<Vec<_>>()
            )
            .into());
        }
        required.iter().map(|id| self.load_reserve(id)).collect()
    }
    pub fn check_level(&self, spec: &LevelSpec) -> Result<()> {
        validate_level(spec, &self.catalog)?;
        crate::math::validate(spec)?;
        if !self.prices.contains_key(&spec.price_table) {
            return Err(format!(
                "{}: price table {} does not exist",
                spec.id, spec.price_table
            )
            .into());
        }
        if spec.sim_version.split('.').next() != cogore_sim::SIM_VERSION.split('.').next() {
            return Err(format!("{}: simulation version does not match", spec.id).into());
        }
        Ok(())
    }
    pub fn board_path(&self, level: &LoadedLevel, reference: &BoardReference) -> Result<PathBuf> {
        let folder = level
            .path
            .parent()
            .ok_or("Level has no folder")?
            .canonicalize()?;
        let path = folder
            .join(&reference.board)
            .canonicalize()
            .map_err(|error| format!("{}: {error}", reference.board))?;
        if !path.starts_with(&folder) {
            return Err("Board path leaves the level folder".into());
        }
        Ok(path)
    }
    pub fn load_board(
        &self,
        level: &LoadedLevel,
        reference: &BoardReference,
    ) -> Result<BoardSnapshot> {
        let board: BoardSnapshot = read_json(&self.board_path(level, reference)?)?;
        canonicalize(&board, &self.catalog)?;
        Ok(board)
    }
    /// A supplied part (same ID and type as a part of the given board, locked
    /// or not) is usable before its palette unlock. A new copy still needs its
    /// normal unlock, even when it uses the same part type.
    pub fn check_board_unlocks(&self, level: &LevelSpec, board: &BoardSnapshot) -> Result<()> {
        let world = serde_json::to_value(level.world)?;
        let rank = |name: &str| {
            expected::LEVELS
                .iter()
                .position(|row| row.world == name)
                .ok_or_else(|| format!("Unknown unlock world {name}"))
        };
        let level_rank = rank(world.as_str().ok_or("Invalid world name")?)?;
        for part in &board.parts {
            let supplied = level
                .given
                .parts
                .iter()
                .any(|given| given.id == part.id && given.part_type == part.part_type);
            if supplied {
                continue;
            }
            let spec = self
                .catalog
                .parts
                .get(&part.part_type)
                .ok_or_else(|| format!("Unknown reference part {}", part.part_type))?;
            // The separate Path catalog names its planetary group by span.
            // Its campaign unlock is the Light world, after Metal and Fabric.
            let unlock_world =
                if spec.behaviour == BehaviourKind::Path && spec.unlock_world == "planet" {
                    "light"
                } else {
                    &spec.unlock_world
                };
            if rank(unlock_world)? > level_rank {
                return Err(format!(
                    "{}: required part {} ({}) unlocks in later world {}; only a supplied part is exempt",
                    level.id, part.id, part.part_type, spec.unlock_world
                )
                .into());
            }
        }
        Ok(())
    }
    pub fn check_reference_unlocks(&self, level: &LoadedLevel) -> Result<()> {
        for reference in std::iter::once(&level.spec.reference).chain(&level.spec.alternatives) {
            self.check_board_unlocks(&level.spec, &self.load_board(level, reference)?)?;
            for checkpoint in self.run_fixture(level, reference)?.checkpoints {
                self.check_board_unlocks(&level.spec, &checkpoint.board)?;
            }
        }
        Ok(())
    }
    pub fn run_fixture(
        &self,
        level: &LoadedLevel,
        reference: &BoardReference,
    ) -> Result<RunFixture> {
        let path = self
            .board_path(level, reference)?
            .with_extension("run.json");
        if path.exists() {
            read_json(&path)
        } else {
            Ok(RunFixture::default())
        }
    }
    pub fn text_path(&self, level: &LoadedLevel, locale: &str) -> Result<PathBuf> {
        if !LOCALES.contains(&locale) {
            return Err(format!("Unknown locale {locale}").into());
        }
        let base = self.content.join("text").join(locale);
        let folder = if self.is_reserve(level) {
            base.join("daily-reserve")
        } else {
            let row = expected::LEVELS
                .iter()
                .find(|row| row.id == level.spec.id)
                .ok_or("Missing campaign row")?;
            base.join("levels").join(row.world)
        };
        Ok(folder.join(format!("{}.json", level.spec.id)))
    }
    pub fn text(&self, level: &LoadedLevel, locale: &str) -> Result<LevelText> {
        let text: LevelText = read_json(&self.text_path(level, locale)?)?;
        validate::validate_level_text(&level.spec, &text)?;
        Ok(text)
    }
    pub fn selected_levels(&self, selector: Option<&str>) -> Result<Vec<LoadedLevel>> {
        self.selected_levels_with(selector, Self::load_level)
    }
    pub(crate) fn selected_translation_levels(
        &self,
        selector: Option<&str>,
    ) -> Result<Vec<LoadedLevel>> {
        self.selected_levels_with(selector, Self::load_translation_level)
    }
    fn selected_levels_with(
        &self,
        selector: Option<&str>,
        load: fn(&Self, &str) -> Result<LoadedLevel>,
    ) -> Result<Vec<LoadedLevel>> {
        if selector == Some("daily-reserve") {
            return self.daily_reserve();
        }
        if let Some(id) = selector.filter(|id| id.starts_with("reserve-") && !id.contains(',')) {
            return Ok(vec![self.load_reserve(id)?]);
        }
        if let Some(value) = selector.filter(|value| value.contains(',')) {
            let mut levels = BTreeMap::new();
            for selector in value.split(',').map(str::trim) {
                if selector.is_empty() {
                    return Err("Each campaign selector must name a world or level".into());
                }
                for level in self.selected_levels_with(Some(selector), load)? {
                    levels.insert(level.spec.id.clone(), level);
                }
            }
            // Keep campaign order and remove overlap between a world and an ID.
            let mut ordered: Vec<_> = expected::LEVELS
                .iter()
                .filter_map(|row| levels.remove(row.id))
                .collect();
            ordered.extend(levels.into_values());
            return Ok(ordered);
        }
        let rows: Vec<_> = match selector {
            Some("all") => expected::LEVELS.iter().collect(),
            Some(value) if value.contains('-') => {
                expected::LEVELS.iter().filter(|r| r.id == value).collect()
            }
            Some(world) => expected::LEVELS
                .iter()
                .filter(|r| r.world == world)
                .collect(),
            None => expected::LEVELS.iter().collect(),
        };
        if rows.is_empty() {
            return Err("The selector matches no campaign levels".into());
        }
        rows.into_iter().map(|row| load(self, row.id)).collect()
    }
    pub fn inventory(&self) -> Inventory {
        let mut missing = vec![];
        let mut levels = 0;
        let mut challenges = 0;
        for row in expected::LEVELS {
            let path = self
                .content
                .join("levels")
                .join(row.world)
                .join(format!("{}.json", row.id));
            if path.is_file() {
                levels += 1;
            } else {
                missing.push(format!("levels/{}/{}.json", row.world, row.id));
            }
            for locale in LOCALES {
                let path = self
                    .content
                    .join("text")
                    .join(locale)
                    .join("levels")
                    .join(row.world)
                    .join(format!("{}.json", row.id));
                if !path.is_file() {
                    missing.push(format!(
                        "text/{locale}/levels/{}/{}.json",
                        row.world, row.id
                    ));
                }
            }
        }
        for id in expected::CORE_BOSSES {
            let file = format!("core/{id}.json");
            if self.content.join(&file).is_file() {
                levels += 1;
            } else {
                missing.push(file);
            }
            for locale in LOCALES {
                let file = format!("text/{locale}/levels/core/{id}.json");
                if !self.content.join(&file).is_file() {
                    missing.push(file);
                }
            }
        }
        for id in expected::CHALLENGES {
            if self
                .content
                .join("challenges")
                .join(format!("{id}.json"))
                .is_file()
            {
                challenges += 1;
            } else {
                missing.push(format!("challenges/{id}.json"));
            }
            for locale in LOCALES {
                if !self
                    .content
                    .join("text")
                    .join(locale)
                    .join("challenges")
                    .join(format!("{id}.json"))
                    .is_file()
                {
                    missing.push(format!("text/{locale}/challenges/{id}.json"));
                }
            }
        }
        Inventory {
            complete: missing.is_empty(),
            levels,
            expected_levels: expected::CAMPAIGN_LEVEL_COUNT,
            challenges,
            expected_challenges: expected::CHALLENGES.len(),
            missing,
        }
    }
    pub fn challenge(&self, id: &str) -> Result<ChallengeSpec> {
        let challenge = self.challenge_draft(id)?;
        if challenge.id != id {
            return Err("Challenge id does not match its file name".into());
        }
        let ids = expected::LEVELS
            .iter()
            .map(|row| row.id.to_string())
            .collect();
        validate::validate_challenge(&challenge, &self.catalog, &ids)?;
        Ok(challenge)
    }
    /// Read a challenge file and fill the stage defaults. No challenge rule runs.
    /// A missing stage level id becomes <id>-sN, a missing order becomes N, and a
    /// missing world becomes the latest campaign world of the prerequisites.
    pub fn challenge_draft(&self, id: &str) -> Result<ChallengeSpec> {
        let path = self.content.join("challenges").join(format!("{id}.json"));
        let raw = fs::read(&path)?;
        let mut value: serde_json::Value = serde_json::from_slice(&raw)?;
        // Queue sources require raw numeric tokens and explicit stage identity.
        let has_queue = id == "work-queue"
            || value["stages"].as_array().is_some_and(|stages| {
                stages
                    .iter()
                    .any(|stage| stage["level"]["lab"]["kind"] == "workQueue")
            });
        let strict_queue = if has_queue {
            Some(serde_json::from_slice::<ChallengeSpec>(&raw)?)
        } else {
            None
        };
        let prerequisites: Vec<String> = value["prerequisites"]
            .as_array()
            .map(|items| {
                items
                    .iter()
                    .filter_map(|item| item.as_str().map(str::to_owned))
                    .collect()
            })
            .unwrap_or_default();
        let world = crate::challenge::generic::prerequisite_world(&prerequisites)
            .unwrap_or("signal")
            .to_owned();
        let stages = value["stages"]
            .as_array_mut()
            .ok_or("Challenge stages must be an array")?;
        for (index, stage) in stages.iter_mut().enumerate() {
            let stage_id = stage["id"]
                .as_str()
                .ok_or("Stage id is required")?
                .to_owned();
            let level = stage["level"]
                .as_object_mut()
                .ok_or("Stage level must be an object")?;
            level
                .entry("id")
                .or_insert_with(|| serde_json::json!(format!("{id}-{stage_id}")));
            level
                .entry("world")
                .or_insert_with(|| serde_json::json!(world));
            level
                .entry("order")
                .or_insert_with(|| serde_json::json!(index + 1));
        }
        Ok(match strict_queue {
            Some(challenge) => challenge,
            None => serde_json::from_value(value)?,
        })
    }
}
