use cogore_content::{LevelSpec, Metric, Target};
use cogore_sim::{SimInput, SimOptions, Simulator};

fn input(level: u32, board: &str) -> SimInput {
    let mut root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../packages/content/levels/store");
    // Retired levels (A.19) keep a frozen copy with the CLI fixtures.
    if !root.join(format!("store-{level:02}.json")).exists() {
        root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../cli/tests/fixtures/retired-levels/levels/store");
    }
    let level: LevelSpec = serde_json::from_slice(
        &std::fs::read(root.join(format!("store-{level:02}.json"))).unwrap(),
    )
    .unwrap();
    let board = serde_json::from_slice(
        &std::fs::read(root.join(format!("{}.{}.json", level.id, board))).unwrap(),
    )
    .unwrap();
    SimInput {
        seed: level.seed,
        level,
        board,
        options: SimOptions::default(),
        answer: None,
        checkpoints: vec![],
        lab: None,
        par: None,
    }
}
fn caught_up(position: (f64, f64), expected: f64) {
    assert!((position.0 - expected).abs() < 1e-6);
    assert_eq!(position.0, position.1);
}
fn mismatches(output: &cogore_sim::SimOutput) -> f64 {
    output
        .report
        .targets
        .iter()
        .find(|target| target.metric == Metric::DataMismatches)
        .unwrap()
        .measured
}

#[test]
fn shared_writer_and_reader_classes_recover_the_committed_cdc_prefix() {
    let request = input(24, "ref");
    let simulator = Simulator::default();
    let mut engine = simulator.engine(&request).unwrap();
    engine.step(request.level.time.ticks).unwrap();
    let positions = engine.derived_positions();
    caught_up(positions["accounts:db:cache"], 2000.0);
    caught_up(positions["accounts:db:search"], 2000.0);
    let output = engine.output();
    assert!(output.report.pass, "{:?}", output.report);
    assert!(
        mismatches(&output) > 100.0,
        "The outage must produce real stale reads"
    );
    assert_eq!(
        engine.snapshot_at(123).unwrap(),
        output.timeline.frames[123]
    );
}

#[test]
fn separate_writes_leave_a_gap_but_the_durable_outbox_catches_up() {
    let simulator = Simulator::default();
    let naive = input(25, "naive");
    let mut engine = simulator.engine(&naive).unwrap();
    engine.step(naive.level.time.ticks).unwrap();
    let (source, applied) = engine.derived_positions()["accounts:db:search"];
    assert!((source - 2000.0).abs() < 1e-6);
    assert!(applied < 1100.0);
    assert!(!engine.output().report.pass);
    let fixed = input(25, "ref");
    let mut engine = simulator.engine(&fixed).unwrap();
    engine.step(fixed.level.time.ticks).unwrap();
    caught_up(engine.derived_positions()["accounts:db:search"], 2000.0);
    assert!(engine.output().report.pass);
}

#[test]
fn equal_key_counts_do_not_merge_independent_datasets() {
    let mut request = input(24, "naive");
    request
        .level
        .traffic
        .classes
        .iter_mut()
        .find(|class| class.id == "reads")
        .unwrap()
        .dataset = Some("other-records".into());
    let output = Simulator::default().run(&request).unwrap();
    assert_eq!(mismatches(&output), 0.0);
    assert!(output.report.pass, "{:?}", output.report);
}

#[test]
fn deletion_scope_and_delayed_control_delivery_use_the_real_dataset() {
    let simulator = Simulator::default();
    let mut request = input(22, "ref");
    for link in &mut request.board.connections {
        if link.from.port == "changes" || link.to.port == "invalidate" || link.to.port == "apply" {
            link.latency = cogore_content::AutoOrNumber::Number(1000.0);
        }
    }
    let mut independent = request.level.traffic.classes[0].clone();
    independent.id = "other-reads".into();
    independent.dataset = Some("other-records".into());
    request.level.traffic.classes.push(independent);
    request.level.targets.push(Target {
        metric: Metric::DataMismatches,
        class: Some("other-reads".into()),
        min: None,
        max: Some(0.0),
    });
    let mut engine = simulator.engine(&request).unwrap();
    engine.step(111).unwrap();
    let positions = engine.derived_positions();
    assert_eq!(positions["requests:db:cache"], (200.0, 0.0));
    assert_eq!(positions["other-records:db:cache"], (0.0, 0.0));
    engine.step(request.level.time.ticks).unwrap();
    assert_eq!(
        engine.derived_positions()["requests:db:cache"],
        (200.0, 200.0)
    );
    assert_eq!(
        engine.derived_positions()["requests:db:search"],
        (200.0, 200.0)
    );
    let report = engine.output().report;
    assert!(
        !report.pass,
        "Two delayed links must fail the one-second freshness bound"
    );
    assert!(
        report
            .targets
            .iter()
            .find(|target| target.class.as_deref() == Some("other-reads"))
            .unwrap()
            .pass
    );
}

#[test]
fn all_class_mismatch_counts_sum_real_wrong_replies() {
    let mut request = input(22, "naive");
    let mut second = request.level.traffic.classes[0].clone();
    second.id = "second-reader".into();
    second.dataset = Some("requests".into());
    request.level.traffic.classes.push(second);
    request.level.targets = ["requests", "second-reader", "*"]
        .into_iter()
        .map(|class| Target {
            metric: Metric::DataMismatches,
            class: Some(class.into()),
            min: None,
            max: Some(1e9),
        })
        .collect();
    let output = Simulator::default().run(&request).unwrap();
    let measured: Vec<_> = output
        .report
        .targets
        .iter()
        .map(|target| target.measured)
        .collect();
    assert!(measured[0] > 100.0 && measured[1] > 100.0);
    assert!((measured[0] + measured[1] - measured[2]).abs() < 1e-6);
}
