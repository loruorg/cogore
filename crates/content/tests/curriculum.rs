use cogore_content::curriculum::{
    ChapterId, ConceptId, ConceptTaxonomy, CoreLevelId, CorePath, CurriculumError, DepthWorldId,
};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use ts_rs::TS;

const TAXONOMY: &str = include_str!("../../../packages/content/concepts/taxonomy.json");
const PATH: &str = include_str!("../../../packages/content/core/path.json");
const CATALOG: &str = include_str!("catalog.md");

fn path() -> CorePath {
    serde_json::from_str(PATH).unwrap()
}

fn passes(ids: &[CoreLevelId]) -> BTreeSet<String> {
    ids.iter().map(|id| id.as_str().to_owned()).collect()
}

fn check_taxonomy(value: Value) -> bool {
    serde_json::from_value::<ConceptTaxonomy>(value).is_ok_and(|value| value.validate().is_ok())
}

fn check_path(value: Value) -> bool {
    serde_json::from_value::<CorePath>(value).is_ok_and(|value| value.validate().is_ok())
}

#[test]
fn shipped_data_round_trips_and_uses_exact_typed_sets() {
    let taxonomy: ConceptTaxonomy = serde_json::from_str(TAXONOMY).unwrap();
    taxonomy.validate().unwrap();
    let path = path();
    path.validate().unwrap();
    assert_eq!(ConceptId::ALL.len(), 40);
    assert_eq!(CoreLevelId::ALL.len(), 41);
    assert_eq!(ChapterId::ALL.len(), 8);
    assert_eq!(DepthWorldId::ALL.len(), 18);
    assert_eq!(
        taxonomy
            .concepts
            .iter()
            .map(|row| row.id)
            .collect::<BTreeSet<_>>(),
        ConceptId::ALL.iter().copied().collect()
    );
    assert_eq!(
        path.chapters
            .iter()
            .flat_map(|row| row.levels.iter().copied())
            .collect::<Vec<_>>(),
        CoreLevelId::ALL
    );
    assert_eq!(
        serde_json::to_value(taxonomy).unwrap(),
        serde_json::from_str::<Value>(TAXONOMY).unwrap()
    );
    assert_eq!(
        serde_json::to_value(path).unwrap(),
        serde_json::from_str::<Value>(PATH).unwrap()
    );
    for id in ConceptId::ALL {
        assert_eq!(serde_json::to_value(id).unwrap(), id.as_str());
    }
    for id in DepthWorldId::ALL {
        assert_eq!(serde_json::to_value(id).unwrap(), id.as_str());
    }
}

#[test]
fn all_forty_one_positions_match_current_appendix_a() {
    let table = CATALOG
        .split_once("### A.0 Core path")
        .unwrap()
        .1
        .split_once("### A.1 Signal")
        .unwrap()
        .0;
    let mut expected = vec![Vec::new(); 8];
    let mut position = 0;
    for line in table.lines() {
        let cells: Vec<_> = line.trim_matches('|').split('|').map(str::trim).collect();
        let Some(number) = cells.first().and_then(|value| value.parse::<usize>().ok()) else {
            continue;
        };
        position += 1;
        assert_eq!(number, position);
        let chapter = cells[1]
            .split_whitespace()
            .next()
            .unwrap()
            .parse::<usize>()
            .unwrap();
        expected[chapter - 1].push(cells[2]);
    }
    assert_eq!(position, 41);
    let path = path();
    for (chapter, ids) in path.chapters.iter().zip(expected) {
        assert_eq!(
            chapter
                .levels
                .iter()
                .map(|id| id.as_str())
                .collect::<Vec<_>>(),
            ids
        );
    }
    let named: Vec<_> = CoreLevelId::ALL
        .iter()
        .map(|id| id.as_str())
        .filter(|id| id.starts_with("boss-"))
        .collect();
    assert_eq!(named, ["boss-shortener", "boss-likes", "boss-continents"]);
}

#[test]
fn unknown_and_retired_ids_cannot_enter_typed_contracts() {
    for invalid in [
        json!("made-up"),
        json!("token economics"),
        json!(null),
        json!(3),
    ] {
        assert!(serde_json::from_value::<ConceptId>(invalid).is_err());
    }
    for invalid in ["signal-04", "signal-06", "boss-made-up", "metal-14"] {
        assert!(serde_json::from_value::<CoreLevelId>(json!(invalid)).is_err());
    }
    assert!(serde_json::from_value::<DepthWorldId>(json!("boss")).is_err());
    assert!(serde_json::from_value::<ChapterId>(json!("made-up")).is_err());
}

#[test]
fn taxonomy_rejects_unknown_missing_duplicate_and_wrong_keys() {
    let original: Value = serde_json::from_str(TAXONOMY).unwrap();
    for field in ["titleKey", "summaryKey"] {
        let mut bad = original.clone();
        bad["concepts"][0][field] = json!("concept.capacity.title");
        assert!(!check_taxonomy(bad));
    }
    let mut bad = original.clone();
    bad["concepts"][0]["id"] = json!("made-up");
    assert!(!check_taxonomy(bad));
    let mut bad = original.clone();
    bad["concepts"][0] = bad["concepts"][1].clone();
    assert!(!check_taxonomy(bad));
    let mut bad = original.clone();
    bad["concepts"].as_array_mut().unwrap().pop();
    assert!(!check_taxonomy(bad));
    let mut bad = original.clone();
    bad["version"] = json!(2);
    assert!(!check_taxonomy(bad));
    let mut bad = original.clone();
    bad["extra"] = json!(true);
    assert!(!check_taxonomy(bad));
    let mut bad = original;
    bad["concepts"][0]["extra"] = json!(true);
    assert!(!check_taxonomy(bad));
}

#[test]
fn path_rejects_changed_order_membership_boss_worlds_and_versions() {
    let mut bad = path();
    bad.chapters[0].levels.swap(0, 1);
    assert_eq!(
        bad.validate(),
        Err(CurriculumError::LevelOrder(ChapterId::OneMachine))
    );
    assert!(bad.progress(&BTreeSet::new()).is_err());
    let mut bad = path();
    bad.chapters[0].levels[0] = CoreLevelId::Cache02;
    assert!(bad.validate().is_err());
    let mut bad = path();
    bad.chapters[0].levels.pop();
    assert!(bad.validate().is_err());
    let mut bad = path();
    bad.chapters[0].boss = CoreLevelId::Signal01;
    assert_eq!(
        bad.validate(),
        Err(CurriculumError::Boss(ChapterId::OneMachine))
    );
    let mut bad = path();
    bad.chapters[0].opens_worlds = vec![DepthWorldId::Light];
    assert_eq!(
        bad.validate(),
        Err(CurriculumError::DepthWorlds(ChapterId::OneMachine))
    );
    let mut bad = path();
    bad.chapters[0].opens_worlds.push(DepthWorldId::Signal);
    assert!(bad.validate().is_err());
    let mut bad = path();
    bad.chapters.swap(0, 1);
    assert_eq!(bad.validate(), Err(CurriculumError::ChapterOrder));
    let mut bad = path();
    bad.chapters.pop();
    assert_eq!(bad.validate(), Err(CurriculumError::ChapterCount));
    let mut bad = path();
    bad.chapters[0].title_key = "core.chapter.planet".to_owned();
    assert_eq!(
        bad.validate(),
        Err(CurriculumError::ChapterTitle(ChapterId::OneMachine))
    );
    for field in ["version", "taxonomyVersion"] {
        let mut bad: Value = serde_json::from_str(PATH).unwrap();
        bad[field] = json!(2);
        assert!(!check_path(bad));
    }
}

#[test]
fn wire_rejects_changed_unlock_policy_and_unknown_nested_fields() {
    let original: Value = serde_json::from_str(PATH).unwrap();
    for (field, value) in [
        ("core", "previousPass"),
        ("depth", "chapterComplete"),
        ("completion", "anyBossPassed"),
    ] {
        let mut bad = original.clone();
        bad["unlock"][field] = json!(value);
        assert!(!check_path(bad));
    }
    for pointer in ["", "/unlock", "/chapters/0"] {
        let mut bad = original.clone();
        bad.pointer_mut(pointer).unwrap()["extra"] = json!(true);
        assert!(!check_path(bad));
    }
    let mut bad = original;
    bad["chapters"][0]["levels"][0] = json!("signal-04");
    assert!(!check_path(bad));
}

#[test]
fn fresh_guest_has_one_step_and_chapter_entry_worlds() {
    let state = path().progress(&BTreeSet::new()).unwrap();
    assert_eq!(state.passed_prefix, 0);
    assert_eq!(state.next, Some(CoreLevelId::Signal01));
    assert_eq!(state.unlocked_core, [CoreLevelId::Signal01]);
    assert_eq!(state.chapters, [ChapterId::OneMachine]);
    assert_eq!(state.worlds, [DepthWorldId::Signal, DepthWorldId::Metal]);
    assert!(!state.complete);
}

#[test]
fn every_core_prefix_opens_only_its_next_step_and_entered_chapters() {
    let path = path();
    for prefix in 0..=41 {
        let state = path.progress(&passes(&CoreLevelId::ALL[..prefix])).unwrap();
        assert_eq!(usize::from(state.passed_prefix), prefix);
        assert_eq!(state.next, CoreLevelId::ALL.get(prefix).copied());
        assert_eq!(
            state.unlocked_core,
            CoreLevelId::ALL[..(prefix + 1).min(41)]
        );
        assert_eq!(state.complete, prefix == 41);
        let mut offset = 0;
        let mut chapters = Vec::new();
        let mut worlds = Vec::new();
        for chapter in &path.chapters {
            if offset <= prefix {
                chapters.push(chapter.id);
                worlds.extend_from_slice(&chapter.opens_worlds);
            }
            offset += chapter.levels.len();
        }
        assert_eq!(state.chapters, chapters);
        assert_eq!(state.worlds, worlds);
    }
}

#[test]
fn chapter_boss_gate_requires_all_earlier_steps() {
    let path = path();
    let mut offset = 0;
    for (index, chapter) in path.chapters.iter().enumerate() {
        let end = offset + chapter.levels.len();
        let before = path
            .progress(&passes(&CoreLevelId::ALL[..end - 1]))
            .unwrap();
        assert_eq!(before.chapters.len(), index + 1);
        assert_eq!(before.next, Some(chapter.boss));
        let after = path.progress(&passes(&CoreLevelId::ALL[..end])).unwrap();
        assert_eq!(after.chapters.len(), (index + 2).min(8));
        if let Some(next) = path.chapters.get(index + 1) {
            assert!(
                next.opens_worlds
                    .iter()
                    .all(|world| after.worlds.contains(world))
            );
        }
        offset = end;
    }
}

#[test]
fn direct_links_depth_passes_and_future_bosses_do_not_skip_core() {
    let path = path();
    let initial = path.progress(&BTreeSet::new()).unwrap();
    for id in [
        "signal-20",
        "cache-20",
        "boss-continents",
        "light-11",
        "signal-04",
        "made-up",
    ] {
        let passed = BTreeSet::from([id.to_owned()]);
        assert_eq!(path.progress(&passed).unwrap(), initial);
    }
}

#[test]
fn imported_out_of_order_passes_wait_at_every_missing_position() {
    let path = path();
    for gap in 0..41 {
        let mut imported = passes(CoreLevelId::ALL);
        imported.remove(CoreLevelId::ALL[gap].as_str());
        let state = path.progress(&imported).unwrap();
        let ordered = path.progress(&passes(&CoreLevelId::ALL[..gap])).unwrap();
        assert_eq!(state, ordered);
        imported.insert(CoreLevelId::ALL[gap].as_str().to_owned());
        assert!(path.progress(&imported).unwrap().complete);
    }
}

#[test]
fn complete_core_opens_every_depth_world_once() {
    let state = path().progress(&passes(CoreLevelId::ALL)).unwrap();
    assert!(state.complete);
    assert_eq!(state.next, None);
    assert_eq!(state.chapters, ChapterId::ALL);
    assert_eq!(state.worlds, DepthWorldId::ALL);
    assert_eq!(state.worlds.iter().collect::<BTreeSet<_>>().len(), 18);
    assert_eq!(state.unlocked_core, CoreLevelId::ALL);
}

#[test]
fn schemas_and_types_keep_closed_ids_and_structures() {
    let taxonomy = serde_json::to_value(schemars::schema_for!(ConceptTaxonomy)).unwrap();
    let path = serde_json::to_value(schemars::schema_for!(CorePath)).unwrap();
    assert_eq!(taxonomy["additionalProperties"], false);
    assert_eq!(path["additionalProperties"], false);
    assert_eq!(taxonomy["properties"]["concepts"]["minItems"], 40);
    assert_eq!(taxonomy["properties"]["concepts"]["maxItems"], 40);
    assert_eq!(path["properties"]["chapters"]["minItems"], 8);
    assert_eq!(path["properties"]["chapters"]["maxItems"], 8);
    assert_eq!(
        taxonomy["$defs"]["ConceptId"]["enum"]
            .as_array()
            .unwrap()
            .len(),
        40
    );
    assert_eq!(
        path["$defs"]["CoreLevelId"]["enum"]
            .as_array()
            .unwrap()
            .len(),
        41
    );
    assert_eq!(
        path["$defs"]["ChapterId"]["enum"].as_array().unwrap().len(),
        8
    );
    assert_eq!(
        path["$defs"]["DepthWorldId"]["enum"]
            .as_array()
            .unwrap()
            .len(),
        18
    );
    for id in ConceptId::ALL {
        assert!(
            ConceptId::decl(&ts_rs::Config::default()).contains(&format!("\"{}\"", id.as_str()))
        );
    }
    assert!(CorePath::decl(&ts_rs::Config::default()).contains("taxonomyVersion"));
}
