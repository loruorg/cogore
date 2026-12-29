use cogore_content::{Part, TrafficClass};
use cogore_sim::log_state::LogState;
fn class() -> TrafficClass {
    serde_json::from_value(serde_json::json!({"id":"events","from":"users","rate":{"base":100},"reqBytes":1024,"respBytes":0,"readRatio":0,"keys":{"count":100,"zipf":0},"jobs":{"durationSeconds":0.02}})).unwrap()
}
fn part(props: serde_json::Value) -> Part {
    serde_json::from_value(serde_json::json!({"id":"log","type":"log.kafka","props":props}))
        .unwrap()
}
fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-6, "{a} != {b}");
}

#[test]
fn expiry_moves_group_positions_without_delivering_lost_events() {
    let mut state = LogState::new(
        &part(serde_json::json!({"consumerGroups":2,"retentionHours":1.0/3600.0})),
        &[class()],
        1,
    )
    .unwrap();
    state.append(0, 0.0, 100.0).unwrap();
    state.tick(0.0, 1.0, &[20.0, 0.0], 1.0, true).unwrap();
    near(state.group_completed(0, 0).unwrap(), 20.0);
    near(state.group_completed(1, 0).unwrap(), 0.0);
    let previous = state.group_position(0, 0).unwrap();
    let effect = state.tick(1.0, 1.0, &[1000.0, 1000.0], 1.0, true).unwrap()[0];
    near(effect.lost, 180.0);
    near(state.group_position(0, 0).unwrap() - previous, 80.0);
    near(state.group_completed(0, 0).unwrap(), 0.0);
    near(state.group_completed(1, 0).unwrap(), 0.0);
    assert!(state.group_completed(2, 0).is_none());
    assert!(state.group_completed(0, 1).is_none());
}

#[test]
fn groups_keep_independent_progress_and_replay_uses_real_capacity() {
    let mut s = LogState::new(
        &part(serde_json::json!({"consumerGroups":2,"initialEntries":1000})),
        &[class()],
        9,
    )
    .unwrap();
    near(s.stored_bytes(), 512000.0);
    let e = s.tick(0.0, 5.0, &[100.0, 20.0], 1.0, true).unwrap()[0];
    near(e.completed, 600.0);
    near(e.pending, 1400.0);
    near(s.group_position(0, 0).unwrap(), 500.0);
    near(s.group_position(1, 0).unwrap(), 100.0);
    assert!(s.request_replay(0, 0, 0.0).unwrap());
    near(s.group_position(1, 0).unwrap(), 100.0);
    near(
        s.tick(5.0, 1.0, &[100.0, 0.0], 1.0, true).unwrap()[0].completed,
        100.0,
    );
    near(s.group_position(0, 0).unwrap(), 100.0);
}
#[test]
fn extra_replicas_cannot_create_partition_or_physical_capacity() {
    let run = |replicas, rate| {
        let mut s = LogState::new(
            &part(serde_json::json!({"partitions":2,"initialEntries":1000})),
            &[class()],
            9,
        )
        .unwrap();
        s.tick(0.0, 1.0, &[rate], replicas, true).unwrap()[0].completed
    };
    near(run(2.0, 200.0), 200.0);
    near(run(8.0, 800.0), 200.0);
    assert!(run(8.0, 200.0) <= run(2.0, 200.0));
    near(run(0.0, 1000.0), 0.0);
}
#[test]
fn one_owner_and_keyed_placement_keep_order() {
    let run = |keyed, replicas| {
        let mut s = LogState::new(
            &part(serde_json::json!({"partitions":8,"partitionByKey":keyed})),
            &[class()],
            8,
        )
        .unwrap();
        s.append(0, 0.0, 1000.0).unwrap();
        s.tick(0.0, 1.0, &[1000.0], replicas, true).unwrap()[0]
    };
    near(run(false, 1.0).out_of_order, 0.0);
    near(run(true, 8.0).out_of_order, 0.0);
    assert!(run(false, 8.0).out_of_order > 0.0);
}
#[test]
fn an_outage_retains_backlog_and_records_its_age() {
    let mut s = LogState::new(&part(serde_json::json!({})), &[class()], 9).unwrap();
    s.append(0, 0.0, 100.0).unwrap();
    let e = s.tick(0.0, 2.0, &[1000.0], 1.0, false).unwrap()[0];
    near(e.completed, 0.0);
    near(e.pending, 100.0);
    near(e.oldest_age_s, 2.0);
    let e = s.tick(2.0, 1.0, &[50.0], 1.0, true).unwrap()[0];
    near(e.pending, 50.0);
    near(e.oldest_age_s, 2.0);
    near(
        s.tick(3.0, 1.0, &[50.0], 1.0, true).unwrap()[0].pending,
        0.0,
    );
}
#[test]
fn constant_three_day_history_has_exact_bytes_and_a_fixed_minimum() {
    let mut c = class();
    c.retention = Some(
        serde_json::from_value(
            serde_json::json!({"totalSeconds":259200,"rawSeconds":259200,"aggregateSeconds":1}),
        )
        .unwrap(),
    );
    let mut s = LogState::new(
        &part(serde_json::json!({"retentionHours":72})),
        &[c.clone()],
        9,
    )
    .unwrap();
    assert!(s.retention_valid());
    for hour in 0..120 {
        let now = hour as f64 * 3600.0;
        s.append(0, now, 36000.0).unwrap();
        s.tick(now, 3600.0, &[10.0], 1.0, true).unwrap();
    }
    near(s.stored_bytes(), 259200.0 * 10.0 * 512.0);
    near(s.max_time_error_s(), 0.0);
    near(s.retention_error_bytes(), 0.0);
    assert!(
        !LogState::new(&part(serde_json::json!({"retentionHours":24})), &[c], 9)
            .unwrap()
            .retention_valid()
    );
}
#[test]
fn expired_unconsumed_history_and_unavailable_replay_are_counted() {
    let mut s = LogState::new(
        &part(serde_json::json!({"retentionHours":1.0/3600.0,"initialEntries":100})),
        &[class()],
        9,
    )
    .unwrap();
    let e = s.tick(0.0, 2.0, &[0.0], 1.0, false).unwrap()[0];
    near(e.lost, 100.0);
    near(e.pending, 0.0);
    assert!(!s.request_replay(0, 0, 0.0).unwrap());
    near(
        s.tick(2.0, 1.0, &[100.0], 1.0, true).unwrap()[0].lost,
        100.0,
    );
    near(s.tick(3.0, 1.0, &[100.0], 1.0, true).unwrap()[0].lost, 0.0);
}
#[test]
fn mixed_history_conserves_counts_and_never_expires_early() {
    let mut s = LogState::new(
        &part(serde_json::json!({"retentionHours":100.0/3600.0})),
        &[class()],
        9,
    )
    .unwrap();
    let mut total = 0.0;
    let mut lost = 0.0;
    let mut oracle = vec![];
    let mut has_bound = false;
    for i in 0_usize..400 {
        let count = if i % 2 == 0 { 1.0 } else { 100.0 };
        total += count;
        oracle.push(count);
        s.append(0, i as f64, count).unwrap();
        let e = s.tick(i as f64, 1.0, &[0.0], 1.0, false).unwrap()[0];
        lost += e.lost;
        let exact: f64 = oracle.iter().skip((i + 1).saturating_sub(100)).sum();
        assert!(e.stored_bytes + 1e-6 >= exact * 512.0);
        assert!(e.stored_bytes - exact * 512.0 <= s.retention_error_bytes() + 1e-6);
        near(total, e.pending + lost);
        has_bound |= s.max_time_error_s() > 0.0;
    }
    assert!(has_bound);
}
#[test]
fn invalid_tick_or_append_does_not_change_progress() {
    let mut s = LogState::new(&part(serde_json::json!({})), &[class()], 1).unwrap();
    assert!(s.append(0, 0.0, f64::NAN).is_err());
    assert!(s.append(1, 0.0, 1.0).is_err());
    s.append(0, 0.0, 10.0).unwrap();
    assert!(s.tick(1.0, 1.0, &[1.0], 1.0, true).is_err());
    near(s.source_position(0).unwrap(), 10.0);
    near(s.group_position(0, 0).unwrap(), 0.0);
    s.tick(0.0, 1.0, &[1.0], 1.0, true).unwrap();
    assert!(s.append(0, 0.0, 1.0).is_err());
    assert!(s.request_replay(0, 0, 100.0).is_err());
}

#[test]
fn concentrated_keys_raise_unkeyed_ordering_risk() {
    let run = |zipf| {
        let mut c = class();
        c.keys.as_mut().unwrap().zipf = zipf;
        let mut s = LogState::new(
            &part(serde_json::json!({"partitions":8,"partitionByKey":false})),
            &[c],
            2,
        )
        .unwrap();
        s.append(0, 0.0, 1000.0).unwrap();
        s.tick(0.0, 1.0, &[1000.0], 8.0, true).unwrap()[0].out_of_order
    };
    assert!(run(2.0) > run(0.0));
}

use proptest::prelude::*;
proptest! {
 #![proptest_config(ProptestConfig::with_cases(32))]
 #[test]
 fn group_delivery_and_retention_conserve_every_admitted_event(rates in prop::collection::vec(0_u16..1000,65..260)) {
  let mut s=LogState::new(&part(serde_json::json!({"consumerGroups":2,"retentionHours":20.0/3600.0})),&[class()],19).unwrap();
  let mut source=0.0;let mut completed=0.0;let mut lost=0.0;
  for (i,rate) in rates.iter().enumerate() {
   source+=*rate as f64;s.append(0,i as f64,*rate as f64).unwrap();
   let e=s.tick(i as f64,1.0,&[50.0,200.0],1.0,i%7!=0).unwrap()[0];
   completed+=e.completed;lost+=e.lost;
   prop_assert!((source*2.0-completed-lost-e.pending).abs()<1e-6);
   let exact:f64=rates[..=i].iter().skip((i+1).saturating_sub(20)).map(|v|*v as f64*512.0).sum();
   prop_assert!(e.stored_bytes+1e-6>=exact);
   prop_assert!(e.stored_bytes-exact<=s.retention_error_bytes()+1e-6);
  }
 }
}
