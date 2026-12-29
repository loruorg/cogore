//! Three-stage core bosses. This contract does not grant release approval.
use crate::{
    BurnIn, ChallengeStage, ConceptId, CoreLevelId, LevelText, LevelType, PartCatalog,
    ValidationError, World, validate,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use ts_rs::TS;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
pub enum CoreBossId {
    #[serde(rename = "boss-shortener")]
    Shortener,
    #[serde(rename = "boss-likes")]
    Likes,
    #[serde(rename = "boss-continents")]
    Continents,
}

impl CoreBossId {
    pub const ALL: [Self; 3] = [Self::Shortener, Self::Likes, Self::Continents];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Shortener => "boss-shortener",
            Self::Likes => "boss-likes",
            Self::Continents => "boss-continents",
        }
    }

    pub const fn world(self) -> World {
        match self {
            Self::Shortener | Self::Likes => World::Scale,
            Self::Continents => World::Light,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CoreBossSpec {
    pub id: CoreBossId,
    pub stages: [ChallengeStage; 3],
    pub burn_in: BurnIn,
    /// Each tested concept links back to an earlier teaching level.
    pub review_levels: BTreeMap<ConceptId, CoreLevelId>,
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CoreBossText {
    #[schemars(length(min = 1, max = 40))]
    pub title: String,
    #[schemars(length(min = 1, max = 180))]
    pub brief: String,
    pub stages: BTreeMap<String, LevelText>,
}

impl CoreBossSpec {
    pub fn validate(
        &self,
        catalog: &PartCatalog,
        teaching_concepts: &BTreeMap<CoreLevelId, BTreeSet<ConceptId>>,
    ) -> Result<(), ValidationError> {
        let fail = |message| ValidationError::at("coreBoss", message);
        let boss_position = CoreLevelId::ALL
            .iter()
            .position(|id| id.as_str() == self.id.as_str())
            .ok_or_else(|| fail("the boss is not in the core path"))?;
        if self.review_levels.len() != 3
            || self.review_levels.values().any(|id| {
                CoreLevelId::ALL
                    .iter()
                    .position(|known| known == id)
                    .is_none_or(|position| position >= boss_position)
            })
        {
            return Err(fail(
                "three tested concepts must link to earlier core levels",
            ));
        }
        if self.review_levels.iter().any(|(concept, level)| {
            !teaching_concepts
                .get(level)
                .is_some_and(|taught| taught.contains(concept))
        }) {
            return Err(fail("every review level must teach its mapped concept"));
        }
        let boss_chapter = CoreLevelId::ALL[boss_position].chapter();
        if self
            .review_levels
            .values()
            .filter(|id| id.chapter() == boss_chapter)
            .count()
            != 2
        {
            return Err(fail(
                "a boss must test two concepts from its chapter and one older concept",
            ));
        }
        let mut concepts = BTreeSet::new();
        for (index, stage) in self.stages.iter().enumerate() {
            let id = format!("s{}", index + 1);
            let level = &stage.level;
            if stage.id != id
                || level.id != format!("{}-{id}", self.id.as_str())
                || level.order != index as u32 + 1
                || level.world != self.id.world()
                || level.level_type != LevelType::Build
                || stage.carry_board != (index > 0)
            {
                return Err(fail(
                    "boss stages must be s1 through s3 and carry the Build board",
                ));
            }
            for concept in &level.concepts {
                let id = ConceptId::ALL
                    .iter()
                    .find(|id| id.as_str() == concept)
                    .ok_or_else(|| fail("boss stage concepts must use the current taxonomy"))?;
                concepts.insert(*id);
            }
            validate::validate_level(level, catalog)?;
        }
        if concepts != self.review_levels.keys().copied().collect() {
            return Err(fail(
                "review links must cover exactly the tested stage concepts",
            ));
        }
        let final_stage = &self.stages[2].level;
        if self.burn_in.seed == final_stage.seed || self.burn_in.events.is_empty() {
            return Err(fail(
                "burn-in needs a different seed and an additional event",
            ));
        }
        let mut burn_in = final_stage.clone();
        burn_in.seed = self.burn_in.seed;
        burn_in.events.extend(self.burn_in.events.iter().cloned());
        validate::validate_level(&burn_in, catalog)?;
        Ok(())
    }

    pub fn validate_text(&self, text: &CoreBossText) -> Result<(), ValidationError> {
        if text.title.trim().is_empty()
            || text.title.chars().count() > 40
            || text.brief.trim().is_empty()
            || text.brief.chars().count() > 180
            || text.stages.len() != 3
        {
            return Err(ValidationError::at(
                "coreBoss.text",
                "boss text is incomplete or too long",
            ));
        }
        for stage in &self.stages {
            let text = text.stages.get(&stage.id).ok_or_else(|| {
                ValidationError::at("coreBoss.text.stages", "every boss stage needs text")
            })?;
            validate::validate_level_text(&stage.level, text)?;
        }
        Ok(())
    }
}
