use cogore_content::{Event, LevelSpec, Metric, PropertyValue};
use cogore_sim::{SimInput, SimOptions, Simulator};
fn input(number: u32, kind: &str) -> SimInput {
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
    let answer = level
        .order_puzzle
        .as_ref()
        .map(|order| cogore_content::PlayerAnswer::Order {
            steps: order.solution.clone(),
        })
        .or_else(|| {
            level
                .choose
                .as_ref()
                .map(|choose| cogore_content::PlayerAnswer::Choose {
                    option: choose.correct.clone(),
                })
        });
    SimInput {
        seed: level.seed,
        level,
        board,
        options: SimOptions::default(),
        answer,
        checkpoints: vec![],
        lab: None,
        par: None,
    }
}
fn set(input: &mut SimInput, part: &str, key: &str, value: f64) {
    input
        .board
        .parts
        .iter_mut()
        .find(|p| p.id == part)
        .unwrap()
        .props
        .insert(key.into(), PropertyValue::Number(value));
}
fn metric(output: &cogore_sim::SimOutput, metric: Metric) -> f64 {
    output
        .report
        .targets
        .iter()
        .find(|target| target.metric == metric)
        .unwrap()
        .measured
}
#[test]
fn independent_partition_owners_need_keyed_order_and_real_worker_capacity() {
    let sim = Simulator::default();
    let keyed = sim.run(&input(5, "ref")).unwrap();
    let unkeyed = sim.run(&input(5, "naive")).unwrap();
    assert!(keyed.report.pass, "{:?}", keyed.report);
    assert_eq!(keyed.report.correctness.out_of_order, 0.0);
    assert!(unkeyed.report.correctness.out_of_order > 0.0);
    let mut one = input(5, "naive");
    set(&mut one, "consumer", "replicas", 1.0);
    assert_eq!(sim.run(&one).unwrap().report.correctness.out_of_order, 0.0);
    let fast = sim.run(&input(7, "ref")).unwrap();
    let slow = sim.run(&input(7, "naive")).unwrap();
    assert!(fast.report.pass);
    assert!(metric(&slow, Metric::QueueLag) > 1000.0);
    let mut more = input(7, "ref");
    set(&mut more, "consumer", "replicas", 20.0);
    let mut one_partition = more.clone();
    set(&mut one_partition, "events", "partitions", 1.0);
    assert!(metric(&sim.run(&one_partition).unwrap(), Metric::QueueLag) > 1000.0);
    assert_eq!(metric(&sim.run(&more).unwrap(), Metric::QueueLag), 0.0);
}
#[test]
fn log_retention_charges_stored_bytes_and_rejects_missing_required_history() {
    let sim = Simulator::default();
    let reference = sim.run(&input(10, "ref")).unwrap();
    let naive = sim.run(&input(10, "naive")).unwrap();
    assert!(reference.report.pass);
    assert!((metric(&reference, Metric::DiskGb) - 1.327104).abs() < 1e-6);
    assert!((metric(&naive, Metric::DiskGb) - 2.21184).abs() < 1e-6);
    assert!(
        naive
            .postmortem
            .iter()
            .any(|cause| cause.part_id.as_deref() == Some("events") && cause.metric == "disk")
    );
    let mut missing = input(10, "ref");
    set(&mut missing, "events", "retentionHours", 24.0);
    assert!(
        sim.run(&missing)
            .unwrap()
            .report
            .limits
            .iter()
            .any(|limit| !limit.pass && limit.text_key == "sim.limit.logRetention")
    );
}
#[test]
fn a_consumer_outage_keeps_log_progress_and_recovers_after_the_source_stops() {
    let sim = Simulator::default();
    let mut request = input(5, "ref");
    request.level.time.ticks = 600;
    request.level.traffic.classes[0].rate = serde_json::from_value(serde_json::json!({
        "base":1000,"curve":"points","points":[{"at":0,"rate":1000},{"at":19.9,"rate":1000},{"at":20,"rate":0}]
    })).unwrap();
    request.level.events.push(Event::Fail {
        at: 5.0,
        part: Some("consumer".into()),
        zone: None,
        duration: Some(10.0),
    });
    let result = sim.run(&request).unwrap();
    let log = result
        .timeline
        .part_ids
        .iter()
        .position(|id| id == "events")
        .unwrap();
    assert!(result.timeline.frames[120].parts[log].queue > 5000);
    assert_eq!(result.timeline.frames.last().unwrap().parts[log].queue, 0);
    assert_eq!(result.report.correctness.lost_writes, 0.0);
}
#[test]
fn a_failed_log_group_does_not_stop_the_other_group() {
    let mut request = input(5, "ref");
    request.level.level_type = cogore_content::LevelType::Build;
    request.level.choose = None;
    request.answer = None;
    request.level.limits.allowed_parts.push("svc.worker".into());
    request.level.limits.max_parts = Some(20);
    request.level.limits.budget_usd_per_month = Some(10000.0);
    request.level.time.ticks = 300;
    set(&mut request, "events", "consumerGroups", 2.0);
    let mut second = request
        .board
        .parts
        .iter()
        .find(|part| part.id == "consumer")
        .unwrap()
        .clone();
    second.id = "consumer-two".into();
    second.locked = false;
    request.board.parts.push(second.clone());
    request.level.given.parts.push(second);
    let mut link = request
        .board
        .connections
        .iter()
        .find(|link| link.from.node == "events")
        .unwrap()
        .clone();
    link.id = "second-group".into();
    link.to.node = "consumer-two".into();
    request.board.connections.push(link);
    request.level.events.push(Event::Fail {
        at: 5.0,
        part: Some("consumer-two".into()),
        zone: None,
        duration: Some(10.0),
    });
    let result = Simulator::default().run(&request).unwrap();
    let first = result
        .timeline
        .part_ids
        .iter()
        .position(|id| id == "consumer")
        .unwrap();
    let second = result
        .timeline
        .part_ids
        .iter()
        .position(|id| id == "consumer-two")
        .unwrap();
    assert!(result.timeline.frames[100].parts[first].cpu > 0);
    assert_eq!(
        result.timeline.frames[100].parts[second].state,
        cogore_sim::PartState::Failed
    );
    assert!(
        result.timeline.frames[150..161]
            .iter()
            .any(|frame| frame.parts[second].cpu > frame.parts[first].cpu)
    );
    assert_eq!(result.report.correctness.lost_writes, 0.0);
}
#[test]
fn failed_log_apply_attempts_still_use_reader_and_consumer_cpu() {
    let sim = Simulator::default();
    let mut request = input(5, "ref");
    request.level.time.ticks = 100;
    let receiver: cogore_content::Part = serde_json::from_value(serde_json::json!({"id":"consumer","type":"ext.api","props":{"vcpu":8,"ramGb":8,"replicas":8,"rpm":600000,"ttftMs":1,"errorRate":0}})).unwrap();
    *request
        .board
        .parts
        .iter_mut()
        .find(|part| part.id == "consumer")
        .unwrap() = receiver.clone();
    *request
        .level
        .given
        .parts
        .iter_mut()
        .find(|part| part.id == "consumer")
        .unwrap() = receiver;
    request
        .board
        .connections
        .iter_mut()
        .find(|link| link.to.node == "consumer")
        .unwrap()
        .protocol = cogore_content::Protocol::Http2;
    request
        .level
        .given
        .connections
        .iter_mut()
        .find(|link| link.to.node == "consumer")
        .unwrap()
        .protocol = cogore_content::Protocol::Http2;
    let clean = sim.run(&request).unwrap();
    set(&mut request, "consumer", "errorRate", 0.5);
    request
        .level
        .given
        .parts
        .iter_mut()
        .find(|part| part.id == "consumer")
        .unwrap()
        .props
        .insert("errorRate".into(), PropertyValue::Number(0.5));
    let retry = sim.run(&request).unwrap();
    for id in ["events", "consumer"] {
        let part = clean
            .timeline
            .part_ids
            .iter()
            .position(|part| part == id)
            .unwrap();
        assert!(
            retry.timeline.frames[90].parts[part].cpu > clean.timeline.frames[90].parts[part].cpu,
            "{id}"
        );
    }
    assert_eq!(retry.report.correctness.lost_writes, 0.0);
}
