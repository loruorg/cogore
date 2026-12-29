use cogore_content::{Event, LevelSpec, LevelType, Metric};
use cogore_sim::{SimInput, SimOptions, Simulator, replication::ReplicationState};
use serde_json::json;

fn input(reads: usize, rate: f64) -> SimInput {
    let mut level: LevelSpec = serde_json::from_str(include_str!(
        "../../../packages/content/levels/signal/signal-01.json"
    ))
    .unwrap();
    level.level_type = LevelType::Build;
    level.time.ticks = 100;
    level.limits = Default::default();
    level.limits.budget_usd_per_month = None;
    level.targets = serde_json::from_value(json!([
        {"metric":"cpuUtilization","max":100},
        {"metric":"bandwidthMbps","max":100000},
        {"metric":"errorRate","max":1},
        {"metric":"p99","max":100000}
    ]))
    .unwrap();
    level.traffic = serde_json::from_value(json!({"primaryClass":"reads","classes":[{
        "id":"reads","from":"users","rate":{"base":rate,"curve":"flat"},
        "reqBytes":100,"respBytes":1000,"readRatio":1,"keys":{"count":1000,"zipf":0}
    }]}))
    .unwrap();
    level.given = serde_json::from_value(json!({"parts":[
        {"id":"users","type":"client.web","props":{"connections":10000,"newConnectionRatio":0}},
        {"id":"store","type":"db.kv","props":{"replicas":3,"vcpu":1,"ramGb":1,
            "readsPerVcpu":1000,"readQuorum":reads,"writeQuorum":2,"replication":"async"}}
    ],"connections":[{"id":"query","from":{"node":"users","port":"out"},
        "to":{"node":"store","port":"in"},"protocol":"http2","latency":0}],"zones":[]}))
    .unwrap();
    SimInput {
        seed: 42,
        board: level.given.clone(),
        level,
        options: SimOptions::default(),
        answer: None,
        checkpoints: vec![],
        lab: None,
        par: None,
    }
}
fn value(output: &cogore_sim::SimOutput, metric: Metric) -> f64 {
    output
        .report
        .targets
        .iter()
        .find(|target| target.metric == metric)
        .unwrap()
        .measured
}
fn state(reads: usize) -> ReplicationState {
    let input = input(reads, 1000.0);
    ReplicationState::new(&input.board.parts[1], &input.level.traffic.classes).unwrap()
}
#[test]
fn each_read_copy_has_one_attempt_one_reply_and_its_own_payload() {
    for r in 1..=3 {
        let mut state = state(r);
        let effect = state.tick(0.0, 0.1, &[1000.0], &[0.0]).unwrap()[0].clone();
        assert_eq!(effect.read_attempts, 100.0 * r as f64);
        assert_eq!(effect.read_replies, effect.read_attempts);
        assert_eq!(effect.read_request_bytes, effect.read_attempts * 100.0);
        assert_eq!(effect.read_response_bytes, effect.read_replies * 1000.0);
        let plan = state.read_work();
        assert_eq!(
            plan.internal_wire_bytes(100.0, 1000.0),
            (r - 1) as f64 * 1100.0
        );
        assert_eq!(
            plan.internal_nic_bytes(100.0, 1000.0),
            (r - 1) as f64 * 2200.0
        );
    }
}
#[test]
fn missing_replies_keep_failed_attempt_bytes_but_do_not_run_ghost_reads() {
    let mut state = state(3);
    state.fail_primary(0.0).unwrap();
    let effect = state.tick(0.0, 0.1, &[1000.0], &[0.0]).unwrap()[0].clone();
    assert!(!effect.read_available);
    assert_eq!(effect.read_attempts, 300.0);
    assert_eq!(effect.read_replies, 200.0);
    assert_eq!(effect.read_request_bytes, 30000.0);
    assert_eq!(effect.read_response_bytes, 200000.0);
    let plan = state.read_work();
    assert_eq!(plan.internal_wire_bytes(100.0, 1000.0), 1200.0);
    assert_eq!(plan.internal_nic_bytes(100.0, 1000.0), 2300.0);
    assert_eq!(plan.completion_ms(&[Some(1.0), Some(2.0), None]), None);
}
#[test]
fn quorum_waits_for_the_required_reply_in_any_arrival_order() {
    let work = state(3).read_work();
    for replies in [
        [Some(2.0), Some(20.0), Some(7.0)],
        [Some(20.0), Some(7.0), Some(2.0)],
        [Some(7.0), Some(2.0), Some(20.0)],
    ] {
        assert_eq!(work.completion_ms(&replies), Some(20.0));
    }
    assert_eq!(work.completion_ms(&[Some(2.0), None, Some(7.0)]), None);
    assert_eq!(
        work.completion_ms(&[Some(2.0), Some(f64::NAN), Some(7.0)]),
        None
    );
}
#[test]
fn quorum_reads_share_the_same_cpu_and_add_only_real_internal_payload() {
    let sim = Simulator::default();
    let one = sim.run(&input(1, 1000.0)).unwrap();
    let two = sim.run(&input(2, 1000.0)).unwrap();
    assert!(
        one.report.limits.iter().all(|limit| limit.pass),
        "{:?}",
        one.report.limits
    );
    assert!(
        two.report.limits.iter().all(|limit| limit.pass),
        "{:?}",
        two.report.limits
    );
    assert!((value(&one, Metric::CpuUtilization) - 1.0 / 3.0).abs() < 1e-6);
    assert!((value(&two, Metric::CpuUtilization) - 2.0 / 3.0).abs() < 1e-6);
    assert!(
        (value(&two, Metric::BandwidthMbps) - value(&one, Metric::BandwidthMbps) - 8.8).abs()
            < 1e-6
    );
    assert!(two.report.p99_ms > one.report.p99_ms);
    assert_eq!(two.timeline.connection_ids, one.timeline.connection_ids);
    assert_eq!(two.report.cost_usd_month, one.report.cost_usd_month);
}
#[test]
fn extra_quorum_work_saturates_cpu_without_adding_unbilled_replicas() {
    let sim = Simulator::default();
    let one = sim.run(&input(1, 2000.0)).unwrap();
    let two = sim.run(&input(2, 2000.0)).unwrap();
    assert_eq!(value(&one, Metric::ErrorRate), 0.0);
    assert!(value(&two, Metric::CpuUtilization) > 1.0);
    assert!(two.report.p99_ms > one.report.p99_ms * 10.0);
    assert_eq!(two.report.cost_usd_month, one.report.cost_usd_month);
}
#[test]
fn a_failed_replica_removes_its_capacity_and_cannot_satisfy_r_three() {
    let mut selected = input(3, 100.0);
    selected.level.events.push(Event::Fail {
        at: 1.0,
        part: Some("store".into()),
        zone: None,
        duration: Some(2.0),
    });
    let output = Simulator::default().run(&selected).unwrap();
    assert_eq!(output.timeline.frames[5].classes[0].error_rate, 0.0);
    assert_eq!(output.timeline.frames[15].classes[0].error_rate, 1.0);
    assert_eq!(output.timeline.frames[35].classes[0].error_rate, 0.0);
}

#[test]
fn internal_copies_compete_for_the_existing_nic_budget() {
    let sim = Simulator::default();
    let mut single = input(1, 100.0);
    for board in [&mut single.board, &mut single.level.given] {
        board.parts[1]
            .props
            .insert("nicMbps".into(), cogore_content::PropertyValue::Number(0.5));
    }
    single
        .level
        .targets
        .iter_mut()
        .find(|target| target.metric == Metric::P99)
        .unwrap()
        .max = Some(500.0);
    let one = sim.run(&single).unwrap();
    for board in [&mut single.board, &mut single.level.given] {
        board.parts[1].props.insert(
            "readQuorum".into(),
            cogore_content::PropertyValue::Number(2.0),
        );
    }
    let two = sim.run(&single).unwrap();
    assert!(one.report.pass, "{:?}", one.report.targets);
    assert!(!two.report.pass);
    assert!(
        two.postmortem
            .iter()
            .any(|cause| cause.metric == "bandwidth" && cause.part_id.as_deref() == Some("store")),
        "{:?}",
        two.postmortem
    );
    assert!(two.report.p99_ms > 500.0);
    assert_eq!(one.report.cost_usd_month, two.report.cost_usd_month);
}

#[test]
fn multiple_classes_share_the_same_read_quorum_cpu_and_network() {
    let sim = Simulator::default();
    let single = sim.run(&input(2, 2000.0)).unwrap();
    let mut split = input(2, 1000.0);
    let mut other = split.level.traffic.classes[0].clone();
    other.id = "other".into();
    split.level.traffic.classes.push(other);
    let split = sim.run(&split).unwrap();
    assert!(
        (value(&single, Metric::CpuUtilization) - value(&split, Metric::CpuUtilization)).abs()
            < 1e-9
    );
    assert!(
        (value(&single, Metric::BandwidthMbps) - value(&split, Metric::BandwidthMbps)).abs() < 1e-6
    );
    assert_eq!(single.report.cost_usd_month, split.report.cost_usd_month);
}

#[test]
fn replica_count_failure_and_partition_grid_conserves_read_work() {
    for replicas in 1..=7 {
        for r in 1..=replicas {
            for live in 1..=replicas {
                let selected = input(r, 1000.0);
                let mut part = selected.board.parts[1].clone();
                part.props.insert(
                    "replicas".into(),
                    cogore_content::PropertyValue::Number(replicas as f64),
                );
                part.props.insert(
                    "writeQuorum".into(),
                    cogore_content::PropertyValue::Number(1.0),
                );
                let mut state =
                    ReplicationState::new(&part, &selected.level.traffic.classes).unwrap();
                for _ in live..replicas {
                    state.fail_primary(0.0).unwrap();
                }
                let effect = state.tick(0.0, 0.2, &[75.25], &[0.0]).unwrap()[0].clone();
                assert!((effect.read_attempts - 15.05 * r as f64).abs() < 1e-10);
                assert!((effect.read_replies - 15.05 * r.min(live) as f64).abs() < 1e-10);
                assert_eq!(effect.read_available, live >= r);
                assert_eq!(state.read_work().reachable, live);
            }
        }
    }
    let mut state = state(2);
    state.partition(1).unwrap();
    assert_eq!(state.read_work().reachable, 1);
    assert!(!state.read_work().available());
    state.heal();
    assert_eq!(state.read_work().reachable, 3);
    assert!(state.read_work().available());
}

#[test]
fn asymmetric_apply_delays_measure_intersection_from_real_progress() {
    let mut single = state(1);
    let mut quorum = state(2);
    for state in [&mut single, &mut quorum] {
        state.set_apply_delays(&[0.05, 0.05, 0.15]).unwrap();
    }
    let mut stale = 0.0;
    let mut committed = [0.0; 2];
    for tick in 0..30 {
        let now = tick as f64 * 0.1;
        let one = single.tick(now, 0.1, &[400.0], &[100.0]).unwrap()[0].clone();
        let two = quorum.tick(now, 0.1, &[400.0], &[100.0]).unwrap()[0].clone();
        stale += one.stale_reads;
        assert_eq!(two.stale_reads, 0.0);
        assert_eq!(one.read_attempts, 40.0);
        assert_eq!(two.read_attempts, 80.0);
        committed[0] += one.committed_writes * 0.1;
        committed[1] += two.committed_writes * 0.1;
        assert_eq!(one.committed_writes, two.committed_writes);
        let progress = single.progress(0).unwrap();
        let expected_stale =
            40.0 * -(-(progress.committed - progress.applied[2]) / 1000.0).exp_m1();
        assert!((one.stale_reads - expected_stale).abs() < 1e-10);
        assert!(progress.applied[2] < progress.committed);
        assert!(progress.applied[1] >= progress.committed);
        assert!((progress.applied[0] - (tick + 1) as f64 * 10.0).abs() < 1e-9);
        assert!((progress.committed - committed[0]).abs() < 1e-9);
    }
    assert!(stale > 10.0, "{stale}");
    assert_eq!(committed[0], committed[1]);
}

#[test]
fn primary_applies_locally_and_delays_keep_stable_replica_indices_after_failover() {
    let mut source = input(1, 1000.0);
    source.board.parts[1].props.insert(
        "writeQuorum".into(),
        cogore_content::PropertyValue::Number(1.0),
    );
    let mut state =
        ReplicationState::new(&source.board.parts[1], &source.level.traffic.classes).unwrap();
    state.set_apply_delays(&[3600.0, 0.05, 0.15]).unwrap();
    let effect = state.tick(0.0, 0.1, &[0.0], &[100.0]).unwrap()[0].clone();
    assert_eq!(effect.write_delay_ms, 0.0);
    assert_eq!(effect.committed_writes, 100.0);
    assert_eq!(state.progress(0).unwrap().applied, &[10.0, 5.0, 0.0]);
    state.fail_primary(0.1).unwrap();
    assert_eq!(state.primary_index(), Some(1));
    state.recover_replica(0).unwrap();
    state.tick(0.1, 0.1, &[0.0], &[100.0]).unwrap();
    let progress = state.progress(0).unwrap();
    assert_eq!(progress.applied[1], 15.0);
    assert_eq!(
        progress.applied[0], 5.0,
        "Recovered old primary keeps its fixed delay"
    );
    assert!(progress.applied[2] <= 5.0 + 1e-9);
}

#[test]
fn authored_delay_set_is_bounded_and_cannot_change_after_admission() {
    let mut state = state(2);
    for delays in [
        vec![],
        vec![0.1; 2],
        vec![0.1; 4],
        vec![0.1, -1.0, 0.1],
        vec![0.1, f64::NAN, 0.1],
        vec![0.1, f64::INFINITY, 0.1],
        vec![0.1, 3600.01, 0.1],
    ] {
        assert!(state.set_apply_delays(&delays).is_err());
    }
    state.set_apply_delays(&[0.0, 0.05, 0.15]).unwrap();
    state.tick(0.0, 0.1, &[1.0], &[1.0]).unwrap();
    assert!(state.set_apply_delays(&[0.1; 3]).is_err());
}
