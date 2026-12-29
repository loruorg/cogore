use cogore_cli::{challenge, source};
use serde_json::{Value, json};
use std::fs;
#[path = "support/work_queue_v2_boundary.rs"]
mod fixture;
#[path = "support/work_queue_v1_source.rs"]
mod v1_fixture;

fn change(source: &source::Source, mutate: impl FnOnce(&mut Value)) {
    let path = source.content.join("challenges/work-queue.json");
    let mut value: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    mutate(&mut value);
    fs::write(path, serde_json::to_vec(&value).unwrap()).unwrap();
}

#[test]
fn v2_pack_keeps_all_native_checks_and_records_each_actual_route_removal() {
    let (_scratch, source) = fixture::isolated();
    let built = challenge::build_development(&source, "work-queue", &["en"]).unwrap();
    let proof = built.evidence();
    assert_eq!(proof.stages.len(), 6);
    assert_eq!(proof.carried.len(), 2);
    assert_ne!(proof.carried[0].board_hash, proof.carried[1].board_hash);
    assert!(proof.carried.iter().all(|row| row.stages.len() == 6
        && row.stages.values().all(|run| run.report.pass)
        && row.burn_in.report.pass));
    assert!(proof.stages.values().all(|row| row.reference.report.pass
        && row.reference.report.stars == 3
        && !row.naive.report.pass
        && !row.blank.report.pass
        && row.alternatives.len() == 1
        && row.alternatives[0].report.pass));
    assert_eq!(proof.rejected_boards.len(), 6);
    assert!(proof.rejected_boards.iter().all(|row| row.kind == "empty"));
    let path = source.content.join("challenges/work-queue.json");
    for stage in &built.built().spec.stages {
        let loaded = source::LoadedLevel {
            path: path.clone(),
            spec: stage.level.clone(),
        };
        let reference = source.load_board(&loaded, &stage.level.reference).unwrap();
        let removals: Vec<_> = proof
            .route_removals
            .iter()
            .filter(|row| row.stage == stage.id)
            .collect();
        assert_eq!(removals.len(), reference.connections.len());
        for link in &reference.connections {
            let rows: Vec<_> = removals
                .iter()
                .filter(|row| row.link_id == link.id)
                .collect();
            assert_eq!(rows.len(), 1);
            assert_ne!(rows[0].error.is_some(), rows[0].report.is_some());
        }
    }
    assert!(
        proof
            .route_removals
            .iter()
            .any(|row| row.report.as_ref().is_some_and(|out| out.report.pass)),
        "An unused route can be removed in an early stage."
    );
    assert!(
        proof
            .route_removals
            .iter()
            .any(|row| row.error.is_some()
                || row.report.as_ref().is_some_and(|out| !out.report.pass)),
        "A used route must affect executed delivery."
    );
    assert!(!proof.translation_qa_approved);
}

#[test]
fn v1_evidence_has_no_new_route_field() {
    let source = v1_fixture::source();
    let built = challenge::build_development(&source, "work-queue", &["en"]).unwrap();
    assert!(built.evidence().route_removals.is_empty());
    assert_eq!(built.evidence().rejected_boards.len(), 36);
    assert!(
        serde_json::to_value(built.evidence())
            .unwrap()
            .get("routeRemovals")
            .is_none()
    );
}

#[test]
fn v2_wrong_level_type_and_mixed_stage_models_fail_before_pack_assembly() {
    for variant in 0..3 {
        let (_scratch, source) = fixture::isolated();
        change(&source, |value| match variant {
            0 => value["stages"][0]["level"]["type"] = json!("tune"),
            1 => value["stages"][0]["level"]["lab"] = Value::Null,
            _ => {
                let old: Value = serde_json::from_str(include_str!(
                    "fixtures/work-queue-v1/challenges/work-queue.json"
                ))
                .unwrap();
                value["stages"][0]["level"] = old["stages"][0]["level"].clone();
            }
        });
        assert!(challenge::build_development(&source, "work-queue", &["en"]).is_err());
    }
}

#[test]
fn raw_cli_source_and_run_sidecars_reject_lossy_or_ambiguous_schema_tokens() {
    let (_scratch, source) = fixture::isolated();
    let path = source.content.join("challenges/work-queue.json");
    let raw = fs::read_to_string(&path).unwrap();
    assert!(source.challenge("work-queue").is_ok());
    for token in ["2.00000000000000001", "-0", "3", "null"] {
        let changed = raw.replacen("\"schema\": 2", &format!("\"schema\": {token}"), 1);
        assert_ne!(changed, raw);
        fs::write(&path, changed).unwrap();
        assert!(source.challenge("work-queue").is_err(), "{token}");
    }
    fs::write(
        &path,
        raw.replacen("\"schema\": 2", "\"schema\": 2, \"schema\": 1", 1),
    )
    .unwrap();
    assert!(source.challenge("work-queue").is_err());
    fs::write(&path, raw.replace("\"schema\": 2", "\"schema\": 2e0")).unwrap();
    assert!(source.challenge("work-queue").is_ok());
    let selected = include_str!("../../sim/tests/fixtures/work_queue_v2/sources/s1.json");
    let fixture_path = source.content.join("selected.run.json");
    for token in ["2.00000000000000001", "2, \"schema\": 2"] {
        let selected = selected.replacen("\"schema\": 2", &format!("\"schema\": {token}"), 1);
        fs::write(
            &fixture_path,
            format!("{{\"lab\":{{\"kind\":\"workQueue\",\"source\":{selected}}}}}"),
        )
        .unwrap();
        assert!(source::read_json::<source::RunFixture>(&fixture_path).is_err());
    }
}
