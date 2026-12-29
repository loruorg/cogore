#![cfg(feature = "labs")]
//! Native authoring regression only. These V2 fixtures do not mount a public
//! pack. The catalog's generic price/capacity fields are test metadata, not a
//! product pricing or throughput claim.
use cogore_content::{BoardSnapshot, PartCatalog, PropertyValue, work_queue_v2::*};
use cogore_sim::labs::work_queue_v2::*;
use serde::Serialize;
use std::collections::BTreeMap;

const SOURCES: [&[u8]; 7] = [
    include_bytes!("fixtures/work_queue_v2/sources/s1.json"),
    include_bytes!("fixtures/work_queue_v2/sources/s2.json"),
    include_bytes!("fixtures/work_queue_v2/sources/s3.json"),
    include_bytes!("fixtures/work_queue_v2/sources/s4.json"),
    include_bytes!("fixtures/work_queue_v2/sources/s5.json"),
    include_bytes!("fixtures/work_queue_v2/sources/s6.json"),
    include_bytes!("fixtures/work_queue_v2/sources/burn-in.json"),
];
const VALID: [&[u8]; 2] = [
    include_bytes!("fixtures/work_queue_v2/boards/final-central.json"),
    include_bytes!("fixtures/work_queue_v2/boards/final-shared.json"),
];
const NAIVE: [&[u8]; 6] = [
    include_bytes!("fixtures/work_queue_v2/boards/s1.naive.json"),
    include_bytes!("fixtures/work_queue_v2/boards/s2.naive.json"),
    include_bytes!("fixtures/work_queue_v2/boards/s3.naive.json"),
    include_bytes!("fixtures/work_queue_v2/boards/s4.naive.json"),
    include_bytes!("fixtures/work_queue_v2/boards/s5.naive.json"),
    include_bytes!("fixtures/work_queue_v2/boards/s6.naive.json"),
];
fn catalog() -> PartCatalog {
    serde_json::from_slice(include_bytes!("fixtures/work_queue_v2/catalog.json")).unwrap()
}
fn sources() -> Vec<WorkQueueSpecV2> {
    SOURCES
        .iter()
        .map(|bytes| WorkQueueSpecV2::parse_json(bytes).unwrap())
        .collect()
}
fn board(bytes: &[u8]) -> BoardSnapshot {
    serde_json::from_slice(bytes).unwrap()
}
fn run(
    source: &WorkQueueSpecV2,
    board: &BoardSnapshot,
    catalog: &PartCatalog,
) -> WorkQueueResultV2 {
    let checked = check_work_queue_v2(source, board, catalog).unwrap();
    let mut machine = WorkQueueMachineV2::new(checked);
    machine.finish();
    machine.view()
}
#[derive(Clone, Debug)]
struct Setting {
    actor: String,
    key: &'static str,
    min: u64,
    max: u64,
}
fn settings(board: &BoardSnapshot, source: &WorkQueueSpecV2) -> Vec<Setting> {
    let mut output = Vec::new();
    for part in &board.parts {
        let fields: Vec<_> = match part.part_type.as_str() {
            "queue.inbox" => vec![
                ("capacityJobs", source.policy.capacity_jobs),
                ("maxAttempts", source.policy.max_attempts),
            ],
            "queue.dispatcher" => {
                vec![("visibilityTimeoutMs", source.policy.visibility_timeout_ms)]
            }
            "queue.timer" => vec![("retryDelayMs", source.policy.retry_delay_ms)],
            _ => vec![],
        };
        output.extend(fields.into_iter().map(|(key, range)| Setting {
            actor: part.id.clone(),
            key,
            min: range.min,
            max: range.max,
        }));
    }
    output
}
fn variants(board: &BoardSnapshot, source: &WorkQueueSpecV2) -> Vec<BoardSnapshot> {
    let mut variants = vec![board.clone()];
    for field in settings(board, source) {
        let mut next = Vec::new();
        for prior in variants {
            for value in field.min..=field.max {
                let mut selected = prior.clone();
                selected
                    .parts
                    .iter_mut()
                    .find(|part| part.id == field.actor)
                    .unwrap()
                    .props
                    .insert(field.key.into(), PropertyValue::Number(value as f64));
                next.push(selected);
            }
        }
        variants = next;
    }
    variants
}
fn capacity(board: &BoardSnapshot) -> u64 {
    board
        .parts
        .iter()
        .find(|part| part.part_type == "queue.inbox")
        .unwrap()
        .props["capacityJobs"]
        .number()
        .unwrap() as u64
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Case {
    design: String,
    source: usize,
    setting: usize,
    selected: BTreeMap<String, BTreeMap<String, u64>>,
    passed: bool,
    events: u32,
    time_ms: u32,
    attempts: u32,
    witnesses: Vec<WorkQueueWitnessV2>,
}
fn record(
    design: String,
    source: usize,
    setting: usize,
    board: &BoardSnapshot,
    result: &WorkQueueResultV2,
) -> Case {
    let selected = board
        .parts
        .iter()
        .filter(|part| !part.props.is_empty())
        .map(|part| {
            (
                part.id.clone(),
                part.props
                    .iter()
                    .map(|(key, value)| (key.clone(), value.number().unwrap() as u64))
                    .collect(),
            )
        })
        .collect();
    Case {
        design,
        source: source + 1,
        setting,
        selected,
        passed: result.passed,
        events: result.cursor,
        time_ms: result.time_ms,
        attempts: result.processing_attempts,
        witnesses: result.witnesses.clone(),
    }
}

#[test]
fn both_unchanged_final_boards_pass_all_carried_stages_and_the_protected_final() {
    let sources = sources();
    let catalog = catalog();
    assert_eq!(sources[0].bindings, sources[6].bindings);
    for bytes in VALID {
        let carried = board(bytes);
        let original = carried.clone();
        for source in &sources {
            let result = run(source, &carried, &catalog);
            assert!(result.passed, "{result:#?}");
            assert!(result.cursor < MAX_WORK_QUEUE_V2_EVENTS as u32 / 2);
            assert_eq!(
                carried, original,
                "A stage must not replace the carried board."
            );
        }
    }
    let mut derived = sources[5].clone();
    derived.operations.push(
        serde_json::from_value(serde_json::json!({"id":"wq-fault-v2-0-0","atMs":144,
        "action":{"kind":"pauseWorker","workerId":"wqWorker0001","durationMs":10}}))
        .unwrap(),
    );
    derived.operations.sort_by_key(|operation| operation.at_ms);
    assert_eq!(
        derived, sources[6],
        "The final adds only its protected worker pause."
    );
}

#[test]
fn all_allowed_settings_keep_the_naive_failures_and_exact_final_capacity_boundary() {
    let sources = sources();
    let catalog = catalog();
    let mut cases = Vec::new();
    for (design, bytes) in VALID.into_iter().enumerate() {
        let variants = variants(&board(bytes), &sources[0]);
        assert_eq!(variants.len(), if design == 0 { 64 } else { 128 });
        for (setting, selected) in variants.iter().enumerate() {
            for (index, source) in sources.iter().enumerate() {
                let result = run(source, selected, &catalog);
                let required_capacity = match index {
                    5 => 2,
                    6 => 3,
                    _ => 1,
                };
                assert_eq!(
                    result.passed,
                    capacity(selected) >= required_capacity,
                    "valid{design}/source{index}/setting{setting}: {result:#?}"
                );
                assert!(result.cursor < MAX_WORK_QUEUE_V2_EVENTS as u32 / 2);
                cases.push(record(
                    format!("valid-{design}"),
                    index,
                    setting,
                    selected,
                    &result,
                ));
            }
        }
    }
    for (design, bytes) in NAIVE.into_iter().enumerate() {
        let variants = variants(&board(bytes), &sources[design]);
        assert_eq!(variants.len(), [16, 32, 32, 64, 64, 64][design]);
        for (setting, selected) in variants.iter().enumerate() {
            for index in [design, 5, 6]
                .into_iter()
                .collect::<std::collections::BTreeSet<_>>()
            {
                let result = run(&sources[index], selected, &catalog);
                assert!(
                    !result.passed,
                    "naive{design}/source{index}/setting{setting}: {result:#?}"
                );
                let expected = match design {
                    0 => WorkQueueWitnessV2::Overlap,
                    1 => WorkQueueWitnessV2::TerminalReopened,
                    4 => WorkQueueWitnessV2::StaleWrite,
                    _ => WorkQueueWitnessV2::Unrouted,
                };
                assert!(
                    result.witnesses.contains(&expected),
                    "naive{design}/source{index}/setting{setting}: {result:#?}"
                );
                cases.push(record(
                    format!("naive-{}", design + 1),
                    index,
                    setting,
                    selected,
                    &result,
                ));
            }
        }
    }
    assert_eq!(cases.len(), 2096);
    if let Some(path) = std::env::var_os("COGORE_WORK_QUEUE_V2_MATRIX_OUTPUT") {
        std::fs::write(path, serde_json::to_vec_pretty(&cases).unwrap()).unwrap();
    }
}
