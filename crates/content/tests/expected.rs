use cogore_content::{ConceptId, CoreBossId, CoreLevelId, LevelType, Span, World, expected::*};
use std::collections::BTreeSet;
const CATALOG: &str = include_str!("catalog.md");
fn numeric_id(token: &str) -> bool {
    token.rsplit_once('-').is_some_and(|(world, number)| {
        !world.is_empty()
            && world.bytes().all(|b| b.is_ascii_lowercase())
            && number.len() == 2
            && number.bytes().all(|b| b.is_ascii_digit())
    })
}
fn ids(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !c.is_ascii_alphanumeric() && c != '-')
        .filter(|s| numeric_id(s))
}
#[test]
fn campaign_matches_every_current_world_row_type_span_and_stable_id() {
    let appendix = CATALOG
        .split_once("## Appendix A.")
        .unwrap()
        .1
        .split_once("## Appendix B.")
        .unwrap()
        .0;
    let rows: Vec<_> = appendix
        .lines()
        .filter_map(|line| {
            let cells: Vec<_> = line.trim_matches('|').split('|').map(str::trim).collect();
            numeric_id(cells[0]).then_some(cells)
        })
        .collect();
    assert_eq!(rows.len(), 303);
    assert_eq!(LEVELS.len(), rows.len());
    assert_eq!(CAMPAIGN_LEVEL_COUNT, 306);
    let mut seen = BTreeSet::new();
    for (actual, cells) in LEVELS.iter().zip(rows) {
        let (world, suffix) = cells[0].rsplit_once('-').unwrap();
        assert!(seen.insert(actual.id));
        assert_eq!(actual.id, cells[0]);
        assert_eq!(actual.world, world);
        assert_eq!(actual.order, suffix.parse::<u32>().unwrap());
        let kind: LevelType =
            serde_json::from_value(serde_json::json!(cells[2].to_lowercase())).unwrap();
        assert_eq!(actual.level_type, kind);
        let value: World = serde_json::from_value(serde_json::json!(world)).unwrap();
        assert_eq!(serde_json::to_value(value).unwrap(), world);
        let span: Span = serde_json::from_value(serde_json::json!(if matches!(
            world,
            "metal" | "fabric" | "light"
        ) {
            cells[3]
        } else {
            "region"
        }))
        .unwrap();
        assert_eq!(actual.span, span, "{}", actual.id);
        assert!(!actual.concepts.is_empty() && actual.concepts.len() <= 3);
        // CUR-03 retags rows to taxonomy ids. A row that is not retagged yet keeps the text of the table.
        let retagged = actual
            .concepts
            .iter()
            .all(|concept| ConceptId::ALL.iter().any(|id| id.as_str() == *concept));
        if !matches!(world, "metal" | "fabric" | "light") && !retagged {
            assert_eq!(
                actual.concepts,
                cells[3].split(',').map(str::trim).collect::<Vec<_>>()
            );
        }
    }
    assert!(!seen.contains("signal-04"));
    assert!(LEVELS.iter().any(|r| r.id == "signal-05" && r.order == 5));
    assert!(LEVELS.iter().any(|r| r.id == "wire-26" && r.order == 26));
}
#[test]
fn all_cut_and_merged_ids_are_reserved_and_absent_from_the_current_campaign() {
    let section = CATALOG
        .split_once("### A.19 Cuts, merges and renames")
        .unwrap()
        .1;
    let merges = section
        .split_once("Merges (removed id into kept id):")
        .unwrap()
        .1
        .split_once("\n\nCuts")
        .unwrap()
        .0;
    let cuts = section
        .split_once("Cuts (same lesson elsewhere):")
        .unwrap()
        .1
        .split_once("\n\nRewrites")
        .unwrap()
        .0;
    let mut removed: BTreeSet<_> = ids(cuts).collect();
    for merge in merges.split(';') {
        removed.extend(ids(merge.split_once(" into ").unwrap().0));
    }
    assert_eq!(removed.len(), 47);
    assert_eq!(RETIRED_LEVEL_IDS.len(), 47);
    assert_eq!(removed, RETIRED_LEVEL_IDS.iter().copied().collect());
    assert!(LEVELS.iter().all(|row| !removed.contains(row.id)));
}
#[test]
fn the_three_core_bosses_are_counted_once_and_keep_three_stage_identity() {
    let core = CATALOG
        .split_once("### A.0 Core path")
        .unwrap()
        .1
        .split_once("### A.1 Signal")
        .unwrap()
        .0;
    let expected: Vec<_> = core
        .lines()
        .filter_map(|line| {
            let cells: Vec<_> = line.trim_matches('|').split('|').map(str::trim).collect();
            (cells.len() == 7 && cells[0].parse::<u32>().is_ok() && cells[2].starts_with("boss-"))
                .then(|| (cells[2], cells[4]))
        })
        .collect();
    assert_eq!(expected.len(), 3);
    assert_eq!(
        CORE_BOSSES,
        expected.iter().map(|r| r.0).collect::<Vec<_>>()
    );
    assert!(expected.iter().all(|r| r.1 == "Build, 3 stages"));
    assert_eq!(
        CoreBossId::ALL.map(|id| id.as_str()).as_slice(),
        CORE_BOSSES
    );
    assert!(
        CORE_BOSSES
            .iter()
            .all(|id| CoreLevelId::ALL.iter().any(|known| known.as_str() == *id))
    );
    assert!(
        CORE_BOSSES
            .iter()
            .all(|id| !LEVELS.iter().any(|row| row.id == *id))
    );
}
