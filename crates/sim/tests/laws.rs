use cogore_content::{BoardSnapshot, Event, LevelSpec, PropertyValue};
use cogore_sim::{SimInput, SimOptions, Simulator};
use proptest::prelude::*;

fn input() -> SimInput {
    let mut level: LevelSpec = serde_json::from_str(include_str!(
        "../../../packages/content/levels/signal/signal-01.json"
    ))
    .unwrap();
    let mut board: BoardSnapshot = serde_json::from_str(include_str!(
        "../../../packages/content/levels/signal/signal-01.ref.json"
    ))
    .unwrap();
    level.time.ticks = 120;
    level.limits.max_parts = None;
    level.limits.budget_usd_per_month = None;
    level.limits.hosts = None;
    level.limits.allowed_parts.clear();
    for part in &mut board.parts {
        part.locked = false;
        part.parent = None;
    }
    board.zones.clear();
    level.given = board.clone();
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

fn set(input: &mut SimInput, part: &str, key: &str, value: PropertyValue) {
    input
        .board
        .parts
        .iter_mut()
        .find(|item| item.id == part)
        .unwrap()
        .props
        .insert(key.into(), value.clone());
    input
        .level
        .given
        .parts
        .iter_mut()
        .find(|item| item.id == part)
        .unwrap()
        .props
        .insert(key.into(), value);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(12))]
    #[test]
    fn subcritical_capacity_reduces_tail_latency(rate in 100.0f64..500.0, seed in 1u64..10000) {
        let mut input = input();
        input.level.traffic.classes[0].rate.base = rate;
        input.seed = seed;
        set(&mut input, "api", "vcpu", PropertyValue::Number(0.25));
        let slower = Simulator::default().run(&input).unwrap();
        set(&mut input, "api", "vcpu", PropertyValue::Number(1.0));
        let faster = Simulator::default().run(&input).unwrap();
        prop_assert!(faster.report.p99_ms <= slower.report.p99_ms);
    }
}

#[test]
fn cache_removes_reads_and_keeps_writes() {
    let mut input = input();
    let with_cache = Simulator::default().run(&input).unwrap();
    set(&mut input, "cache", "ttlS", PropertyValue::Number(0.0));
    let without_cache = Simulator::default().run(&input).unwrap();
    let db = with_cache
        .timeline
        .part_ids
        .iter()
        .position(|id| id == "db")
        .unwrap();
    assert!(
        with_cache.timeline.frames[100].parts[db].cpu
            < without_cache.timeline.frames[100].parts[db].cpu / 3
    );
    input.level.traffic.classes[0].read_ratio = 0.0;
    let all_writes_no_cache = Simulator::default().run(&input).unwrap();
    set(&mut input, "cache", "ttlS", PropertyValue::Number(3600.0));
    let all_writes_cache = Simulator::default().run(&input).unwrap();
    assert_eq!(
        all_writes_no_cache.report.p99_ms,
        all_writes_cache.report.p99_ms
    );
}

#[test]
fn async_replication_loses_pending_writes_and_sync_keeps_them() {
    let mut input = input();
    set(&mut input, "db", "replicas", PropertyValue::Number(2.0));
    input.level.events.push(Event::Fail {
        at: 5.0,
        part: Some("db".into()),
        zone: None,
        duration: Some(0.1),
    });
    let asynchronous = Simulator::default().run(&input).unwrap();
    set(
        &mut input,
        "db",
        "replication",
        PropertyValue::Text("sync".into()),
    );
    let synchronous = Simulator::default().run(&input).unwrap();
    assert!(asynchronous.report.correctness.lost_writes > 0.0);
    assert_eq!(synchronous.report.correctness.lost_writes, 0.0);
}
