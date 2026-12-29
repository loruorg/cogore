//! Versioned concept and core-path contracts. Existing lessons keep their old tags.
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use ts_rs::TS;

pub const TAXONOMY_VERSION: u32 = 1;
pub const CORE_PATH_VERSION: u32 = 1;

macro_rules! curriculum_ids {
    ($(#[$meta:meta])* $name:ident { $($variant:ident => $wire:literal,)+ }) => {
        $(#[$meta])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash,
            Serialize, Deserialize, JsonSchema, TS)]
        pub enum $name {
            $(#[serde(rename = $wire)] $variant,)+
        }
        impl $name {
            pub const ALL: &'static [Self] = &[$(Self::$variant,)+];
            pub const fn as_str(self) -> &'static str {
                match self { $(Self::$variant => $wire,)+ }
            }
        }
    };
}

curriculum_ids! {
    /// The closed set of forty concept IDs.
    ConceptId {
        Latency => "latency",
        Capacity => "capacity",
        Concurrency => "concurrency",
        Queueing => "queueing",
        Bandwidth => "bandwidth",
        Cost => "cost",
        Caching => "caching",
        Freshness => "freshness",
        DataPlacement => "data-placement",
        LoadBalancing => "load-balancing",
        FailureDomains => "failure-domains",
        AsyncWork => "async-work",
        Backpressure => "backpressure",
        Delivery => "delivery",
        Idempotency => "idempotency",
        Retries => "retries",
        Deadlines => "deadlines",
        Availability => "availability",
        Replication => "replication",
        Consistency => "consistency",
        Coordination => "coordination",
        Transactions => "transactions",
        Partitioning => "partitioning",
        DataModels => "data-models",
        Indexing => "indexing",
        Storage => "storage",
        Recovery => "recovery",
        Observability => "observability",
        Deployment => "deployment",
        Authentication => "authentication",
        Authorization => "authorization",
        Cryptography => "cryptography",
        TrustBoundaries => "trust-boundaries",
        DataPipelines => "data-pipelines",
        ModelQuality => "model-quality",
        Inference => "inference",
        DistributedCompute => "distributed-compute",
        MemoryHierarchy => "memory-hierarchy",
        Propagation => "propagation",
        Transport => "transport",
    }
}

curriculum_ids! {
    /// Core chapters in their required order.
    ChapterId {
        OneMachine => "one-machine",
        Caching => "caching",
        ManyMachines => "many-machines",
        Queues => "queues",
        Failure => "failure",
        Copies => "copies",
        Partitions => "partitions",
        Planet => "planet",
    }
}

curriculum_ids! {
    /// Core levels in their required order, including the three new named bosses.
    CoreLevelId {
        Signal01 => "signal-01",
        Signal03 => "signal-03",
        Metal01 => "metal-01",
        Signal02 => "signal-02",
        Signal05 => "signal-05",
        Signal11 => "signal-11",
        Signal20 => "signal-20",
        Cache02 => "cache-02",
        Cache03 => "cache-03",
        Cache04 => "cache-04",
        Cache07 => "cache-07",
        Cache20 => "cache-20",
        Signal08 => "signal-08",
        Scale01 => "scale-01",
        Signal15 => "signal-15",
        BossShortener => "boss-shortener",
        Queue01 => "queue-01",
        Signal09 => "signal-09",
        Queue11 => "queue-11",
        Queue04 => "queue-04",
        Queue20 => "queue-20",
        Guard01 => "guard-01",
        Queue19 => "queue-19",
        Guard17 => "guard-17",
        Metal11 => "metal-11",
        Guard20 => "guard-20",
        Store07 => "store-07",
        Store08 => "store-08",
        Quorum01 => "quorum-01",
        Quorum04 => "quorum-04",
        Quorum08 => "quorum-08",
        Quorum28 => "quorum-28",
        Scale08 => "scale-08",
        Scale10 => "scale-10",
        Scale15 => "scale-15",
        Fabric03 => "fabric-03",
        BossLikes => "boss-likes",
        Light01 => "light-01",
        Light02 => "light-02",
        Light07 => "light-07",
        BossContinents => "boss-continents",
    }
}

curriculum_ids! {
    /// Depth worlds. This does not change the legacy LevelSpec world field.
    DepthWorldId {
        Signal => "signal",
        Metal => "metal",
        Cache => "cache",
        Scale => "scale",
        Wire => "wire",
        Queue => "queue",
        Flow => "flow",
        Lock => "lock",
        Chain => "chain",
        Guard => "guard",
        Watch => "watch",
        Store => "store",
        Quorum => "quorum",
        Fabric => "fabric",
        Model => "model",
        Agent => "agent",
        Light => "light",
        Pixel => "pixel",
    }
}

const CHAPTER_LEVELS: [&[CoreLevelId]; 8] = [
    &[
        CoreLevelId::Signal01,
        CoreLevelId::Signal03,
        CoreLevelId::Metal01,
        CoreLevelId::Signal02,
        CoreLevelId::Signal05,
        CoreLevelId::Signal11,
        CoreLevelId::Signal20,
    ],
    &[
        CoreLevelId::Cache02,
        CoreLevelId::Cache03,
        CoreLevelId::Cache04,
        CoreLevelId::Cache07,
        CoreLevelId::Cache20,
    ],
    &[
        CoreLevelId::Signal08,
        CoreLevelId::Scale01,
        CoreLevelId::Signal15,
        CoreLevelId::BossShortener,
    ],
    &[
        CoreLevelId::Queue01,
        CoreLevelId::Signal09,
        CoreLevelId::Queue11,
        CoreLevelId::Queue04,
        CoreLevelId::Queue20,
    ],
    &[
        CoreLevelId::Guard01,
        CoreLevelId::Queue19,
        CoreLevelId::Guard17,
        CoreLevelId::Metal11,
        CoreLevelId::Guard20,
    ],
    &[
        CoreLevelId::Store07,
        CoreLevelId::Store08,
        CoreLevelId::Quorum01,
        CoreLevelId::Quorum04,
        CoreLevelId::Quorum08,
        CoreLevelId::Quorum28,
    ],
    &[
        CoreLevelId::Scale08,
        CoreLevelId::Scale10,
        CoreLevelId::Scale15,
        CoreLevelId::Fabric03,
        CoreLevelId::BossLikes,
    ],
    &[
        CoreLevelId::Light01,
        CoreLevelId::Light02,
        CoreLevelId::Light07,
        CoreLevelId::BossContinents,
    ],
];

impl CoreLevelId {
    /// The chapter that teaches this core level, in the fixed path contract.
    pub fn chapter(self) -> ChapterId {
        let index = CHAPTER_LEVELS
            .iter()
            .position(|levels| levels.contains(&self))
            .expect("every CoreLevelId belongs to a chapter");
        ChapterId::ALL[index]
    }
}

const CHAPTER_WORLDS: [&[DepthWorldId]; 8] = [
    &[DepthWorldId::Signal, DepthWorldId::Metal],
    &[DepthWorldId::Cache],
    &[DepthWorldId::Scale, DepthWorldId::Wire],
    &[
        DepthWorldId::Queue,
        DepthWorldId::Flow,
        DepthWorldId::Lock,
        DepthWorldId::Chain,
    ],
    &[DepthWorldId::Guard, DepthWorldId::Watch],
    &[DepthWorldId::Store, DepthWorldId::Quorum],
    &[
        DepthWorldId::Fabric,
        DepthWorldId::Model,
        DepthWorldId::Agent,
    ],
    &[DepthWorldId::Light, DepthWorldId::Pixel],
];

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TaxonomyConcept {
    pub id: ConceptId,
    pub title_key: String,
    pub summary_key: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConceptTaxonomy {
    #[schemars(range(min = 1, max = 1))]
    pub version: u32,
    #[schemars(length(min = 40, max = 40))]
    pub concepts: Vec<TaxonomyConcept>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub enum CoreUnlockPolicy {
    ContiguousPassPrefix,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub enum DepthUnlockPolicy {
    ChapterEntry,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub enum CoreCompletionPolicy {
    AllCorePassed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CoreUnlock {
    pub core: CoreUnlockPolicy,
    pub depth: DepthUnlockPolicy,
    pub completion: CoreCompletionPolicy,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CoreChapter {
    pub id: ChapterId,
    pub title_key: String,
    #[schemars(length(min = 1, max = 7), extend("uniqueItems" = true))]
    pub levels: Vec<CoreLevelId>,
    pub boss: CoreLevelId,
    #[schemars(length(min = 1, max = 4), extend("uniqueItems" = true))]
    pub opens_worlds: Vec<DepthWorldId>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CorePath {
    #[schemars(range(min = 1, max = 1))]
    pub version: u32,
    #[schemars(range(min = 1, max = 1))]
    pub taxonomy_version: u32,
    pub unlock: CoreUnlock,
    #[schemars(length(min = 8, max = 8))]
    pub chapters: Vec<CoreChapter>,
}

/// Calculated from passes already checked against the active content version.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CoreProgress {
    #[schemars(range(max = 41))]
    pub passed_prefix: u8,
    pub next: Option<CoreLevelId>,
    pub unlocked_core: Vec<CoreLevelId>,
    pub chapters: Vec<ChapterId>,
    pub worlds: Vec<DepthWorldId>,
    pub complete: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum CurriculumError {
    #[error("Unsupported taxonomy version")]
    TaxonomyVersion,
    #[error("Taxonomy must contain all forty concepts once")]
    ConceptSet,
    #[error("Invalid locale keys for concept {0:?}")]
    ConceptKeys(ConceptId),
    #[error("Unsupported core path version")]
    PathVersion,
    #[error("Core path must contain eight chapters")]
    ChapterCount,
    #[error("Invalid chapter order")]
    ChapterOrder,
    #[error("Invalid title key for chapter {0:?}")]
    ChapterTitle(ChapterId),
    #[error("Invalid core level order in chapter {0:?}")]
    LevelOrder(ChapterId),
    #[error("Invalid boss in chapter {0:?}")]
    Boss(ChapterId),
    #[error("Invalid depth worlds in chapter {0:?}")]
    DepthWorlds(ChapterId),
}

impl ConceptTaxonomy {
    pub fn validate(&self) -> Result<(), CurriculumError> {
        if self.version != TAXONOMY_VERSION {
            return Err(CurriculumError::TaxonomyVersion);
        }
        let ids: BTreeSet<_> = self.concepts.iter().map(|row| row.id).collect();
        if self.concepts.len() != ConceptId::ALL.len() || ids.len() != ConceptId::ALL.len() {
            return Err(CurriculumError::ConceptSet);
        }
        for row in &self.concepts {
            let id = row.id.as_str();
            if row.title_key != format!("concept.{id}.title")
                || row.summary_key != format!("concept.{id}.summary")
            {
                return Err(CurriculumError::ConceptKeys(row.id));
            }
        }
        Ok(())
    }
}

impl CorePath {
    pub fn validate(&self) -> Result<(), CurriculumError> {
        if self.version != CORE_PATH_VERSION || self.taxonomy_version != TAXONOMY_VERSION {
            return Err(CurriculumError::PathVersion);
        }
        if self.chapters.len() != ChapterId::ALL.len() {
            return Err(CurriculumError::ChapterCount);
        }
        for (index, chapter) in self.chapters.iter().enumerate() {
            if chapter.id != ChapterId::ALL[index] {
                return Err(CurriculumError::ChapterOrder);
            }
            if chapter.title_key != format!("core.chapter.{}", chapter.id.as_str()) {
                return Err(CurriculumError::ChapterTitle(chapter.id));
            }
            if chapter.levels != CHAPTER_LEVELS[index] {
                return Err(CurriculumError::LevelOrder(chapter.id));
            }
            if Some(&chapter.boss) != CHAPTER_LEVELS[index].last() {
                return Err(CurriculumError::Boss(chapter.id));
            }
            if chapter.opens_worlds != CHAPTER_WORLDS[index] {
                return Err(CurriculumError::DepthWorlds(chapter.id));
            }
        }
        Ok(())
    }

    /// Ignore unrelated or out-of-order passes until every earlier core step passes.
    /// The caller must supply only passes valid for the active content version.
    /// This method does not grant access from an old or unverified result.
    pub fn progress(&self, passed: &BTreeSet<String>) -> Result<CoreProgress, CurriculumError> {
        self.validate()?;
        let prefix = CoreLevelId::ALL
            .iter()
            .take_while(|id| passed.contains(id.as_str()))
            .count();
        let mut chapters = Vec::new();
        let mut worlds = Vec::new();
        let mut offset = 0;
        for chapter in &self.chapters {
            if offset <= prefix {
                chapters.push(chapter.id);
                worlds.extend_from_slice(&chapter.opens_worlds);
            }
            offset += chapter.levels.len();
        }
        Ok(CoreProgress {
            passed_prefix: prefix as u8,
            next: CoreLevelId::ALL.get(prefix).copied(),
            unlocked_core: CoreLevelId::ALL[..(prefix + 1).min(CoreLevelId::ALL.len())].to_vec(),
            chapters,
            worlds,
            complete: prefix == CoreLevelId::ALL.len(),
        })
    }
}
