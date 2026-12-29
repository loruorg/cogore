//! Synthetic contract fixtures. These are not authored boss acceptance results.
use cogore_content::*;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::PathBuf,
};

fn catalog() -> PartCatalog {
    let mut catalog = PartCatalog {
        version: "1".into(),
        ..Default::default()
    };
    let root =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../packages/content/catalog/parts");
    for entry in fs::read_dir(root).unwrap() {
        let path = entry.unwrap().path();
        if path
            .extension()
            .is_some_and(|extension| extension == "json")
        {
            let part: PartSpec = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
            assert!(catalog.parts.insert(part.id.clone(), part).is_none());
        }
    }
    catalog
}

fn teaching_concepts() -> BTreeMap<CoreLevelId, BTreeSet<ConceptId>> {
    BTreeMap::from([
        (
            CoreLevelId::Scale01,
            BTreeSet::from([ConceptId::LoadBalancing]),
        ),
        (
            CoreLevelId::Signal15,
            BTreeSet::from([ConceptId::DataPlacement]),
        ),
        (
            CoreLevelId::Signal02,
            BTreeSet::from([ConceptId::FailureDomains]),
        ),
        (CoreLevelId::Signal03, BTreeSet::from([ConceptId::Latency])),
        (
            CoreLevelId::Scale08,
            BTreeSet::from([ConceptId::Partitioning]),
        ),
        (
            CoreLevelId::Scale10,
            BTreeSet::from([ConceptId::DataPlacement]),
        ),
        (CoreLevelId::Cache02, BTreeSet::from([ConceptId::Caching])),
        (
            CoreLevelId::Light01,
            BTreeSet::from([ConceptId::Propagation]),
        ),
        (CoreLevelId::Light02, BTreeSet::from([ConceptId::Transport])),
        (
            CoreLevelId::Store07,
            BTreeSet::from([ConceptId::Replication]),
        ),
    ])
}

fn fixture(id: CoreBossId) -> CoreBossSpec {
    let level: LevelSpec = serde_json::from_str(include_str!(
        "../../../packages/content/levels/signal/signal-01.json"
    ))
    .unwrap();
    let review_levels = match id {
        CoreBossId::Shortener => BTreeMap::from([
            (ConceptId::LoadBalancing, CoreLevelId::Scale01),
            (ConceptId::DataPlacement, CoreLevelId::Signal15),
            (ConceptId::FailureDomains, CoreLevelId::Signal02),
        ]),
        CoreBossId::Likes => BTreeMap::from([
            (ConceptId::Partitioning, CoreLevelId::Scale08),
            (ConceptId::DataPlacement, CoreLevelId::Scale10),
            (ConceptId::Caching, CoreLevelId::Cache02),
        ]),
        CoreBossId::Continents => BTreeMap::from([
            (ConceptId::Propagation, CoreLevelId::Light01),
            (ConceptId::Transport, CoreLevelId::Light02),
            (ConceptId::Replication, CoreLevelId::Store07),
        ]),
    };
    let burn_in = BurnIn {
        seed: level.seed + 1,
        events: vec![Event::Fail {
            at: 30.0,
            part: Some(level.given.parts[0].id.clone()),
            zone: None,
            duration: Some(1.0),
        }],
    };
    CoreBossSpec {
        id,
        stages: std::array::from_fn(|index| {
            let mut level = level.clone();
            let stage = format!("s{}", index + 1);
            level.id = format!("{}-{stage}", id.as_str());
            level.order = index as u32 + 1;
            level.world = id.world();
            level.concepts = review_levels.keys().map(|id| id.as_str().into()).collect();
            ChallengeStage {
                id: stage,
                level,
                carry_board: index > 0,
            }
        }),
        review_levels,
        burn_in,
    }
}

#[test]
fn three_named_bosses_keep_three_stages_and_exact_wire_identity() {
    let catalog = catalog();
    for id in CoreBossId::ALL {
        let boss = fixture(id);
        boss.validate(&catalog, &teaching_concepts()).unwrap();
        let bytes = serde_json::to_vec(&boss).unwrap();
        let decoded: CoreBossSpec = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(serde_json::to_vec(&decoded).unwrap(), bytes);
        let value = serde_json::to_value(&boss).unwrap();
        assert_eq!(value["id"], id.as_str());
        for length in [0, 1, 2, 4] {
            let mut bad = value.clone();
            bad["stages"] = serde_json::json!(vec![value["stages"][0].clone(); length]);
            assert!(serde_json::from_value::<CoreBossSpec>(bad).is_err());
        }
        let mut unknown = value;
        unknown["id"] = serde_json::json!("boss-other");
        assert!(serde_json::from_value::<CoreBossSpec>(unknown).is_err());
    }
}

#[test]
fn boss_validation_rejects_changed_stage_identity_type_carry_and_review_links() {
    let catalog = catalog();
    let good = fixture(CoreBossId::Shortener);
    for index in 0..3 {
        for mutate in [
            |stage: &mut ChallengeStage| stage.id = "other".into(),
            |stage: &mut ChallengeStage| stage.level.id = "signal-01".into(),
            |stage: &mut ChallengeStage| stage.level.order = 4,
            |stage: &mut ChallengeStage| stage.level.world = World::Signal,
            |stage: &mut ChallengeStage| stage.level.level_type = LevelType::Tune,
            |stage: &mut ChallengeStage| stage.carry_board = !stage.carry_board,
            |stage: &mut ChallengeStage| stage.level.concepts = vec!["unknown-concept".into()],
        ] {
            let mut bad = good.clone();
            mutate(&mut bad.stages[index]);
            assert!(bad.validate(&catalog, &teaching_concepts()).is_err());
        }
    }
    for replacement in [CoreLevelId::BossShortener, CoreLevelId::Light07] {
        let mut bad = good.clone();
        bad.review_levels
            .insert(ConceptId::FailureDomains, replacement);
        assert!(bad.validate(&catalog, &teaching_concepts()).is_err());
    }
    let mut missing = good.clone();
    missing.review_levels.remove(&ConceptId::FailureDomains);
    assert!(missing.validate(&catalog, &teaching_concepts()).is_err());
    let mut unrelated = good;
    unrelated.review_levels.remove(&ConceptId::FailureDomains);
    unrelated
        .review_levels
        .insert(ConceptId::Caching, CoreLevelId::Cache02);
    assert!(unrelated.validate(&catalog, &teaching_concepts()).is_err());
}

#[test]
fn boss_text_must_cover_the_same_three_valid_stage_texts() {
    let boss = fixture(CoreBossId::Shortener);
    let words: LevelText = serde_json::from_str(include_str!(
        "../../../packages/content/text/en/levels/signal/signal-01.json"
    ))
    .unwrap();
    let good = CoreBossText {
        title: "Three-stage fixture".into(),
        brief: "A local contract test.".into(),
        stages: boss
            .stages
            .iter()
            .map(|stage| (stage.id.clone(), words.clone()))
            .collect(),
    };
    boss.validate_text(&good).unwrap();
    for key in ["s1", "s2", "s3"] {
        let mut missing = good.clone();
        missing.stages.remove(key);
        assert!(boss.validate_text(&missing).is_err());
    }
    let mut bad = good.clone();
    bad.stages.get_mut("s2").unwrap().title.clear();
    assert!(boss.validate_text(&bad).is_err());
    let mut long = good;
    long.title = "x".repeat(41);
    assert!(boss.validate_text(&long).is_err());
}

#[test]
fn boss_rejects_wrong_chapter_mix_and_invalid_burn_in() {
    let catalog = catalog();
    let good = fixture(CoreBossId::Shortener);
    let mut older = good.clone();
    older
        .review_levels
        .insert(ConceptId::LoadBalancing, CoreLevelId::Signal01);
    let mut older_teaching = teaching_concepts();
    older_teaching.insert(
        CoreLevelId::Signal01,
        BTreeSet::from([ConceptId::LoadBalancing]),
    );
    assert!(
        older
            .validate(&catalog, &older_teaching)
            .unwrap_err()
            .to_string()
            .contains("two concepts from its chapter")
    );
    let mut current = good.clone();
    current
        .review_levels
        .insert(ConceptId::FailureDomains, CoreLevelId::Signal08);
    let mut current_teaching = teaching_concepts();
    current_teaching.insert(
        CoreLevelId::Signal08,
        BTreeSet::from([ConceptId::FailureDomains]),
    );
    assert!(
        current
            .validate(&catalog, &current_teaching)
            .unwrap_err()
            .to_string()
            .contains("two concepts from its chapter")
    );
    let mut same_seed = good.clone();
    same_seed.burn_in.seed = same_seed.stages[2].level.seed;
    assert!(same_seed.validate(&catalog, &teaching_concepts()).is_err());
    let mut empty = good.clone();
    empty.burn_in.events.clear();
    assert!(empty.validate(&catalog, &teaching_concepts()).is_err());
    let mut late = good;
    late.burn_in.events = vec![Event::Fail {
        at: 900.0,
        part: Some("unknown".into()),
        zone: None,
        duration: Some(1.0),
    }];
    assert!(late.validate(&catalog, &teaching_concepts()).is_err());
}

#[test]
fn review_links_require_actual_teaching_concepts_even_in_the_right_chapter() {
    let catalog = catalog();
    let good = fixture(CoreBossId::Shortener);
    let mut wrong = good.clone();
    wrong
        .review_levels
        .insert(ConceptId::FailureDomains, CoreLevelId::Signal03);
    let error = wrong.validate(&catalog, &teaching_concepts()).unwrap_err();
    assert!(error.to_string().contains("teach its mapped concept"));
    let mut missing = teaching_concepts();
    missing.remove(&CoreLevelId::Scale01);
    assert!(good.validate(&catalog, &missing).is_err());
    assert!(good.validate(&catalog, &BTreeMap::new()).is_err());
}
