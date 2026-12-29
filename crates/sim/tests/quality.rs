//! Quality metrics from traffic labels: one law per metric and per part prop.
use cogore_content::{
    BoardSnapshot, Connection, Endpoint, LabelFeedback, LevelSpec, Metric, PropertyValue, Protocol,
    Target,
};
use cogore_sim::{SimInput, SimOptions, SimOutput, Simulator};

fn level(name: &str) -> LevelSpec {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/quality")
        .join(name);
    serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
}
fn input(level: LevelSpec, board: BoardSnapshot) -> SimInput {
    SimInput {
        seed: level.seed,
        level,
        board,
        options: SimOptions {
            timeline: false,
            ..Default::default()
        },
        answer: None,
        checkpoints: vec![],
        lab: None,
        par: None,
    }
}
fn run(level: LevelSpec, board: BoardSnapshot) -> SimOutput {
    Simulator::default().run(&input(level, board)).unwrap()
}
fn set(board: &mut BoardSnapshot, part: &str, key: &str, value: PropertyValue) {
    board
        .parts
        .iter_mut()
        .find(|candidate| candidate.id == part)
        .unwrap()
        .props
        .insert(key.into(), value);
}
fn number(value: f64) -> PropertyValue {
    PropertyValue::Number(value)
}
fn target(metric: Metric, class: &str, min: Option<f64>, max: Option<f64>) -> Target {
    Target {
        metric,
        class: Some(class.into()),
        min,
        max,
    }
}
/// Every quality metric with a bound that always passes, so the report
/// shows each measured value.
fn all_targets(class: &str) -> Vec<Target> {
    let mut targets: Vec<_> = [
        Metric::Recall,
        Metric::Precision,
        Metric::Accuracy,
        Metric::Quality,
    ]
    .into_iter()
    .map(|metric| target(metric, class, Some(0.0), None))
    .collect();
    for metric in [
        Metric::FalsePositiveRate,
        Metric::BudgetLoss,
        Metric::DetectionTime,
        Metric::CpuUtilization,
        Metric::ErrorRate,
    ] {
        targets.push(target(metric, class, None, Some(1e12)));
    }
    targets.push(target(Metric::HitRatio, class, Some(0.0), None));
    targets.push(target(Metric::SloTime, class, Some(0.0), None));
    targets
}
fn measured(output: &SimOutput, metric: Metric) -> f64 {
    output
        .report
        .targets
        .iter()
        .find(|target| target.metric == metric)
        .unwrap()
        .measured
}
fn near(actual: f64, expected: f64, tolerance: f64) {
    assert!(
        (actual - expected).abs() <= tolerance,
        "{actual} != {expected}"
    );
}
fn flags(skill: f64, threshold: f64) -> (f64, f64) {
    let k = 1.0 / (1.0 - skill);
    (1.0 - threshold.powf(k), (1.0 - threshold).powf(k))
}
fn trainer_link() -> Connection {
    Connection {
        id: "trainer-model".into(),
        from: Endpoint {
            node: "trainer".into(),
            port: "out".into(),
        },
        to: Endpoint {
            node: "model".into(),
            port: "in".into(),
        },
        protocol: Protocol::Grpc,
        ..Default::default()
    }
}

#[test]
fn threshold_sets_recall_precision_false_positives_accuracy_and_loss() {
    let (positive, requests) = (0.005, 20_000.0);
    for threshold in [0.3, 0.6, 0.9] {
        let mut level = level("threshold.json");
        level.targets = all_targets("payments");
        let mut board = level.given.clone();
        set(&mut board, "model", "threshold", number(threshold));
        let output = run(level, board);
        assert_eq!(output.report.classes[0].errors, 0.0);
        let (tpr, fpr) = flags(0.8, threshold);
        let flagged = positive * tpr + (1.0 - positive) * fpr;
        let accuracy = positive * tpr + (1.0 - positive) * (1.0 - fpr);
        near(measured(&output, Metric::Recall), tpr, 2e-6);
        near(measured(&output, Metric::FalsePositiveRate), fpr, 2e-6);
        near(
            measured(&output, Metric::Precision),
            positive * tpr / flagged,
            2e-6,
        );
        near(measured(&output, Metric::Accuracy), accuracy, 2e-6);
        near(measured(&output, Metric::Quality), accuracy, 2e-6);
        near(
            measured(&output, Metric::BudgetLoss),
            requests * (positive * (1.0 - tpr) * 120.0 + flagged * 2.0),
            1e-3,
        );
        near(measured(&output, Metric::DetectionTime), 0.0, 0.0);
    }
}

#[test]
fn budget_loss_has_a_best_threshold_and_the_postmortem_names_the_model() {
    let loss = |threshold: f64| {
        let level = level("threshold.json");
        let mut board = level.given.clone();
        set(&mut board, "model", "threshold", number(threshold));
        run(level, board)
    };
    let (low, middle, high) = (loss(0.3), loss(0.6), loss(0.9));
    assert!(!low.report.pass && middle.report.pass && !high.report.pass);
    let value = |output: &SimOutput| measured(output, Metric::BudgetLoss);
    assert!(value(&middle) < value(&low) && value(&middle) < value(&high));
    // Flag everything: the review cost fails. Flag little: misses fail recall.
    let step = &low.postmortem[1];
    assert_eq!(
        (step.metric.as_str(), step.part_id.as_deref()),
        ("falsePositiveRate", Some("model"))
    );
    assert_eq!(step.text_key, "sim.cause.falsePositiveRate");
    let step = &high.postmortem[1];
    assert_eq!(
        (step.metric.as_str(), step.part_id.as_deref()),
        ("recall", Some("model"))
    );
}

#[test]
fn leakage_applies_unless_a_point_in_time_store_is_on_the_path() {
    let recall = |point_in_time: Option<bool>| {
        let mut level = level("threshold.json");
        level.targets = all_targets("payments");
        let mut board = level.given.clone();
        set(&mut board, "model", "threshold", number(0.6));
        match point_in_time {
            Some(value) => set(
                &mut board,
                "features",
                "pointInTime",
                PropertyValue::Bool(value),
            ),
            None => {
                board.parts.retain(|part| part.id != "features");
                board.connections.retain(|link| link.id != "model-features");
            }
        }
        measured(&run(level, board), Metric::Recall)
    };
    near(recall(Some(true)), flags(0.8, 0.6).0, 2e-6);
    near(recall(Some(false)), flags(0.8 * 0.7, 0.6).0, 2e-6);
    near(recall(None), flags(0.8 * 0.7, 0.6).0, 2e-6);
}

#[test]
fn model_kind_selects_its_skill() {
    let mut level = level("threshold.json");
    level.targets = all_targets("payments");
    level.traffic.classes[0]
        .labels
        .as_mut()
        .unwrap()
        .skill_by_kind
        .insert("logistic".into(), 0.6);
    let mut board = level.given.clone();
    set(&mut board, "model", "threshold", number(0.6));
    set(
        &mut board,
        "model",
        "modelKind",
        PropertyValue::Text("logistic".into()),
    );
    near(
        measured(&run(level, board), Metric::Recall),
        flags(0.6, 0.6).0,
        2e-6,
    );
}

#[test]
fn labels_do_not_change_physical_results() {
    let mut labeled = level("threshold.json");
    labeled
        .targets
        .retain(|target| target.metric == Metric::ErrorRate);
    labeled.stars.third.metric = Metric::P99;
    let mut plain = labeled.clone();
    plain.traffic.classes[0].labels = None;
    let board = labeled.given.clone();
    let (a, b) = (run(labeled, board.clone()), run(plain, board));
    assert_eq!(a.report.classes, b.report.classes);
    assert_eq!(a.report.cost_usd_month, b.report.cost_usd_month);
    assert_ne!(a.hash, b.hash, "labels are part of the level input");
}

#[test]
fn quality_targets_need_labels_and_valid_values() {
    let mut level = level("threshold.json");
    let labels = level.traffic.classes[0].labels.take();
    let board = level.given.clone();
    assert!(
        Simulator::default()
            .run(&input(level.clone(), board.clone()))
            .is_err()
    );
    let mut labels = labels.unwrap();
    labels.positive_rate = 1.5;
    level.traffic.classes[0].labels = Some(labels);
    assert!(Simulator::default().run(&input(level, board)).is_err());
}

/// A real accuracy bound, so a low tick is not green.
fn drift_targets() -> Vec<Target> {
    let mut targets = all_targets("orders");
    targets[2] = target(Metric::Accuracy, "orders", Some(0.85), None);
    targets
}

#[test]
fn drift_monitor_detects_the_shift_and_a_linked_trainer_retrains() {
    let run_drift = |monitor: bool, trainer: bool| {
        let mut level = level("drift.json");
        level.targets = drift_targets();
        let mut board = level.given.clone();
        set(
            &mut board,
            "model",
            "driftMonitor",
            PropertyValue::Bool(monitor),
        );
        if trainer {
            board.connections.push(trainer_link());
        }
        run(level, board)
    };
    let shift = 432_000.0;
    let end = 720.0 * 3600.0;
    let none = run_drift(false, false);
    near(measured(&none, Metric::DetectionTime), end - shift, 0.0);
    assert_eq!(measured(&none, Metric::BudgetLoss), 0.0);
    assert!(measured(&none, Metric::SloTime) < 1.0);
    // Accuracy fails first. The postmortem names the model and the late alert.
    assert!(
        none.postmortem
            .iter()
            .any(|step| step.metric == "detectionTime"
                && step.part_id.as_deref() == Some("model")
                && step.text_key == "sim.cause.detectionTime")
    );
    // The alert fires when the loss reaches alertDrop: 0.04 at 0.02 per day.
    let alert = run_drift(true, false);
    near(measured(&alert, Metric::DetectionTime), 172_800.0, 0.0);
    assert_eq!(measured(&alert, Metric::BudgetLoss), 0.0);
    assert_eq!(
        measured(&alert, Metric::Accuracy),
        measured(&none, Metric::Accuracy)
    );
    // A retrain starts at each alert: every 2 days from day 7, 12 in the run.
    let fixed = run_drift(true, true);
    near(measured(&fixed, Metric::DetectionTime), 172_800.0, 0.0);
    near(measured(&fixed, Metric::BudgetLoss), 12.0 * 50.0, 1e-9);
    assert!(measured(&fixed, Metric::Accuracy) > measured(&none, Metric::Accuracy) + 0.02);
    assert!(fixed.report.pass, "{:#?}", fixed.report.targets);
    // A trainer with no monitor and no schedule changes nothing.
    let unused = run_drift(false, true);
    assert_eq!(
        measured(&unused, Metric::Accuracy),
        measured(&none, Metric::Accuracy)
    );
}

#[test]
fn a_retrain_schedule_needs_a_trainer_and_does_not_detect() {
    let mut level = level("drift.json");
    level.targets = all_targets("orders");
    level.traffic.classes[0]
        .labels
        .as_mut()
        .unwrap()
        .drift
        .as_mut()
        .unwrap()
        .retrain_every_seconds = 7.0 * 86_400.0;
    let mut board = level.given.clone();
    let without = run(level.clone(), board.clone());
    board.connections.push(trainer_link());
    let with = run(level, board);
    assert_eq!(measured(&without, Metric::BudgetLoss), 0.0);
    near(measured(&with, Metric::BudgetLoss), 4.0 * 50.0, 1e-9);
    near(
        measured(&with, Metric::DetectionTime),
        720.0 * 3600.0 - 432_000.0,
        0.0,
    );
    assert!(measured(&with, Metric::Accuracy) > measured(&without, Metric::Accuracy));
}

#[test]
fn exploration_stops_the_feedback_loss() {
    let accuracy = |exploration: f64| {
        let mut level = level("drift.json");
        level.targets = all_targets("orders");
        let labels = level.traffic.classes[0].labels.as_mut().unwrap();
        labels.drift = None;
        labels.feedback = Some(LabelFeedback {
            loss_per_day: 0.01,
            exploration_needed: 0.05,
            random_skill: 0.2,
        });
        let mut board = level.given.clone();
        set(&mut board, "model", "exploration", number(exploration));
        measured(&run(level, board), Metric::Accuracy)
    };
    // With enough exploration the skill stays at 0.95 * 0.8 + 0.05 * 0.2.
    let skill: f64 = 0.95 * 0.8 + 0.05 * 0.2;
    let (tpr, fpr) = flags(skill, 0.5);
    near(accuracy(0.05), 0.3 * tpr + 0.7 * (1.0 - fpr), 2e-6);
    assert!(accuracy(0.0) + 0.03 < accuracy(0.05));
}

fn vector_recall(width: f64, vectors: f64) -> f64 {
    let scale = 64.0 * vectors.log2() / 1e6_f64.log2();
    1.0 - 0.05 * (scale / width).powf(0.8)
}

#[test]
fn vector_recall_grows_with_search_width_and_costs_cpu() {
    let run_index = |ef: f64, recall: f64, hybrid: bool, rerank: bool| {
        let mut level = level("retrieval.json");
        level.targets = all_targets("questions");
        let mut board = level.given.clone();
        set(&mut board, "index", "efSearch", number(ef));
        set(&mut board, "index", "recall", number(recall));
        set(
            &mut board,
            "index",
            "hybridSearch",
            PropertyValue::Bool(hybrid),
        );
        set(&mut board, "index", "rerank", PropertyValue::Bool(rerank));
        // The index is the busiest part, so peak CPU shows its search width.
        set(&mut board, "index", "vcpu", number(1.0));
        set(&mut board, "api", "vcpu", number(64.0));
        level.given = board.clone();
        run(level, board)
    };
    let found = |recall: f64, hybrid: bool| {
        if hybrid {
            0.7 * (1.0 - (1.0 - recall) * 0.5) + 0.3 * (1.0 - (1.0 - 0.4 * recall) * 0.1)
        } else {
            0.7 * recall + 0.3 * 0.4 * recall
        }
    };
    let narrow = run_index(16.0, 0.0, false, false);
    let wide = run_index(128.0, 0.0, false, false);
    for (output, width) in [(&narrow, 16.0), (&wide, 128.0)] {
        assert_eq!(output.report.classes[0].errors, 0.0);
        let expected = found(vector_recall(width, 1e7), false);
        near(measured(output, Metric::Recall), expected, 2e-6);
        // Without rerank, 90 percent of found items reach the answer.
        near(measured(output, Metric::Quality), expected * 0.9, 2e-6);
        near(measured(output, Metric::Precision), 0.9, 2e-6);
    }
    assert!(measured(&wide, Metric::CpuUtilization) > measured(&narrow, Metric::CpuUtilization));
    // The recall prop widens a narrow search until it reaches its value.
    let target = run_index(16.0, 0.99, false, false);
    near(measured(&target, Metric::Recall), found(0.99, false), 2e-6);
    assert!(measured(&target, Metric::CpuUtilization) > measured(&wide, Metric::CpuUtilization));
    // The keyword leg finds exact terms; rerank keeps found items.
    let hybrid = run_index(128.0, 0.0, true, true);
    near(
        measured(&hybrid, Metric::Recall),
        found(vector_recall(128.0, 1e7), true),
        2e-6,
    );
    near(measured(&hybrid, Metric::Precision), 1.0, 2e-6);
    assert!(hybrid.report.pass, "{:#?}", hybrid.report.targets);
}

#[test]
fn a_path_with_no_vector_index_finds_nothing_when_retrieval_is_required() {
    let mut level = level("retrieval.json");
    level.targets = all_targets("questions");
    let mut board = level.given.clone();
    board.parts.retain(|part| part.id != "index");
    board.connections.retain(|link| link.id != "answers-index");
    level.given = board.clone();
    let output = run(level, board);
    assert_eq!(measured(&output, Metric::Recall), 0.0);
    assert_eq!(measured(&output, Metric::Quality), 0.0);
    let step = &output.postmortem;
    assert!(step.iter().all(|step| step.metric != "falsePositiveRate"));
}

#[test]
fn a_lower_similarity_threshold_hits_more_and_answers_wrong_more() {
    let run_cache = |threshold: f64| {
        let mut level = level("retrieval.json");
        level.targets = all_targets("questions");
        let mut board = level.given.clone();
        set(&mut board, "index", "efSearch", number(128.0));
        set(
            &mut board,
            "answers",
            "similarityThreshold",
            number(threshold),
        );
        run(level, board)
    };
    let (strict, loose) = (run_cache(0.98), run_cache(0.86));
    assert!(measured(&loose, Metric::HitRatio) > measured(&strict, Metric::HitRatio));
    assert!(measured(&loose, Metric::Precision) + 0.01 < measured(&strict, Metric::Precision));
    near(
        measured(&loose, Metric::BudgetLoss),
        (1.0 - measured(&loose, Metric::Quality)) * 0.5 * 3000.0,
        0.01,
    );
}

#[cfg(feature = "replay-state")]
#[test]
fn quality_state_survives_a_replay_restore() {
    use cogore_sim::replay_codec::StateBuffer;
    let mut level = level("drift.json");
    level.targets = all_targets("orders");
    let mut board = level.given.clone();
    set(
        &mut board,
        "model",
        "driftMonitor",
        PropertyValue::Bool(true),
    );
    board.connections.push(trainer_link());
    let input = input(level, board);
    let sim = Simulator::default();
    let mut source = sim.live_engine(&input).unwrap();
    let mut target = sim.live_engine(&input).unwrap();
    for _ in 0..200 {
        source.step(1).unwrap();
    }
    let mut saved = StateBuffer::new(4_000_000).unwrap();
    source.save_replay_state([7; 32], &mut saved).unwrap();
    for _ in 0..300 {
        target.step(1).unwrap();
    }
    target
        .restore_replay_state([7; 32], saved.bytes(), saved.capacity())
        .unwrap();
    for _ in 0..520 {
        source.step(1).unwrap();
        target.step(1).unwrap();
    }
    assert_eq!(source.summary(), target.summary());
}

#[test]
fn a_survive_checkpoint_keeps_quality_totals() {
    let mut level = level("threshold.json");
    level.targets = all_targets("payments");
    level.level_type = cogore_content::LevelType::Survive;
    level.survive = Some(
        serde_json::from_value(serde_json::json!({
            "waves": [
                {"at": 0, "duration": 5, "rateFactor": 1, "budgetGrant": 0, "buildSeconds": 1},
                {"at": 5, "duration": 5, "rateFactor": 1, "budgetGrant": 0, "buildSeconds": 1}
            ],
            "requiredSloFraction": 0
        }))
        .unwrap(),
    );
    let first = level.given.clone();
    let mut second = first.clone();
    set(&mut second, "model", "threshold", number(0.6));
    let mut input = input(level, first);
    input.checkpoints = vec![cogore_content::BoardCheckpoint {
        tick: 50,
        board: second,
    }];
    let output = Simulator::default().run(&input).unwrap();
    let loss = |threshold: f64| {
        let (tpr, fpr) = flags(0.8, threshold);
        10_000.0 * (0.005 * (1.0 - tpr) * 120.0 + (0.005 * tpr + 0.995 * fpr) * 2.0)
    };
    near(
        measured(&output, Metric::BudgetLoss),
        loss(0.3) + loss(0.6),
        1e-3,
    );
}
