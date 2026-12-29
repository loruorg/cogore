#[path = "support/retired_levels.rs"]
mod retired;

use cogore_cli::{source::Source, verify};
use cogore_sim::{SimInput, SimOptions};
use std::path::PathBuf;

fn source() -> Source {
    Source::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")).unwrap()
}

#[test]
fn a_forty_percent_tenant_has_a_separate_pool_and_every_request_completes() {
    let source = source();
    let level = retired::load(&source, "scale-13");
    for locale in cogore_cli::source::LOCALES {
        retired::text(&source, &level, locale);
    }
    let proof = verify::validate_level_runs(&source, &level).unwrap();
    assert_eq!(proof.reference.report.stars, 3);
    assert!(proof.margins.iter().all(|margin| margin.pass));
    assert!(!proof.naive.report.pass && !proof.blank.report.pass);
    assert_eq!(proof.alternatives.len(), 1);
    for run in std::iter::once(&proof.reference).chain(&proof.alternatives) {
        assert!(run.report.pass);
        let tenant = run
            .timeline
            .class_ids
            .iter()
            .position(|id| id == "large-tenant")
            .unwrap();
        let others = run
            .timeline
            .class_ids
            .iter()
            .position(|id| id == "other-tenants")
            .unwrap();
        let check = run
            .report
            .limits
            .iter()
            .find(|limit| limit.text_key == "sim.limit.workerIsolation")
            .unwrap();
        assert!(check.pass && check.part_ids.is_empty());
        for (index, requests) in [(tenant, 54_000.0), (others, 81_000.0)] {
            assert_eq!(run.report.classes[index].requests, requests);
            assert_eq!(run.report.classes[index].served, requests);
            assert_eq!(run.report.classes[index].errors, 0.0);
        }
        for frame in &run.timeline.frames {
            let total = frame.classes[tenant].rate + frame.classes[others].rate;
            assert_eq!(frame.classes[tenant].rate / total, 0.4);
            for index in [tenant, others] {
                assert_eq!(frame.classes[index].served_rate, frame.classes[index].rate);
            }
        }
    }
}

#[test]
fn shared_spare_capacity_still_fails_tenant_isolation_after_json_import() {
    let source = source();
    let level = retired::load(&source, "scale-13");
    let sim = verify::simulator(&source, &level.spec).unwrap();
    let mut board = source.load_board(&level, &level.spec.reference).unwrap();
    let worker = board
        .parts
        .iter_mut()
        .find(|part| part.id == "tenant-pool")
        .unwrap();
    for (key, value) in [("vcpu", 2.0), ("workerPool", 64.0)] {
        worker
            .props
            .insert(key.into(), cogore_content::PropertyValue::Number(value));
    }
    let links = board.connections.clone();
    for link in &mut board.connections {
        link.to.node = "shared".into();
    }
    for mut link in links {
        link.id.push_str("-extra");
        link.to.node = "tenant-pool".into();
        board.connections.push(link);
    }
    let board = serde_json::from_slice(&serde_json::to_vec(&board).unwrap()).unwrap();
    let input = SimInput {
        level: level.spec.clone(),
        board,
        seed: level.spec.seed,
        options: SimOptions::default(),
        answer: None,
        checkpoints: vec![],
        lab: None,
        par: None,
    };
    let output = sim.run(&input).unwrap();
    assert!(output.report.targets.iter().all(|target| target.pass));
    let failed: Vec<_> = output
        .report
        .limits
        .iter()
        .filter(|limit| !limit.pass)
        .collect();
    assert_eq!(failed.len(), 1, "{:?}", output.report);
    assert_eq!(failed[0].text_key, "sim.limit.workerIsolation");
    assert_eq!(failed[0].measured, Some(2.0));
    let mut owners = failed[0].part_ids.clone();
    owners.sort();
    assert_eq!(owners, ["shared", "tenant-pool"]);
    let mut no_rule = input.clone();
    no_rule.level.isolation_rules.clear();
    let control = sim.run(&no_rule).unwrap();
    assert!(control.report.pass);
    assert_eq!(
        serde_json::to_value(&output.report.targets).unwrap(),
        serde_json::to_value(&control.report.targets).unwrap()
    );
    assert_eq!(output.report.cost_usd_month, control.report.cost_usd_month);
}

#[test]
fn unused_or_disconnected_tenant_capacity_cannot_pass() {
    let source = source();
    let level = retired::load(&source, "scale-13");
    let sim = verify::simulator(&source, &level.spec).unwrap();
    let reference = source.load_board(&level, &level.spec.reference).unwrap();
    for disconnect in [false, true] {
        let mut board = reference.clone();
        if disconnect {
            board
                .connections
                .retain(|link| link.from.node != "tenant-users");
        } else {
            board
                .connections
                .iter_mut()
                .find(|link| link.from.node == "tenant-users")
                .unwrap()
                .to
                .node = "shared".into();
        }
        let output = sim
            .run(&SimInput {
                level: level.spec.clone(),
                board,
                seed: level.spec.seed,
                options: SimOptions::default(),
                answer: None,
                checkpoints: vec![],
                lab: None,
                par: None,
            })
            .unwrap();
        assert!(!output.report.pass);
        assert!(output.report.targets.iter().any(|target| !target.pass));
        let isolation = output
            .report
            .limits
            .iter()
            .find(|limit| limit.text_key == "sim.limit.workerIsolation")
            .unwrap();
        assert_eq!(isolation.pass, disconnect);
        if !disconnect {
            assert_eq!(isolation.part_ids, ["shared"]);
        }
    }
}
