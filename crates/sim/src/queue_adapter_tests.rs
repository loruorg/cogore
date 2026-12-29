use super::*;
use crate::replay_codec::StateBuffer;
use cogore_content::{BoardCheckpoint, PropertyValue};

#[cfg(not(target_arch = "wasm32"))]
#[path = "../tests/support/state_candidate.rs"]
mod state_candidate;
#[cfg(not(target_arch = "wasm32"))]
#[path = "../tests/support/state_capture.rs"]
mod state_capture;

#[cfg(not(target_arch = "wasm32"))]
#[test]
fn durable_capture_resume_keeps_exact_current_and_future_state() {
    use state_capture::{Archive, Binding, MAX_STATE_BYTES, sha256};
    let path = std::env::temp_dir().join(format!(
        "cogore-engine-capture-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    struct Cleanup(std::path::PathBuf);
    impl Drop for Cleanup {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    let _cleanup = Cleanup(path.clone());
    let mut input = fixture("queue-17");
    input.level.time.ticks = 120;
    input.options.stop_on_fail = true;
    let bytes = serde_json::to_vec(&input).unwrap();
    let run = *blake3::hash(&bytes).as_bytes();
    let binding = Binding {
        format_version: 1,
        codec_version: if cfg!(feature = "replay-compact") {
            2
        } else {
            1
        },
        run,
        input_sha256: sha256(&bytes),
        prices_sha256: sha256(b"small fixture prices"),
        binary_sha256: state_capture::file_sha256(&std::env::current_exe().unwrap()).unwrap(),
        sources: std::collections::BTreeMap::from([(
            "small-fixture".into(),
            sha256(b"same build"),
        )]),
        features: vec!["small exact fixture".into()],
        horizon_ticks: 120,
        interval_ticks: 30,
        extra_ticks: vec![75],
    };
    let sim = Simulator::default();
    let mut control = sim.summary_engine(&input).unwrap();
    control.queue_work.enabled = false;
    let archive = Archive::create(&path, binding.clone()).unwrap();
    let mut old_state = StateBuffer::new(MAX_STATE_BYTES).unwrap();
    for next in 0..=75 {
        if next > 0 {
            control.step(1).unwrap();
        }
        assert_eq!(control.tick(), next);
        if binding.due(next) {
            control.save_replay_state(run, &mut old_state).unwrap();
            archive
                .save(
                    next,
                    old_state.bytes(),
                    &serde_json::to_vec(control.frame()).unwrap(),
                )
                .unwrap();
        }
    }
    drop(archive);
    let archive = Archive::open(&path, &binding).unwrap();
    let saved = archive.latest().unwrap().unwrap();
    assert_eq!(saved.next_tick, 75);
    let plan = sim.summary_engine(&input).unwrap().into_replay_plan();
    let mut resumed = plan
        .restore_state(run, &saved.state, MAX_STATE_BYTES)
        .unwrap();
    resumed.queue_work.enabled = false;
    let mut new_state = StateBuffer::new(MAX_STATE_BYTES).unwrap();
    resumed.save_replay_state(run, &mut new_state).unwrap();
    assert_eq!(new_state.bytes(), saved.state);
    assert_eq!(serde_json::to_vec(resumed.frame()).unwrap(), saved.frame);
    for next in 76..=120 {
        assert_eq!(
            control.step(1).map_err(|error| error.to_string()),
            resumed.step(1).map_err(|error| error.to_string())
        );
        assert_eq!(control.tick(), next);
        control.save_replay_state(run, &mut old_state).unwrap();
        resumed.save_replay_state(run, &mut new_state).unwrap();
        assert_eq!(old_state.bytes(), new_state.bytes(), "next tick {next}");
        assert_eq!(control.frame(), resumed.frame());
        if binding.due(next) {
            archive
                .save(
                    next,
                    new_state.bytes(),
                    &serde_json::to_vec(resumed.frame()).unwrap(),
                )
                .unwrap();
        }
    }
    assert_eq!(control.summary(), resumed.summary());
    assert_eq!(archive.latest().unwrap().unwrap().next_tick, 120);
}

fn fixture(name: &str) -> SimInput {
    let mut root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../packages/content/levels/queue");
    // Retired levels (A.19) keep a frozen copy with the CLI fixtures.
    if !root.join(format!("{name}.json")).exists() {
        root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../cli/tests/fixtures/retired-levels/levels/queue");
    }
    let level: LevelSpec =
        serde_json::from_slice(&std::fs::read(root.join(format!("{name}.json"))).unwrap()).unwrap();
    let board =
        serde_json::from_slice(&std::fs::read(root.join(format!("{name}.ref.json"))).unwrap())
            .unwrap();
    SimInput {
        seed: level.seed,
        level,
        board,
        options: Default::default(),
        answer: None,
        checkpoints: vec![],
        lab: None,
        par: None,
    }
}

fn compare(input: &SimInput, ticks: u32, poison_scratch: bool) {
    let sim = Simulator::default();
    let mut before = sim.summary_engine(input).unwrap();
    let mut after = sim.summary_engine(input).unwrap();
    before.queue_work.enabled = false;
    let mut left = StateBuffer::new(8_000_000).unwrap();
    let mut right = StateBuffer::new(8_000_000).unwrap();
    for tick in 0..ticks {
        if poison_scratch {
            // A state restore need not retain scratch; every later read must
            // follow a write in this broker call, even after a checkpoint.
            after.queue_work.cpu.fill(f64::NAN);
            after.queue_work.bytes.fill(f64::NAN);
            after.queue_work.bandwidth.fill(f64::NAN);
        }
        let old = before.step(1).map_err(|e| e.to_string());
        let new = after.step(1).map_err(|e| e.to_string());
        assert_eq!(old, new, "{} tick {tick}", input.level.id);
        before.save_replay_state([37; 32], &mut left).unwrap();
        after.save_replay_state([37; 32], &mut right).unwrap();
        assert_eq!(
            left.bytes(),
            right.bytes(),
            "{} state tick {tick}",
            input.level.id
        );
        assert_eq!(
            before.frame(),
            after.frame(),
            "{} frame tick {tick}",
            input.level.id
        );
        if tick % 17 == 0 && new.is_ok() {
            after
                .restore_replay_state([37; 32], right.bytes(), right.capacity())
                .unwrap();
        }
        if new.is_err() {
            break;
        }
    }
    assert_eq!(before.output(), after.output());
}

#[test]
fn cached_work_keeps_exact_queue_named_priority_and_log_states() {
    for name in [
        "queue-01", "queue-08", "queue-12", "queue-15", "queue-17", "queue-19", "queue-20",
    ] {
        let mut input = fixture(name);
        if input.level.traffic.classes.len() == 1 {
            let mut second = input.level.traffic.classes[0].clone();
            second.id = "cache-test".into();
            second.req_bytes = 4096;
            second.resp_bytes = 8192;
            second.read_ratio = 0.25;
            input.level.traffic.classes.push(second);
        }
        compare(&input, 100, true);
    }
}

#[test]
fn each_broker_call_rebuilds_work_after_faults_and_checkpoint_replacement() {
    let mut input = fixture("queue-17");
    input.level.traffic.classes[1].req_bytes = 8192;
    input.level.traffic.classes[1].resp_bytes = 512;
    let worker = input
        .board
        .parts
        .iter()
        .find(|part| part.part_type == "svc.worker")
        .unwrap()
        .id
        .clone();
    let edge = input.board.connections.last().unwrap().id.clone();
    input.level.given = input.board.clone();
    input.level.events.extend([
        Event::Slow {
            at: 1.0,
            part: worker.clone(),
            factor: 3.0,
            duration: 1.0,
        },
        Event::Fail {
            at: 3.0,
            part: Some(worker),
            zone: None,
            duration: Some(1.0),
        },
        Event::Loss {
            at: 5.0,
            connection: edge.clone(),
            p: 0.1,
            duration: 1.0,
        },
        Event::LinkLatency {
            at: 7.0,
            connection: edge,
            ms: 7.0,
            duration: Some(1.0),
        },
    ]);
    input.level.events.sort_by(|a, b| a.at().total_cmp(&b.at()));
    let mut board = input.board.clone();
    // Recompile both graph and the cache with a new, unused queue owner.
    let mut spare = board
        .parts
        .iter()
        .find(|part| part.part_type.starts_with("queue."))
        .unwrap()
        .clone();
    spare.id = "unused-spare".into();
    spare.locked = false;
    board.parts.push(spare);
    input.level.level_type = LevelType::Survive;
    input.level.survive = Some(cogore_content::SurviveSpec {
        required_slo_fraction: 0.95,
        waves: vec![cogore_content::Wave {
            at: 0.0,
            duration: 120.0,
            rate_factor: 1.0,
            budget_grant: 0.0,
            build_seconds: 10.0,
            events: vec![],
        }],
    });
    input.checkpoints.push(BoardCheckpoint { tick: 50, board });
    compare(&input, 100, true);
}

#[test]
fn single_class_and_non_queue_graphs_have_no_work_cache_payload() {
    let sim = Simulator::default();
    let input = fixture("queue-01");
    let engine = sim.summary_engine(&input).unwrap();
    assert!(engine.queue_work.cpu.is_empty());
    assert!(engine.queue_work.bytes.is_empty());
    assert!(engine.queue_work.bandwidth.is_empty());
    let cache = WorkCache::new(500, 1500, true);
    assert_eq!(
        (cache.cpu.capacity() + cache.bytes.capacity() + cache.bandwidth.capacity())
            * size_of::<f64>(),
        28_000
    );
    let empty = WorkCache::new(500, 1500, false);
    assert_eq!(
        empty.cpu.capacity() + empty.bytes.capacity() + empty.bandwidth.capacity(),
        0
    );
}

#[test]
fn saturated_cpu_and_nic_keep_exact_path_work() {
    let mut input = fixture("queue-17");
    // Different CPU and NIC ceilings are fixed measured facts in both boards.
    for part in &mut input.board.parts {
        if part.part_type == "svc.worker" {
            part.props
                .insert("vcpu".into(), PropertyValue::Number(0.25));
            part.props
                .insert("nicMbps".into(), PropertyValue::Number(1.0));
        }
    }
    input.level.given = input.board.clone();
    compare(&input, 80, true);
}

#[test]
fn a_full_flight_pool_keeps_the_exact_partial_error_state() {
    let input = fixture("queue-17");
    let sim = Simulator::default();
    let mut before = sim.summary_engine(&input).unwrap();
    let mut after = sim.summary_engine(&input).unwrap();
    before.queue_work.enabled = false;
    for engine in [&mut before, &mut after] {
        let count = engine.parts.iter().map(|part| part.queues.len()).sum();
        let pool = crate::queue_state::RangePool::with_flight_capacity(count, 1).unwrap();
        for part in &mut engine.parts {
            for queue in &mut part.queues {
                *queue = queue.clone_into(&pool).unwrap();
            }
        }
    }
    let mut left = StateBuffer::new(1_000_000).unwrap();
    let mut right = StateBuffer::new(1_000_000).unwrap();
    let mut failed = false;
    for _ in 0..20 {
        let old = before.step(1).map_err(|e| e.to_string());
        let new = after.step(1).map_err(|e| e.to_string());
        assert_eq!(old, new);
        before.save_replay_state([37; 32], &mut left).unwrap();
        after.save_replay_state([37; 32], &mut right).unwrap();
        assert_eq!(left.bytes(), right.bytes());
        assert_eq!(before.frame(), after.frame());
        if let Err(error) = new {
            assert!(
                error.contains("Queue flight memory reserve is full"),
                "{error}"
            );
            failed = true;
            break;
        }
    }
    assert!(
        failed,
        "The fixture must reach the explicit flight capacity error"
    );
}

#[test]
#[ignore = "bounded local diagnostic; requires the unchanged full input and a quiet slot"]
fn paired_full_input_window_keeps_exact_state_and_measures_path_work() {
    use sha2::{Digest, Sha256};
    use std::time::Instant;
    let path = std::env::var("COGORE_QUEUE_CACHE_INPUT").expect("fixed input path");
    let bytes = std::fs::read(path).unwrap();
    assert_eq!(
        Sha256::digest(&bytes)
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>(),
        "69a1443dbe6b7cf70dcb85b4284a2f9d6160108adfe195917db949a4bdc9f939"
    );
    let input: SimInput = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(
        (
            input.board.parts.len(),
            input.board.connections.len(),
            input.level.traffic.classes.len(),
            input.level.time.ticks
        ),
        (500, 1500, 4, 5000)
    );
    let sim = Simulator::default();
    let mut engine = sim.summary_engine(&input).unwrap();
    for _ in 0..500 {
        engine.step(1).unwrap();
    }
    let mut start = StateBuffer::new(8_000_000).unwrap();
    let mut actual = StateBuffer::new(8_000_000).unwrap();
    engine.save_replay_state([58; 32], &mut start).unwrap();
    let mut old_times = Vec::new();
    let mut new_times = Vec::new();
    let mut expected = None;
    let mut frame = None;
    // Eight alternating pairs: exactly 16 windows, each at most 49 ticks.
    for round in 0..8 {
        for enabled in if round % 2 == 0 {
            [false, true]
        } else {
            [true, false]
        } {
            engine
                .restore_replay_state([58; 32], start.bytes(), start.capacity())
                .unwrap();
            engine.queue_work.enabled = enabled;
            let began = Instant::now();
            for _ in 0..49 {
                engine.step(1).unwrap();
            }
            let elapsed = began.elapsed().as_secs_f64();
            engine.save_replay_state([58; 32], &mut actual).unwrap();
            if let Some(prior) = &expected {
                assert_eq!(prior, actual.bytes());
                assert_eq!(frame.as_ref(), Some(engine.frame()));
            } else {
                expected = Some(actual.bytes().to_vec());
                frame = Some(engine.frame().clone());
            }
            if enabled {
                new_times.push(elapsed);
            } else {
                old_times.push(elapsed);
            }
        }
    }
    engine
        .restore_replay_state([58; 32], start.bytes(), start.capacity())
        .unwrap();
    engine.save_replay_state([58; 32], &mut actual).unwrap();
    assert_eq!(start.bytes(), actual.bytes());
    eprintln!(
        "{}",
        serde_json::json!({"scope":"bounded next-tick-500 native diagnostic; not late-state or full timing", "firstNextTick":500,"steps":49,"pairs":8,"oldSeconds":old_times,"newSeconds":new_times,"stateBytes":expected.as_ref().unwrap().len(),"stateBlake3":blake3::hash(expected.as_ref().unwrap()).to_hex().as_str(),"exactState":true,"exactFrame":true,"restoredStart":true})
    );
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
#[ignore = "metadata preparation only; requires a fresh local frozen run directory"]
fn prepare_frozen_capture_binding() {
    use state_capture::{Binding, file_sha256, sha256};
    use std::io::Write;
    let root = std::path::PathBuf::from(std::env::var("COGORE_QUEUE_CAPTURE_ROOT").unwrap());
    let bytes = std::fs::read(root.join("input.json")).unwrap();
    let mut features = vec!["replay-state".to_owned()];
    if cfg!(feature = "labs") {
        features.push("labs".into());
    }
    if cfg!(feature = "replay-compact") {
        features.push("replay-compact".into());
    }
    features.sort();
    let binding = Binding {
        format_version: 1,
        codec_version: if cfg!(feature = "replay-compact") {
            2
        } else {
            1
        },
        run: *blake3::hash(&bytes).as_bytes(),
        input_sha256: sha256(&bytes),
        prices_sha256: file_sha256(&root.join("prices.json")).unwrap(),
        binary_sha256: file_sha256(&std::env::current_exe().unwrap()).unwrap(),
        sources: serde_json::from_slice(&std::fs::read(root.join("sources.json")).unwrap())
            .unwrap(),
        features,
        horizon_ticks: 5000,
        interval_ticks: 250,
        extra_ticks: vec![4951],
    };
    binding
        .verify_process(&bytes, &root.join("prices.json"))
        .unwrap();
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(root.join("binding.json"))
        .unwrap();
    file.write_all(&serde_json::to_vec(&binding).unwrap())
        .unwrap();
    file.sync_all().unwrap();
}

#[cfg(not(target_arch = "wasm32"))]
fn frozen_capture_input() -> (SimInput, state_capture::Binding, std::path::PathBuf) {
    let directory = std::path::PathBuf::from(
        std::env::var("COGORE_QUEUE_CAPTURE_ROOT").expect("frozen local run directory"),
    );
    let bytes = std::fs::read(directory.join("input.json")).unwrap();
    let binding: state_capture::Binding =
        serde_json::from_slice(&std::fs::read(directory.join("binding.json")).unwrap()).unwrap();
    binding
        .verify_process(&bytes, &directory.join("prices.json"))
        .unwrap();
    assert_eq!(
        binding.input_sha256,
        "69a1443dbe6b7cf70dcb85b4284a2f9d6160108adfe195917db949a4bdc9f939"
    );
    assert_eq!(
        binding.prices_sha256,
        "fa218fd9333d99970ca84fbd84c99042d81c6516a4e5ace05b6befeefb3f3509"
    );
    assert_eq!((binding.horizon_ticks, binding.interval_ticks), (5000, 250));
    assert_eq!(binding.extra_ticks, [4951]);
    let input: SimInput = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(
        (
            input.board.parts.len(),
            input.board.connections.len(),
            input.level.traffic.classes.len(),
            input.level.time.ticks
        ),
        (500, 1500, 4, 5000)
    );
    (input, binding, directory)
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
#[ignore = "fixed resumable full-input control capture; requires an approved 600-second slot"]
fn capture_full_input_late_control_state() {
    use state_capture::{Archive, MAX_STATE_BYTES};
    let (input, binding, directory) = frozen_capture_input();
    let mode = std::env::var("COGORE_QUEUE_CAPTURE_MODE").expect("explicit new or resume mode");
    let archive = match mode.as_str() {
        "new" => Archive::create(&directory.join("history"), binding.clone()).unwrap(),
        "resume" => Archive::open(&directory.join("history"), &binding).unwrap(),
        _ => panic!("Capture mode must be new or resume"),
    };
    let plan = Simulator::default()
        .summary_engine(&input)
        .unwrap()
        .into_replay_plan();
    let mut state = StateBuffer::new(MAX_STATE_BYTES).unwrap();
    let mut engine = if mode == "resume" {
        let saved = archive
            .latest()
            .unwrap()
            .expect("at least one committed checkpoint");
        let engine = plan
            .restore_state(binding.run, &saved.state, MAX_STATE_BYTES)
            .unwrap();
        engine.save_replay_state(binding.run, &mut state).unwrap();
        assert_eq!(state.bytes(), saved.state);
        assert_eq!(serde_json::to_vec(engine.frame()).unwrap(), saved.frame);
        assert_eq!(engine.tick(), saved.next_tick);
        eprintln!(
            "{}",
            serde_json::json!({"phase":"capture-resumed", "nextTick":saved.next_tick,
            "exactState":true, "exactFrame":true})
        );
        engine
    } else {
        Simulator::default().summary_engine(&input).unwrap()
    };
    engine.queue_work.enabled = false;
    if mode == "new" {
        engine.save_replay_state(binding.run, &mut state).unwrap();
        archive
            .save(
                0,
                state.bytes(),
                &serde_json::to_vec(engine.frame()).unwrap(),
            )
            .unwrap();
    }
    for next in engine.tick() + 1..=binding.horizon_ticks {
        engine.step(1).unwrap();
        assert_eq!(engine.tick(), next);
        if binding.due(next) {
            engine.save_replay_state(binding.run, &mut state).unwrap();
            archive
                .save(
                    next,
                    state.bytes(),
                    &serde_json::to_vec(engine.frame()).unwrap(),
                )
                .unwrap();
            eprintln!(
                "{}",
                serde_json::json!({"phase":"capture-committed", "nextTick":next,
                "completedFrame":next-1, "stateBytes":state.bytes().len(),
                "stateSha256":state_capture::sha256(state.bytes()), "pool":engine.queue_flight_storage()})
            );
        }
    }
    eprintln!(
        "{}",
        serde_json::json!({"phase":"capture-complete", "nextTick":engine.tick(),
        "summary":engine.summary(), "stateBytes":state.bytes().len(),
        "pool":engine.queue_flight_storage()})
    );
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
#[ignore = "stored late-state old/new diagnostic; requires an approved 180-second slot"]
fn paired_late_input_window_keeps_the_full_control_state() {
    use std::time::Instant;
    let (input, binding, directory) = frozen_capture_input();
    let archive = state_capture::Archive::open(&directory.join("history"), &binding).unwrap();
    let run = binding.run;
    let start = archive.load(4951).unwrap();
    let expected = archive.load(5000).unwrap();
    let mut engine = Simulator::default().summary_engine(&input).unwrap();
    let mut actual = StateBuffer::new(8_000_000).unwrap();
    let mut old_times = Vec::new();
    let mut new_times = Vec::new();
    let mut frame = None;
    for pair in 0..8 {
        for enabled in if pair % 2 == 0 {
            [false, true]
        } else {
            [true, false]
        } {
            engine
                .restore_replay_state(run, &start.state, 8_000_000)
                .unwrap();
            assert_eq!(engine.tick(), 4951);
            engine.queue_work.enabled = enabled;
            let began = Instant::now();
            for _ in 0..49 {
                engine.step(1).unwrap();
            }
            let seconds = began.elapsed().as_secs_f64();
            assert_eq!(engine.tick(), 5000);
            engine.save_replay_state(run, &mut actual).unwrap();
            assert_eq!(actual.bytes(), expected.state);
            assert_eq!(serde_json::to_vec(engine.frame()).unwrap(), expected.frame);
            if let Some(prior) = &frame {
                assert_eq!(prior, engine.frame());
            } else {
                frame = Some(engine.frame().clone());
            }
            if enabled {
                new_times.push(seconds);
            } else {
                old_times.push(seconds);
            }
            eprintln!(
                "{}",
                serde_json::json!({"phase":"late-pair-window", "pair":pair+1,
                "cache":enabled,"seconds":seconds,"nextTick":engine.tick(),"exactControlState":true})
            );
        }
    }
    engine
        .restore_replay_state(run, &start.state, 8_000_000)
        .unwrap();
    engine.save_replay_state(run, &mut actual).unwrap();
    assert_eq!(actual.bytes(), start.state);
    eprintln!(
        "{}",
        serde_json::json!({"scope":"stored final-49-tick native diagnostic; not browser scrub or full-run acceptance","firstNextTick":4951,"finalFrame":4999,"steps":49,"pairs":8,"oldSeconds":old_times,"newSeconds":new_times,"exactControlState":true,"exactFrame":true,"restoredStart":true})
    );
}

#[cfg(not(target_arch = "wasm32"))]
#[test]
#[ignore = "candidate-only saved late-state check; requires the approved 60-second wrapper"]
fn flight_index_candidate_keeps_saved_late_control_bytes() {
    use state_candidate::{Checkpoint, Expected, load, require_exact};
    use state_capture::{MAX_STATE_BYTES, file_sha256, sha256};
    let root = std::path::PathBuf::from(std::env::var("COGORE_QUEUE_CAPTURE_ROOT").unwrap());
    let window = load(
        &root,
        &Expected {
            manifest: "459cba53d6462b5dd6f3f605c237ea29df7095d9a714534c8731a0c47e182137".into(),
            start: Checkpoint {
                tick: 4951,
                metadata: "99bca4a1037fb209380df8d2292576e32fee058a309be2fa1b47da3ad188d1b8".into(),
                state: "b836a1ac6e81086f3692b5b76ff09280061d5512025d799ae47628f255abac3f".into(),
                frame: "c18f7da5a761a158d61c0272211364b65473f24068ffc43de09c95c0d9ea4050".into(),
            },
            end: Checkpoint {
                tick: 5000,
                metadata: "c90e0951b02e33eef511bb788f75652376eb25f5dca1868b16ee7160af144281".into(),
                state: "ae4aea0c9b27569f88badc3cc7f852aee7346db45d8de678a22c4430010c9de5".into(),
                frame: "f1b31022fbb4609eed1622db3fd06c0f004423165915b45e2d15437266a371b3".into(),
            },
        },
    )
    .unwrap();
    assert_eq!(
        window.binding.input_sha256,
        "69a1443dbe6b7cf70dcb85b4284a2f9d6160108adfe195917db949a4bdc9f939"
    );
    assert_eq!(
        window.binding.prices_sha256,
        "fa218fd9333d99970ca84fbd84c99042d81c6516a4e5ace05b6befeefb3f3509"
    );
    let candidate = std::path::PathBuf::from(std::env::var("COGORE_QUEUE_CANDIDATE_ROOT").unwrap());
    let candidate_binary = file_sha256(&std::env::current_exe().unwrap()).unwrap();
    let candidate_sources = file_sha256(&candidate.join("sources.json")).unwrap();
    let manifest: serde_json::Value =
        serde_json::from_slice(&std::fs::read(candidate.join("manifest.json")).unwrap()).unwrap();
    assert_eq!(manifest["files"]["candidate"], candidate_binary);
    assert_eq!(manifest["files"]["sources.json"], candidate_sources);
    let input: SimInput = serde_json::from_slice(&window.input).unwrap();
    assert_eq!(
        (
            input.board.parts.len(),
            input.board.connections.len(),
            input.level.traffic.classes.len(),
            input.level.time.ticks
        ),
        (500, 1500, 4, 5000)
    );
    let run = window.binding.run;
    let mut engine = Simulator::default().summary_engine(&input).unwrap();
    engine
        .restore_replay_state(run, &window.start.state, MAX_STATE_BYTES)
        .unwrap();
    engine.queue_work.enabled = false;
    let mut state = StateBuffer::new(MAX_STATE_BYTES).unwrap();
    engine.save_replay_state(run, &mut state).unwrap();
    require_exact(
        &window.start,
        state.bytes(),
        &serde_json::to_vec(engine.frame()).unwrap(),
    )
    .unwrap();
    assert_eq!(engine.tick(), 4951);
    eprintln!(
        "{}",
        serde_json::json!({"phase":"candidate-start-exact", "nextTick":4951,
        "controlBinarySha256":window.binding.binary_sha256,"candidateBinarySha256":candidate_binary,
        "candidateSourcesSha256":candidate_sources,"inputSha256":window.binding.input_sha256,
        "codecVersion":window.binding.codec_version,"exactState":true,"exactFrame":true})
    );
    // Keep setup, exact state checks, and output encoding outside the step timer.
    let began = std::time::Instant::now();
    for _ in 0..49 {
        engine.step(1).unwrap();
    }
    let step_seconds = began.elapsed().as_secs_f64();
    assert_eq!(engine.tick(), 5000);
    engine.save_replay_state(run, &mut state).unwrap();
    let frame = serde_json::to_vec(engine.frame()).unwrap();
    require_exact(&window.end, state.bytes(), &frame).unwrap();
    eprintln!(
        "{}",
        serde_json::json!({"phase":"candidate-final-exact", "nextTick":5000,"steps":49,
        "stateSha256":sha256(state.bytes()),"frameSha256":sha256(&frame),"exactState":true,"exactFrame":true,
        "pool":engine.queue_flight_storage(),"stepSeconds":step_seconds,
        "scope":"native final-49-step diagnostic; not browser scrub, full-run or memory acceptance"})
    );
}
