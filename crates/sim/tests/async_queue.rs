use cogore_content::{LevelSpec, Metric};
use cogore_sim::{SimInput, SimOptions, Simulator};
fn input() -> SimInput {
    let level: LevelSpec = serde_json::from_str(include_str!(
        "../../../packages/content/levels/queue/queue-01.json"
    ))
    .unwrap();
    let board = serde_json::from_str(include_str!(
        "../../../packages/content/levels/queue/queue-01.ref.json"
    ))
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
fn completion(output: &cogore_sim::SimOutput) -> f64 {
    output
        .report
        .targets
        .iter()
        .find(|target| target.metric == Metric::CompletionTime)
        .unwrap()
        .measured
}
#[test]
fn producer_admission_does_not_wait_for_email_but_completion_does() {
    let simulator = Simulator::default();
    let request = input();
    let output = simulator.run(&request).unwrap();
    assert!(output.report.pass, "{:?}", output.report);
    assert!(output.report.p99_ms < 150.0);
    assert!(
        completion(&output) > 20.25 && completion(&output) < 20.5,
        "{}",
        completion(&output)
    );
    let mut direct = request.clone();
    direct.board = serde_json::from_str(include_str!(
        "../../../packages/content/levels/queue/queue-01.naive.json"
    ))
    .unwrap();
    let direct = simulator.run(&direct).unwrap();
    assert!(direct.report.p99_ms > 300.0);
    assert!(
        direct
            .postmortem
            .iter()
            .any(|cause| cause.part_id.as_deref() == Some("email")
                && cause.metric == "serviceLatency")
    );
    let mut short = request.clone();
    short.level.time.ticks = 201;
    let early = simulator.run(&short).unwrap();
    assert!(early.report.p99_ms < 150.0);
    assert!(!early.report.pass);
    assert!(
        early
            .report
            .limits
            .iter()
            .any(|limit| !limit.pass && limit.text_key == "sim.limit.deliveryComplete")
    );
    let mut failed = request;
    failed.level.events.push(cogore_content::Event::Fail {
        at: 5.0,
        part: Some("email".into()),
        zone: None,
        duration: Some(5.0),
    });
    let failed = simulator.run(&failed).unwrap();
    assert!(failed.report.p99_ms < 150.0);
    assert!(!failed.report.pass);
    assert!(failed.report.correctness.lost_writes > 0.0);
}

fn job_fixture(number: u32, kind: &str) -> SimInput {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../packages/content/levels/queue");
    let level: LevelSpec = serde_json::from_slice(
        &std::fs::read(root.join(format!("queue-{number:02}.json"))).unwrap(),
    )
    .unwrap();
    let board = serde_json::from_slice(
        &std::fs::read(root.join(format!("queue-{number:02}.{kind}.json"))).unwrap(),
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
#[test]
fn priority_fair_service_and_backpressure_change_the_measured_path() {
    let sim = Simulator::default();
    let request = job_fixture(17, "ref");
    let fair = sim.run(&request).unwrap();
    assert!(fair.report.pass, "{:?}", fair.report);
    let mut fifo = request.clone();
    set(
        &mut fifo,
        "jobs",
        "priority",
        cogore_content::PropertyValue::Bool(false),
    );
    let fifo = sim.run(&fifo).unwrap();
    assert!(
        fifo.report
            .targets
            .iter()
            .any(|target| target.metric == Metric::QueueLag
                && target.class.as_deref() == Some("paid")
                && !target.pass)
    );
    let mut strict = request;
    set(
        &mut strict,
        "jobs",
        "fairScheduling",
        cogore_content::PropertyValue::Bool(false),
    );
    let strict = sim.run(&strict).unwrap();
    assert!(
        strict
            .report
            .targets
            .iter()
            .any(|target| target.metric == Metric::QueueLag
                && target.class.as_deref() == Some("free")
                && !target.pass)
    );
    let request = job_fixture(11, "ref");
    let prompt = sim.run(&request).unwrap();
    assert!(prompt.report.pass, "{:?}", prompt.report);
    let mut blocked = request;
    set(
        &mut blocked,
        "jobs",
        "backpressure",
        cogore_content::PropertyValue::Bool(false),
    );
    let blocked = sim.run(&blocked).unwrap();
    assert!(blocked.report.p99_ms > 1000.0);
    assert!(prompt.report.p99_ms < 150.0);
    assert_eq!(prompt.report.correctness.lost_writes, 0.0);
    assert_eq!(blocked.report.correctness.lost_writes, 0.0);
}
#[test]
fn each_named_subscriber_has_independent_delivery_and_outage_progress() {
    let sim = Simulator::default();
    let request = job_fixture(8, "ref");
    let result = sim.run(&request).unwrap();
    assert!(result.report.pass, "{:?}", result.report);
    assert_eq!(result.report.correctness.lost_writes, 0.0);
    let subscriber = |id: &str| {
        result
            .timeline
            .part_ids
            .iter()
            .position(|part| part == id)
            .unwrap()
    };
    assert!(result.timeline.frames[70].parts[subscriber("billing")].cpu > 0);
    assert_eq!(
        result.timeline.frames[70].parts[subscriber("analytics")].state,
        cogore_sim::PartState::Failed
    );
    let competing = sim.run(&job_fixture(8, "naive")).unwrap();
    assert!(competing.report.correctness.lost_writes > 5000.0);
    assert!(!competing.report.pass);
    let mut missing = request.clone();
    missing
        .board
        .connections
        .retain(|link| link.to.node != "analytics");
    let missing = sim.run(&missing).unwrap();
    assert!(missing.report.correctness.lost_writes >= 1999.0);
    assert!(missing.report.limits.iter().any(|limit| !limit.pass
        && limit.text_key == "sim.limit.namedDestinations"
        && limit.part_ids.contains(&"analytics".into())));
    let mut isolated = request;
    isolated.level.events[0] = cogore_content::Event::Fail {
        at: 5.0,
        part: Some("analytics".into()),
        zone: None,
        duration: Some(100.0),
    };
    let result = sim.run(&isolated).unwrap();
    assert!(result.report.limits.iter().any(|limit| !limit.pass
        && limit.text_key == "sim.limit.namedDestinations"
        && limit.part_ids == vec!["analytics".to_owned()]));
    isolated.board.parts.retain(|part| part.id != "publisher");
    isolated.board.connections.clear();
    let result = sim.run(&isolated).unwrap();
    assert!(
        result
            .report
            .limits
            .iter()
            .any(|limit| !limit.pass && limit.text_key == "sim.limit.namedDestinations")
    );
}
#[test]
fn named_subscriber_backlog_survives_a_capacity_checkpoint() {
    let mut request = job_fixture(8, "ref");
    request.level.traffic.classes[0]
        .jobs
        .get_or_insert_with(Default::default)
        .duration_seconds = 0.2;
    request.level.level_type = cogore_content::LevelType::Survive;
    request.level.survive = Some(serde_json::from_value(serde_json::json!({"requiredSloFraction":0,"waves":[{"at":7,"duration":33,"rateFactor":1,"budgetGrant":100,"buildSeconds":5,"events":[]}]})).unwrap());
    let mut upgraded = request.board.clone();
    upgraded
        .parts
        .iter_mut()
        .find(|part| part.id == "publisher")
        .unwrap()
        .props
        .insert(
            "replicas".into(),
            cogore_content::PropertyValue::Number(2.0),
        );
    request.checkpoints.push(cogore_content::BoardCheckpoint {
        tick: 70,
        board: upgraded,
    });
    let mut engine = Simulator::default().engine(&request).unwrap();
    engine.step(70).unwrap();
    let before = engine.queue_flight_storage();
    assert!(
        before[1] > 0,
        "the checkpoint must have unfinished physical flights"
    );
    engine.step(1).unwrap();
    let after = engine.queue_flight_storage();
    assert_eq!(after[0], before[0]);
    assert_eq!(after[3], before[3]);
    assert!(after[1] > 0, "the new graph owns copied subscriber flights");
    engine.step(request.level.time.ticks - 71).unwrap();
    let result = engine.output();
    assert!(result.report.pass, "{:?}", result.report);
    assert_eq!(result.report.correctness.lost_writes, 0.0);
    assert_eq!(result.report.correctness.duplicates, 0.0);
}
#[test]
fn named_fanout_copies_share_the_publishers_real_nic() {
    let mut request = job_fixture(8, "ref");
    request.level.events.clear();
    request.level.traffic.classes[0].req_bytes = 1_000_000;
    request.level.traffic.classes[0].resp_bytes = 0;
    let sim = Simulator::default();
    let short = sim.run(&request).unwrap();
    assert!(
        short
            .report
            .limits
            .iter()
            .any(|limit| !limit.pass && limit.text_key == "sim.limit.namedDestinations")
    );
    request.level.time.ticks = 1000;
    let drained = sim.run(&request).unwrap();
    assert!(
        drained
            .report
            .limits
            .iter()
            .any(|limit| limit.pass && limit.text_key == "sim.limit.namedDestinations")
    );
    assert!(completion(&drained) >= 60.0);
}
fn set(
    request: &mut SimInput,
    id: &str,
    key: &str,
    value: impl Into<cogore_content::PropertyValue>,
) {
    request
        .board
        .parts
        .iter_mut()
        .find(|part| part.id == id)
        .unwrap()
        .props
        .insert(key.into(), value.into());
}
#[test]
fn initial_jobs_use_worker_cpu_and_disappear_only_after_completion() {
    let sim = Simulator::default();
    let request = job_fixture(2, "ref");
    let result = sim.run(&request).unwrap();
    assert!(result.report.pass, "{:?}", result.report);
    let queue = result
        .timeline
        .part_ids
        .iter()
        .position(|id| id == "jobs")
        .unwrap();
    assert_eq!(result.timeline.frames[0].parts[queue].queue, u16::MAX);
    assert_eq!(result.timeline.frames.last().unwrap().parts[queue].queue, 0);
    let mut constrained = request.clone();
    set(
        &mut constrained,
        "jobs",
        "consumers",
        cogore_content::PropertyValue::Number(1000.0),
    );
    set(
        &mut constrained,
        "worker",
        "replicas",
        cogore_content::PropertyValue::Number(1.0),
    );
    let slow = sim.run(&constrained).unwrap();
    assert!(completion(&slow) > completion(&result) * 1.2);
    assert!(!sim.run(&job_fixture(2, "naive")).unwrap().report.pass);
    let mut disconnected = request;
    disconnected.level.level_type = cogore_content::LevelType::Build;
    disconnected.board.connections.clear();
    assert!(
        sim.run(&disconnected)
            .unwrap()
            .report
            .limits
            .iter()
            .any(|limit| !limit.pass && limit.text_key == "sim.limit.acceptedJobs")
    );
}
#[test]
fn duplicate_attempts_need_idempotency_or_a_valid_lease() {
    let sim = Simulator::default();
    for number in [4, 16] {
        let reference = sim.run(&job_fixture(number, "ref")).unwrap();
        let naive = sim.run(&job_fixture(number, "naive")).unwrap();
        assert!(reference.report.pass);
        assert_eq!(reference.report.correctness.duplicates, 0.0);
        assert!(naive.report.correctness.duplicates > 0.0);
        assert!(naive.report.classes[0].retries > 0.0);
    }
    let poison = sim.run(&job_fixture(3, "ref")).unwrap();
    assert!(poison.report.pass);
    assert_eq!(poison.report.correctness.lost_writes, 0.0);
    let mut no_record = job_fixture(3, "ref");
    set(
        &mut no_record,
        "jobs",
        "deadLetters",
        cogore_content::PropertyValue::Bool(false),
    );
    let lost = sim.run(&no_record).unwrap();
    assert_eq!(lost.report.correctness.lost_writes, 1.0);
}
#[test]
fn a_delayed_job_has_no_early_effect_even_with_free_workers() {
    let sim = Simulator::default();
    let mut request = job_fixture(12, "ref");
    request.level.time.ticks = 59;
    request.level.time.tick_seconds = 1.0;
    let reference = sim.run(&request).unwrap();
    assert!(
        reference
            .report
            .limits
            .iter()
            .any(|limit| limit.pass && limit.text_key == "sim.limit.noEarlyDelivery")
    );
    let mut early = request;
    set(
        &mut early,
        "reminders",
        "delayed",
        cogore_content::PropertyValue::Bool(false),
    );
    let early = sim.run(&early).unwrap();
    assert!(early.report.limits.iter().any(|limit| !limit.pass
        && limit.text_key == "sim.limit.noEarlyDelivery"
        && limit.measured.unwrap() > 0.0));
}

#[test]
fn fixed_initial_work_is_billed_once_and_self_hosted_queues_have_no_request_fee() {
    let sim = Simulator::default();
    let rabbit = sim.run(&job_fixture(2, "ref")).unwrap();
    assert!(
        !rabbit
            .report
            .invoice
            .iter()
            .any(|line| line.item == "requests.queue")
    );
    let mut managed = job_fixture(2, "ref");
    managed.level.level_type = cogore_content::LevelType::Build;
    managed.level.limits.budget_usd_per_month = Some(10000.0);
    managed
        .board
        .parts
        .iter_mut()
        .find(|part| part.id == "jobs")
        .unwrap()
        .part_type = "queue.managed".into();
    let first = sim.run(&managed).unwrap();
    managed.level.time.ticks *= 2;
    let longer = sim.run(&managed).unwrap();
    let fee = |output: &cogore_sim::SimOutput| {
        output
            .report
            .invoice
            .iter()
            .filter(|line| line.item == "requests.queue")
            .map(|line| line.cost_usd_month)
            .sum::<f64>()
    };
    assert!((fee(&first) - 0.8).abs() < 1e-8);
    assert!((fee(&first) - fee(&longer)).abs() < 1e-8);
}
