use cogore_cli::{source::Source, verify};
use cogore_sim::{SimInput, SimOptions};
use std::path::PathBuf;

fn source() -> Source {
    Source::load(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")).unwrap()
}

#[test]
fn separate_pools_serve_both_classes_through_the_authored_batch_surge() {
    let source = source();
    let level = source.load_level("scale-20").unwrap();
    for locale in cogore_cli::source::LOCALES {
        source.text(&level, locale).unwrap();
    }
    let proof = verify::validate_level_runs(&source, &level).unwrap();
    assert_eq!(proof.reference.report.stars, 3);
    assert!(!proof.naive.report.pass && !proof.blank.report.pass);
    assert!(proof.margins.iter().all(|margin| margin.pass));
    assert_eq!(proof.alternatives.len(), 1);
    for run in std::iter::once(&proof.reference).chain(&proof.alternatives) {
        assert!(run.report.pass);
        let isolation = run
            .report
            .limits
            .iter()
            .find(|limit| limit.text_key == "sim.limit.workerIsolation")
            .unwrap();
        assert!(isolation.pass && isolation.part_ids.is_empty());
        assert_eq!(isolation.measured, Some(0.0));
        for (id, expected) in [("checkout", 90_000.0), ("batch", 72_000.0)] {
            let index = run
                .timeline
                .class_ids
                .iter()
                .position(|class| class == id)
                .unwrap();
            let class = &run.report.classes[index];
            assert!((class.requests - expected).abs() < 1e-6, "{id}: {class:?}");
            assert!((class.served - expected).abs() < 1e-6, "{id}: {class:?}");
            assert_eq!(class.errors, 0.0, "{id}");
            for frame in &run.timeline.frames {
                assert_eq!(
                    frame.classes[index].served_rate, frame.classes[index].rate,
                    "{id}, tick {}",
                    frame.tick
                );
            }
        }
    }
    let checkout = proof
        .naive
        .timeline
        .class_ids
        .iter()
        .position(|id| id == "checkout")
        .unwrap();
    assert!(
        proof
            .naive
            .timeline
            .frames
            .iter()
            .filter(|frame| frame.tick < 100)
            .all(|frame| frame.classes[checkout].error_rate == 0.0)
    );
    assert!(
        proof
            .naive
            .timeline
            .frames
            .iter()
            .filter(|frame| (100..300).contains(&frame.tick))
            .any(|frame| frame.classes[checkout].error_rate > 0.0)
    );
}

#[test]
fn unused_capacity_and_dropped_batch_requests_fail_targets() {
    let source = source();
    let level = source.load_level("scale-20").unwrap();
    let sim = verify::simulator(&source, &level.spec).unwrap();
    let reference = source.load_board(&level, &level.spec.reference).unwrap();
    for remove_batch in [false, true] {
        let mut board = reference.clone();
        if remove_batch {
            board
                .connections
                .retain(|link| link.from.node != "batch-source");
        } else {
            board
                .connections
                .iter_mut()
                .find(|link| link.from.node == "batch-source")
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
        assert!(!output.report.pass, "remove batch: {remove_batch}");
        let isolation = output
            .report
            .limits
            .iter()
            .find(|limit| limit.text_key == "sim.limit.workerIsolation")
            .unwrap();
        if remove_batch {
            assert!(isolation.pass);
        } else {
            assert!(!isolation.pass);
            assert_eq!(isolation.part_ids, ["shared"]);
        }
        let class = if remove_batch { "batch" } else { "checkout" };
        assert!(
            output
                .report
                .targets
                .iter()
                .any(|target| target.class.as_deref() == Some(class) && !target.pass)
        );
    }
    let mut tampered = reference;
    tampered
        .parts
        .iter_mut()
        .find(|part| part.id == "shared")
        .unwrap()
        .props
        .insert(
            "workerPool".into(),
            cogore_content::PropertyValue::Number(64.0),
        );
    assert!(!sim.validate_board(&level.spec, &tampered).valid);
}

#[test]
fn spare_capacity_cannot_replace_separate_pools_after_board_import() {
    let source = source();
    let level = source.load_level("scale-20").unwrap();
    assert_eq!(level.spec.isolation_rules.len(), 1);
    let sim = verify::simulator(&source, &level.spec).unwrap();
    let mut board = source.load_board(&level, &level.spec.reference).unwrap();
    let worker = board
        .parts
        .iter_mut()
        .find(|part| part.id == "batch-workers")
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
        link.id = format!("{}-extra", link.id);
        link.to.node = "batch-workers".into();
        board.connections.push(link);
    }
    // A saved/imported board carries no authority to remove the level obligation.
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
    assert_eq!(failed[0].maximum, Some(0.0));
    let mut owners = failed[0].part_ids.clone();
    owners.sort();
    assert_eq!(owners, ["batch-workers", "shared"]);
    assert!(!output.report.pass);

    for extra_idle_classes in [false, true] {
        let mut reordered = input.clone();
        if extra_idle_classes {
            let mut idle = reordered.level.traffic.classes[0].clone();
            idle.rate.base = 0.0;
            for id in ["idle-a", "idle-b", "idle-c"] {
                idle.id = id.into();
                reordered.level.traffic.classes.insert(0, idle.clone());
            }
            assert_eq!(reordered.level.traffic.classes[4].id, "batch");
        } else {
            reordered.level.traffic.classes.reverse();
            reordered.level.isolation_rules[0].classes.reverse();
        }
        let result = sim.run(&reordered).unwrap();
        assert!(result.report.targets.iter().all(|target| target.pass));
        let isolation = result
            .report
            .limits
            .iter()
            .find(|limit| limit.text_key == "sim.limit.workerIsolation")
            .unwrap();
        assert!(!isolation.pass);
        let mut reordered_owners = isolation.part_ids.clone();
        reordered_owners.sort();
        assert_eq!(reordered_owners, owners);
    }

    // The physical targets allow this spare-capacity board. The authored pool rule
    // is the only cause of failure, not an answer ID or a different workload.
    let mut no_obligation = input;
    no_obligation.level.isolation_rules.clear();
    let physical = sim.run(&no_obligation).unwrap();
    assert!(physical.report.pass);
    assert_eq!(physical.report.targets, output.report.targets);
    assert_eq!(physical.report.cost_usd_month, output.report.cost_usd_month);
}
