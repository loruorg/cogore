use super::*;
use cogore_content::{BuiltLevel, ChallengeSpec, PartCatalog};
use cogore_sim::resources::Resources;
use serde_json::{Value, json};
use std::collections::BTreeMap;

fn fixture(v2: bool) -> CorePack {
    let author: Value = serde_json::from_str(include_str!(
        "../../../../../packages/board/src/model/queue-v2.fixture.json"
    ))
    .unwrap();
    let spec: ChallengeSpec = if v2 {
        serde_json::from_value(author["challenge"].clone()).unwrap()
    } else {
        serde_json::from_str(include_str!(
            "../../../../cli/tests/fixtures/work-queue-v1/challenges/work-queue.json"
        ))
        .unwrap()
    };
    let base = Resources::builtin();
    let selected: PartCatalog = serde_json::from_value(author["catalog"].clone()).unwrap();
    let mut prices = base.prices.clone();
    prices.version = spec.stages[0].level.price_table.clone();
    if v2 {
        for id in selected.parts.keys() {
            prices.items.insert(
                id.clone(),
                serde_json::from_value(
                    json!({"unit":"month","usd":if id=="queue.producer" {0} else {4}}),
                )
                .unwrap(),
            );
        }
    }
    let stages = spec
        .stages
        .iter()
        .map(|stage| {
            (
                stage.id.clone(),
                BuiltLevel {
                    spec: stage.level.clone(),
                    par: cogore_content::ParValues {
                        cost_usd_month: 32.,
                        p99_ms: 0.,
                        parts: 3,
                    },
                    boards: BTreeMap::new(),
                },
            )
        })
        .collect();
    CorePack {
        schema: 1,
        content_version: "resource-boundary-test".into(),
        sim_version: cogore_sim::SIM_VERSION.into(),
        catalog: base.catalog.clone(),
        work_queue_v2_catalog: v2.then_some(selected),
        protocols: base.protocols.clone(),
        network: base.network.clone(),
        prices: BTreeMap::from([(prices.version.clone(), prices)]),
        levels: BTreeMap::new(),
        challenges: BTreeMap::from([("work-queue".into(), BuiltChallenge { spec, stages })]),
        bosses: None,
        concepts: BTreeMap::new(),
        comparisons: BTreeMap::new(),
        daily_reserve: BTreeMap::new(),
        duel_pool: vec![],
    }
}
fn hash(pack: &CorePack) -> [u8; 32] {
    source_hash(
        pack,
        &pack.challenges["work-queue"],
        &RequestId("queue-resource-test".into()),
    )
    .ok()
    .expect("valid source")
}
#[test]
fn v1_source_hash_keeps_its_original_domain_and_fields() {
    let pack = fixture(false);
    let challenge = &pack.challenges["work-queue"];
    let old = serde_json::to_vec(&(
        "challenge-source-v1",
        &pack.content_version,
        &pack.sim_version,
        challenge,
        &pack.catalog,
        &pack.protocols,
        &pack.network,
        &pack.prices,
    ))
    .unwrap();
    assert_eq!(hash(&pack), *blake3::hash(&old).as_bytes());
}
#[test]
fn v2_source_hash_binds_the_full_selected_price_table() {
    let mut pack = fixture(true);
    let before = hash(&pack);
    let version = pack.challenges["work-queue"].spec.stages[0]
        .level
        .price_table
        .clone();
    let prices = pack.prices.get_mut(&version).unwrap();
    // Even an unused entry is part of the selected native resource view.
    prices.items.get_mut("queue.timer").unwrap().usd += 1.;
    assert_ne!(before, hash(&pack));
}
#[test]
fn api_target_rejects_missing_or_changed_v2_resources() {
    for case in 0..3 {
        let mut pack = fixture(true);
        match case {
            0 => pack.work_queue_v2_catalog = None,
            1 => pack.catalog.version = "wrong".into(),
            _ => {
                pack.work_queue_v2_catalog
                    .as_mut()
                    .unwrap()
                    .parts
                    .remove("queue.timer");
            }
        }
        assert!(
            PreparedSource::compute(Arc::new(pack), &RequestId("queue-resource-test".into()))
                .resolve(
                    "challenge:work-queue:s1",
                    &RequestId("queue-resource-test".into())
                )
                .is_err()
        );
    }
}

#[tokio::test]
async fn cached_sources_keep_exact_v1_and_v2_hash_bytes() {
    let cache = SourceCache::default();
    let id = RequestId("queue-cache-test".into());
    for v2 in [false, true] {
        let pack = Arc::new(fixture(v2));
        let expected = hash(&pack);
        let source = cache.prepare(&pack, &id).await.ok().unwrap();
        assert_eq!(source.hash, Some(expected));
        assert_eq!(
            source
                .resolve("challenge:work-queue:s1", &id)
                .ok()
                .unwrap()
                .source_hash,
            expected
        );
        let reused = cache.prepare(&pack, &id).await.ok().unwrap();
        assert!(Arc::ptr_eq(&source, &reused));
    }
}

#[tokio::test]
async fn cached_source_cannot_hide_changed_pack_authority_with_the_same_versions() {
    let cache = SourceCache::default();
    let id = RequestId("queue-cache-test".into());
    let mut pack = Arc::new(fixture(true));
    let original = cache.prepare(&pack, &id).await.ok().unwrap();
    assert!(Arc::get_mut(&mut pack).is_none());
    let version = pack.content_version.clone();
    Arc::make_mut(&mut pack)
        .challenges
        .get_mut("work-queue")
        .unwrap()
        .spec
        .burn_in
        .seed += 1;
    assert_eq!(pack.content_version, version);
    assert!(!original.matches(&pack));
    let changed = cache.prepare(&pack, &id).await.ok().unwrap();
    assert_eq!(changed.hash, Some(hash(&pack)));
    assert_ne!(original.hash, changed.hash);
    // Alternating two cloned states must use each state's actual pack.
    let old_again = cache.prepare(&original.pack, &id).await.ok().unwrap();
    assert_eq!(old_again.hash, original.hash);
    assert!(old_again.matches(&original.pack));
    assert!(!old_again.matches(&pack));
    Arc::make_mut(&mut pack).work_queue_v2_catalog = None;
    let invalid = cache.prepare(&pack, &id).await.ok().unwrap();
    assert!(invalid.hash.is_none());
    assert!(invalid.resolve("challenge:work-queue:s1", &id).is_err());
    let recovered = cache.prepare(&original.pack, &id).await.ok().unwrap();
    assert_eq!(recovered.hash, original.hash);
}

#[tokio::test]
async fn concurrent_source_preparation_uses_one_checked_result() {
    let cache = SourceCache::default();
    let id = RequestId("queue-cache-test".into());
    let pack = Arc::new(fixture(true));
    let (first, second) = tokio::join!(cache.prepare(&pack, &id), cache.prepare(&pack, &id));
    let first = first.ok().unwrap();
    let second = second.ok().unwrap();
    assert!(Arc::ptr_eq(&first, &second));
    assert_eq!(first.hash, Some(hash(&pack)));
}

#[tokio::test]
async fn same_version_challenge_stage_catalog_and_price_changes_use_new_authority() {
    let id = RequestId("queue-cache-test".into());
    for change in 0..4 {
        let cache = SourceCache::default();
        let original = Arc::new(fixture(true));
        let before = cache.prepare(&original, &id).await.ok().unwrap();
        let mut changed = (*original).clone();
        match change {
            0 => {
                changed
                    .challenges
                    .get_mut("work-queue")
                    .unwrap()
                    .spec
                    .burn_in
                    .seed += 1
            }
            1 => {
                changed
                    .challenges
                    .get_mut("work-queue")
                    .unwrap()
                    .stages
                    .get_mut("s1")
                    .unwrap()
                    .par
                    .cost_usd_month += 1.
            }
            2 => changed
                .work_queue_v2_catalog
                .as_mut()
                .unwrap()
                .parts
                .get_mut("queue.timer")
                .unwrap()
                .glyph
                .push('x'),
            _ => {
                let version = changed.challenges["work-queue"].spec.stages[0]
                    .level
                    .price_table
                    .clone();
                changed
                    .prices
                    .get_mut(&version)
                    .unwrap()
                    .items
                    .get_mut("queue.timer")
                    .unwrap()
                    .usd += 1.;
            }
        }
        assert_eq!(original.content_version, changed.content_version);
        assert_eq!(original.sim_version, changed.sim_version);
        let expected = source_hash(&changed, &changed.challenges["work-queue"], &id).ok();
        assert_ne!(before.hash, expected, "authority case {change}");
        let changed = Arc::new(changed);
        let after = cache.prepare(&changed, &id).await.ok().unwrap();
        assert_eq!(after.hash, expected, "authority case {change}");
        assert!(!Arc::ptr_eq(&before, &after));
        assert!(!after.matches(&original));
        assert!(after.matches(&changed));
    }
}
