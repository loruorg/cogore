use cogore_content::{
    BoardSnapshot, Event, LevelSpec, LevelType, Metric, Target, TimeSpec, Traffic,
};
use cogore_sim::{
    PulseDirection, PulseKind, PulseOutcome, SimInput, SimOptions, Simulator, VisualStream,
};
use serde::Deserialize;
use serde_json::{Value, json};
#[path = "support/hash_version.rs"]
mod hash_version;

#[derive(Deserialize)]
struct Case {
    name: String,
    board: BoardSnapshot,
    traffic: Traffic,
    time: TimeSpec,
    events: Vec<Event>,
}
fn input(name: &str) -> SimInput {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(format!("tests/fixtures/visual/{name}.json"));
    let case: Case = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    assert_eq!(case.name, name);
    let mut level: LevelSpec = serde_json::from_str(include_str!(
        "../../../packages/content/levels/signal/signal-01.json"
    ))
    .unwrap();
    level.level_type = LevelType::Build;
    level.time = case.time;
    level.traffic = case.traffic;
    level.events = case.events;
    level.limits = Default::default();
    level.limits.budget_usd_per_month = None;
    level.targets = vec![Target {
        metric: Metric::ErrorRate,
        class: None,
        min: None,
        max: Some(1.0),
    }];
    if name == "cache-80" {
        level.targets.push(Target {
            metric: Metric::HitRatio,
            class: None,
            min: Some(0.0),
            max: None,
        });
    }
    level.given = case.board.clone();
    SimInput {
        level,
        board: case.board,
        seed: 771,
        options: SimOptions {
            visual: true,
            ..Default::default()
        },
        answer: None,
        checkpoints: vec![],
        lab: None,
        par: None,
    }
}
fn counts(visual: &VisualStream) -> Value {
    let mut kinds = [0; 5];
    let mut outcomes = [0; 4];
    let mut directions = [0; 2];
    let mut flags = [0; 3];
    for pulse in &visual.pulses {
        kinds[pulse.kind as usize] += 1;
        outcomes[pulse.outcome as usize] += 1;
        directions[pulse.dir as usize] += 1;
        for (bit, count) in flags.iter_mut().enumerate() {
            *count += usize::from(pulse.flags & (1 << bit) != 0);
        }
    }
    json!({"kinds":kinds,"outcomes":outcomes,"directions":directions,"flags":flags,"pulses":visual.pulses.len(),"density":visual.densities.len(),"streamHash":blake3::hash(&serde_json::to_vec(visual).unwrap()).to_hex().to_string()})
}

#[test]
fn three_visual_boards_keep_stored_stream_counts_and_physical_hashes() {
    let simulator = Simulator::default();
    let mut actual = serde_json::Map::new();
    for name in ["cache-80", "retry-wave", "async-replica"] {
        let mut input = input(name);
        let shown = simulator.run(&input).unwrap();
        assert!(
            shown.report.limits.iter().all(|limit| limit.pass),
            "{name}: {:?}",
            shown.report.limits
        );
        let visual = shown.visual.as_ref().unwrap();
        assert!(!visual.pulses.is_empty());
        actual.insert(
            name.into(),
            json!({"simHash":blake3::Hash::from_bytes(hash_version::physical_hash_at_recorded_version(&input, &shown)).to_hex().to_string(),"visual":counts(visual)}),
        );
        input.options.visual = false;
        let plain = simulator.run(&input).unwrap();
        assert_eq!(shown.hash, plain.hash, "{name}");
        assert_eq!(shown.report, plain.report, "{name}");
        input.options.visual = true;
        input.options.visual_budget.per_connection_per_second = 8;
        input.options.visual_budget.global_per_second = 100;
        assert_eq!(shown.hash, simulator.run(&input).unwrap().hash, "{name}");
    }
    let actual = Value::Object(actual);
    let path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/visual/goldens.json");
    if std::env::var_os("COGORE_UPDATE_VISUAL_GOLDENS").is_some() {
        std::fs::write(
            path,
            format!("{}\n", serde_json::to_string_pretty(&actual).unwrap()),
        )
        .unwrap();
    } else {
        let expected: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
        assert_eq!(actual, expected);
    }
}

#[test]
fn cache_turns_match_real_hits_and_only_misses_use_the_store_path() {
    let output = Simulator::default().run(&input("cache-80")).unwrap();
    let measured = output
        .report
        .targets
        .iter()
        .find(|target| target.metric == Metric::HitRatio)
        .unwrap()
        .measured;
    assert!((measured - 0.8).abs() < 0.01, "hit ratio {measured}");
    let cache_link = output
        .timeline
        .connection_ids
        .iter()
        .position(|id| id == "read")
        .unwrap() as u16;
    let store_link = output
        .timeline
        .connection_ids
        .iter()
        .position(|id| id == "miss")
        .unwrap() as u16;
    let visual = output.visual.unwrap();
    let requests: Vec<_> = visual
        .pulses
        .iter()
        .filter(|pulse| pulse.connection == cache_link && pulse.dir == PulseDirection::Request)
        .collect();
    let hits = requests.iter().filter(|pulse| pulse.flags & 1 != 0).count();
    assert!((hits as f64 / requests.len() as f64 - measured).abs() < 0.08);
    for pulse in &visual.pulses {
        assert_eq!(pulse.kind, PulseKind::Read);
        if pulse.flags & 1 != 0 {
            assert_eq!(pulse.turn, 255);
            assert_eq!(pulse.connection, cache_link);
        }
        if pulse.connection == store_link {
            assert_eq!(pulse.flags & 1, 0);
        }
    }
}

#[test]
fn retry_waves_use_actual_backoff_and_jitter_ticks() {
    let simulator = Simulator::default();
    let mut input = input("retry-wave");
    let aligned = simulator.run(&input).unwrap().visual.unwrap();
    let returns: Vec<_> = aligned
        .pulses
        .iter()
        .filter(|pulse| pulse.outcome == PulseOutcome::Retry)
        .collect();
    assert!(!returns.is_empty());
    for pulse in returns {
        assert_eq!(pulse.dir, PulseDirection::Response);
        assert_eq!(pulse.turn, 255);
        assert_eq!(pulse.relaunch_at, Some(0.5));
    }
    let relaunches: Vec<_> = aligned
        .pulses
        .iter()
        .filter(|pulse| pulse.flags & 4 != 0)
        .collect();
    assert!(!relaunches.is_empty());
    assert!(relaunches.iter().all(|pulse| pulse.t0 == 0.5));
    assert!(
        aligned
            .pulses
            .iter()
            .any(|pulse| pulse.outcome == PulseOutcome::Error)
    );
    input.board.connections[0].jitter = 0.8;
    input.level.given = input.board.clone();
    let jittered = simulator.run(&input).unwrap().visual.unwrap();
    let mut times: Vec<_> = jittered
        .pulses
        .iter()
        .filter(|pulse| pulse.flags & 4 != 0)
        .map(|pulse| pulse.t0)
        .collect();
    times.sort_by(f64::total_cmp);
    times.dedup();
    assert!(times.len() >= 3, "{times:?}");
}

#[test]
fn replica_copies_use_only_the_real_path_and_carry_measured_lag() {
    let mut input = input("async-replica");
    let output = Simulator::default().run(&input).unwrap();
    let copy = output
        .timeline
        .connection_ids
        .iter()
        .position(|id| id == "copy")
        .unwrap() as u16;
    let visual = output.visual.unwrap();
    let copies: Vec<_> = visual
        .pulses
        .iter()
        .filter(|pulse| pulse.flags & 2 != 0)
        .collect();
    assert!(!copies.is_empty());
    for pulse in copies {
        assert_eq!(pulse.connection, copy);
        assert_eq!(pulse.kind, PulseKind::Write);
        let lag = pulse.replica_lag_ms.unwrap();
        assert!(lag > 0.0);
        assert!(
            pulse.t0 + 1e-9 >= f64::from(pulse.tick) * input.level.time.tick_seconds + lag / 1000.0
        );
    }
    let mut no_replication = input.clone();
    no_replication
        .board
        .parts
        .iter_mut()
        .find(|part| part.id == "primary")
        .unwrap()
        .props
        .insert(
            "replication".into(),
            cogore_content::PropertyValue::Text("none".into()),
        );
    no_replication.level.given = no_replication.board.clone();
    let ordinary = Simulator::default()
        .run(&no_replication)
        .unwrap()
        .visual
        .unwrap();
    assert!(ordinary.pulses.iter().all(|pulse| pulse.flags & 2 == 0));
    input.board.connections.retain(|link| link.id != "copy");
    input.board.parts.retain(|part| part.id != "replica");
    input.level.given = input.board.clone();
    let grouped = Simulator::default().run(&input).unwrap().visual.unwrap();
    assert!(grouped.pulses.iter().all(|pulse| pulse.flags & 2 == 0));
}

#[test]
fn display_options_do_not_change_lab_or_invalid_input_hashes() {
    let mut input = input("cache-80");
    input.level.lab = Some(serde_json::from_value(json!({
        "kind":"tx", "isolation":"serializable", "rows":{"balance":100},
        "transactions":[{"id":"a","operations":[{"kind":"add","row":"balance","value":-10},{"kind":"commit"}]},{"id":"b","operations":[{"kind":"add","row":"balance","value":20},{"kind":"commit"}]}],
        "schedule":[]
    })).unwrap());
    input.level.targets = vec![Target {
        metric: Metric::LostWrites,
        class: None,
        min: None,
        max: Some(0.0),
    }];
    let simulator = Simulator::default();
    input.options.visual = false;
    let original = simulator.run(&input).unwrap();
    input.options.visual = true;
    input.options.visual_budget.global_per_second = 1;
    input.options.visual_budget.per_connection_per_second = 1;
    let shown = simulator.run(&input).unwrap();
    assert_eq!(shown.report, original.report);
    assert_eq!(shown.hash, original.hash);

    input.level.lab = None;
    input.level.time.tick_seconds = 0.0;
    input.options = SimOptions::default();
    let invalid = cogore_sim::run(&input);
    assert!(!invalid.report.pass);
    // This is the exact pre-normalization fallback hash for default display options.
    let old = blake3::hash(&serde_json::to_vec(&(&input, &invalid.report)).unwrap());
    assert_eq!(invalid.hash, *old.as_bytes());
    input.options.visual = true;
    input.options.visual_budget.global_per_second = 10;
    let changed = cogore_sim::run(&input);
    assert_eq!(changed.report, invalid.report);
    assert_eq!(changed.hash, invalid.hash);
}

#[test]
fn densities_measure_each_class_and_both_read_write_rates_without_marks() {
    let mut input = input("retry-wave");
    input.level.events.clear();
    for class in &mut input.level.traffic.classes {
        class.rate = serde_json::from_value(json!({"base":100,"curve":"flat"})).unwrap();
        class.read_ratio = 0.25;
    }
    input.options.visual_budget.global_per_second = 0;
    input.options.visual_budget.per_connection_per_second = 0;
    let mut engine = Simulator::default().engine(&input).unwrap();
    engine.step(1).unwrap();
    let frame = engine.visual_frame();
    assert!(frame.pulses.is_empty());
    assert_eq!(frame.densities.len(), 18);
    for link in 0..3 {
        let rates: Vec<_> = frame
            .densities
            .iter()
            .filter(|d| d.connection == link)
            .collect();
        assert_eq!(rates.len(), 6);
        assert!((rates.iter().map(|d| d.rate).sum::<f64>() - 100.0).abs() < 1e-9);
        let active: Vec<_> = rates.iter().filter(|d| d.rate > 0.0).collect();
        assert_eq!(active.len(), 2);
        assert_eq!((active[0].kind, active[0].rate), (PulseKind::Read, 25.0));
        assert_eq!((active[1].kind, active[1].rate), (PulseKind::Write, 75.0));
        assert!(
            rates
                .iter()
                .all(|d| d.dir == PulseDirection::Request && d.flags == 0)
        );
    }
    let rates = frame.densities.iter().map(|d| d.rate).collect::<Vec<_>>();
    input.options.visual_budget = Default::default();
    let mut sampled = Simulator::default().engine(&input).unwrap();
    sampled.step(1).unwrap();
    assert_eq!(
        rates,
        sampled
            .visual_frame()
            .densities
            .iter()
            .map(|d| d.rate)
            .collect::<Vec<_>>()
    );
}

#[test]
fn retry_density_counts_actual_attempts_once_and_keeps_idle_zeros() {
    let input = input("retry-wave");
    let mut engine = Simulator::default().engine(&input).unwrap();
    let mut attempts = [0.0; 3];
    for tick in 0..50 {
        engine.step(1).unwrap();
        assert_eq!(engine.visual_frame().densities.len(), 18);
        for d in &engine.visual_frame().densities {
            attempts[d.class as usize] += d.rate * 0.1;
            if tick > 5 {
                assert_eq!(d.rate, 0.0);
            }
        }
    }
    assert_eq!(attempts, [2000.0; 3]);
}

#[test]
fn token_kind_keeps_attempt_units_and_exact_scrub_rates() {
    let mut input = input("retry-wave");
    for class in &mut input.level.traffic.classes {
        class.output_tokens = 100;
    }
    let mut engine = Simulator::default().engine(&input).unwrap();
    engine.step(1).unwrap();
    let initial = engine.visual_frame().densities.clone();
    assert_eq!(initial.len(), 9);
    assert!(initial.iter().all(|d| d.kind == PulseKind::Token));
    assert_eq!(initial.iter().map(|d| d.rate).sum::<f64>(), 30_000.0);
    engine.step(10).unwrap();
    let mut rates = vec![];
    let before = engine.output().hash;
    assert_eq!(
        engine.snapshot_with_densities(0, &mut rates).unwrap().tick,
        0
    );
    assert_eq!(rates, initial);
    engine.snapshot_with_densities(10, &mut rates).unwrap();
    assert!(rates.iter().all(|d| d.rate == 0.0));
    assert_eq!(engine.output().hash, before);
}
