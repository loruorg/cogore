#![cfg(feature = "replay-state")]
use cogore_content::{Event, LevelSpec};
use cogore_sim::{Engine, SimInput, SimOptions, Simulator, replay_codec::StateBuffer};
use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
};
use std::{fs, path::Path};
struct Measured;
thread_local! {
    static COUNTING:Cell<bool>=const { Cell::new(false) };
    static ALLOCATIONS:Cell<usize>=const { Cell::new(0) };
}
unsafe impl GlobalAlloc for Measured {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if COUNTING.try_with(Cell::get).unwrap_or(false) {
            ALLOCATIONS.with(|count| count.set(count.get() + 1));
        }
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        unsafe {
            System.dealloc(pointer, layout);
        }
    }
}
#[global_allocator]
static ALLOCATOR: Measured = Measured;

fn fixture(id: &str) -> SimInput {
    let world = id.split('-').next().unwrap();
    let mut root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../packages/content/levels")
        .join(world);
    // Retired levels (A.19) keep a frozen copy with the CLI fixtures.
    if !root.join(format!("{id}.json")).exists() {
        root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../cli/tests/fixtures/retired-levels/levels")
            .join(world);
    }
    let level: LevelSpec =
        serde_json::from_slice(&fs::read(root.join(format!("{id}.json"))).unwrap()).unwrap();
    let board =
        serde_json::from_slice(&fs::read(root.join(format!("{id}.ref.json"))).unwrap()).unwrap();
    SimInput {
        seed: level.seed,
        level,
        board,
        options: SimOptions {
            visual: true,
            timeline: false,
            stop_on_fail: false,
            ..Default::default()
        },
        answer: None,
        checkpoints: vec![],
        lab: None,
        par: None,
    }
}
fn step(engine: &mut Engine, count: u32) {
    for _ in 0..count {
        engine.step(1).unwrap();
    }
}
fn save(engine: &Engine) -> StateBuffer {
    let mut out = StateBuffer::new(4_000_000).unwrap();
    engine.save_replay_state([19; 32], &mut out).unwrap();
    assert_eq!(engine.replay_state_bytes().unwrap(), out.bytes().len());
    out
}
#[test]
fn whole_engine_restore_keeps_exact_frames_reports_rng_and_future_state() {
    for id in [
        "signal-01",
        "signal-12",
        "signal-17",
        "wire-17",
        "cache-06",
        "cache-15",
        "store-05",
        "store-16",
        "store-20",
        "store-24",
        "queue-08",
        "queue-13",
        "queue-18",
        "quorum-08",
    ] {
        let input = fixture(id);
        let sim = Simulator::default();
        let mut source = sim.live_engine(&input).unwrap();
        let mut target = sim.live_engine(&input).unwrap();
        step(&mut source, 50);
        let snapshot = save(&source);
        step(&mut target, 100);
        target
            .restore_replay_state([19; 32], snapshot.bytes(), snapshot.capacity())
            .unwrap_or_else(|error| panic!("{id}: {error}"));
        assert_eq!(
            source.summary(),
            target.summary(),
            "{id}: immediate summary"
        );
        assert_eq!(
            snapshot.bytes(),
            save(&target).bytes(),
            "{id}: immediate state"
        );
        for index in 0..75 {
            step(&mut source, 1);
            step(&mut target, 1);
            assert_eq!(source.frame(), target.frame(), "{id}: frame {index}");
            assert_eq!(
                source.visual_frame(),
                target.visual_frame(),
                "{id}: visual {index}"
            );
            if index % 15 == 0 {
                assert_eq!(
                    save(&source).bytes(),
                    save(&target).bytes(),
                    "{id}: state {index}"
                );
            }
        }
        assert_eq!(source.summary(), target.summary(), "{id}: future summary");
    }
}

#[test]
fn rejected_state_preserves_all_queues_and_the_next_tick() {
    let input = fixture("queue-08");
    let mut source = Simulator::default().live_engine(&input).unwrap();
    let mut target = Simulator::default().live_engine(&input).unwrap();
    step(&mut source, 50);
    step(&mut target, 50);
    let saved = save(&target);
    for length in [0, 87, saved.bytes().len() - 1] {
        assert!(
            target
                .restore_replay_state([19; 32], &saved.bytes()[..length], saved.capacity())
                .is_err()
        );
        assert_eq!(saved.bytes(), save(&target).bytes());
    }
    assert!(
        target
            .restore_replay_state([20; 32], saved.bytes(), saved.capacity())
            .is_err()
    );
    assert_eq!(saved.bytes(), save(&target).bytes());
    // Keep the envelope valid, but add a late unknown payload byte. Every
    // child has already validated when the complete root rejects this frame.
    let mut extra = saved.bytes().to_vec();
    extra.push(0);
    let payload = (extra.len() - 88) as u32;
    extra[48..52].copy_from_slice(&payload.to_le_bytes());
    let mut digest = blake3::Hasher::new();
    digest.update(&extra[..56]);
    digest.update(&extra[88..]);
    extra[56..88].copy_from_slice(digest.finalize().as_bytes());
    assert!(
        target
            .restore_replay_state([19; 32], &extra, saved.capacity())
            .is_err()
    );
    assert_eq!(saved.bytes(), save(&target).bytes());
    step(&mut source, 1);
    step(&mut target, 1);
    assert_eq!(save(&source).bytes(), save(&target).bytes());
}

#[test]
fn complete_state_count_encode_restore_and_first_next_tick_allocate_nothing() {
    for id in [
        "wire-17", "store-24", "queue-08", "queue-13", "queue-18", "scale-20",
    ] {
        let input = fixture(id);
        let mut engine = Simulator::default().live_engine(&input).unwrap();
        step(&mut engine, 50);
        let saved = save(&engine);
        let mut buffer = StateBuffer::new(saved.capacity()).unwrap();
        step(&mut engine, 17);
        ALLOCATIONS.set(0);
        COUNTING.set(true);
        let count = engine.replay_state_bytes().unwrap();
        engine.save_replay_state([19; 32], &mut buffer).unwrap();
        engine
            .restore_replay_state([19; 32], saved.bytes(), saved.capacity())
            .unwrap();
        engine.step(1).unwrap();
        COUNTING.set(false);
        assert_eq!(count, buffer.bytes().len());
        assert_eq!(ALLOCATIONS.get(), 0, "{id}: complete root first restore");
    }
}

#[test]
fn future_injected_events_remain_in_the_run_log_after_restore() {
    let input = fixture("signal-01");
    let mut source = Simulator::default().live_engine(&input).unwrap();
    let mut target = Simulator::default().live_engine(&input).unwrap();
    step(&mut source, 50);
    step(&mut target, 50);
    let saved = save(&source);
    let connection = input.board.connections[0].id.clone();
    for index in 0..12 {
        let event = Event::LinkLatency {
            at: 6.0 + f64::from(index) * 0.01,
            connection: connection.clone(),
            ms: 17.0,
            duration: Some(2.0),
        };
        source.inject(event.clone()).unwrap();
        target.inject(event).unwrap();
    }
    step(&mut target, 30);
    target
        .restore_replay_state([19; 32], saved.bytes(), saved.capacity())
        .unwrap();
    for _ in 0..60 {
        step(&mut source, 1);
        step(&mut target, 1);
        assert_eq!(source.frame(), target.frame());
    }
    assert_eq!(source.summary(), target.summary());
}

#[test]
fn rebuilt_checkpoint_layout_keeps_prior_settings_pending_faults_and_future_bytes() {
    for id in ["signal-20", "cache-20", "queue-20"] {
        let mut input = fixture(id);
        let world = id.split('-').next().unwrap();
        let sidecar = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!(
            "../../packages/content/levels/{world}/{id}.ref.run.json"
        ));
        let sidecar: serde_json::Value =
            serde_json::from_slice(&fs::read(sidecar).unwrap()).unwrap();
        input.checkpoints = serde_json::from_value(sidecar["checkpoints"].clone()).unwrap();
        let sim = Simulator::default();
        let mut source = sim.live_engine(&input).unwrap();
        let mut events = vec![];
        if id == "cache-20" {
            let first = &input.checkpoints[0];
            let link = first
                .board
                .connections
                .iter()
                .find(|link| !input.board.connections.iter().any(|old| old.id == link.id))
                .unwrap();
            for index in 0..12 {
                let event = Event::LinkLatency {
                    at: f64::from(first.tick + 10) * input.level.time.tick_seconds
                        + f64::from(index) * 0.001,
                    connection: link.id.clone(),
                    ms: 1.0,
                    duration: Some(2.0),
                };
                // Admission validation requires the link to exist. Queue this
                // future log after the checkpoint, then restore a prior state.
                events.push(event);
            }
        }
        let mut last = 0;
        for (index, board) in input.checkpoints.iter().enumerate() {
            let tick = board.tick + 1;
            step(&mut source, tick - last);
            last = tick;
            if index == 0 {
                for event in &events {
                    source.inject(event.clone()).unwrap();
                }
            }
            let snapshot = save(&source);
            let mut rebuilt = sim
                .engine_from_replay_state(
                    &input,
                    &events,
                    [19; 32],
                    snapshot.bytes(),
                    snapshot.capacity(),
                )
                .unwrap_or_else(|error| panic!("{id}, checkpoint {index}: {error}"));
            assert_eq!(
                snapshot.bytes(),
                save(&rebuilt).bytes(),
                "{id}: checkpoint state"
            );
            assert_eq!(
                source.summary(),
                rebuilt.summary(),
                "{id}: checkpoint report"
            );
            for _ in 0..49 {
                step(&mut source, 1);
                step(&mut rebuilt, 1);
                last += 1;
                assert_eq!(source.frame(), rebuilt.frame(), "{id}: next frame");
                assert_eq!(
                    source.visual_frame(),
                    rebuilt.visual_frame(),
                    "{id}: next marks"
                );
            }
            assert_eq!(
                save(&source).bytes(),
                save(&rebuilt).bytes(),
                "{id}: future state"
            );
        }
        while !source.complete() {
            source.step(1).unwrap();
        }
        let final_state = save(&source);
        let rebuilt = sim
            .engine_from_replay_state(
                &input,
                &events,
                [19; 32],
                final_state.bytes(),
                final_state.capacity(),
            )
            .unwrap();
        assert_eq!(
            final_state.bytes(),
            save(&rebuilt).bytes(),
            "{id}: final layout union"
        );
        assert_eq!(source.summary(), rebuilt.summary(), "{id}: final summary");
    }
}

#[test]
fn same_link_id_keeps_its_saved_loss_base_after_checkpoint_settings_change() {
    let mut input = fixture("signal-20");
    let sidecar: serde_json::Value = serde_json::from_str(include_str!(
        "../../../packages/content/levels/signal/signal-20.ref.run.json"
    ))
    .unwrap();
    input.checkpoints = serde_json::from_value(sidecar["checkpoints"].clone()).unwrap();
    let checkpoint = &mut input.checkpoints[0];
    let link = checkpoint
        .board
        .connections
        .iter_mut()
        .find(|link| input.board.connections.iter().any(|old| old.id == link.id))
        .unwrap();
    link.loss = 0.15;
    let source = checkpoint
        .board
        .parts
        .iter_mut()
        .find(|part| part.id == link.from.node)
        .unwrap();
    source.props.insert(
        "packetLoss".into(),
        cogore_content::PropertyValue::Number(0.1),
    );
    let tick = checkpoint.tick + 1;
    let simulator = Simulator::default();
    let mut source = simulator.live_engine(&input).unwrap();
    step(&mut source, tick);
    let saved = save(&source);
    let mut restored = simulator
        .engine_from_replay_state(&input, &[], [19; 32], saved.bytes(), saved.capacity())
        .unwrap();
    assert_eq!(saved.bytes(), save(&restored).bytes());
    for _ in 0..49 {
        source.step(1).unwrap();
        restored.step(1).unwrap();
        assert_eq!(source.frame(), restored.frame());
    }
    assert_eq!(source.summary(), restored.summary());
    assert_eq!(save(&source).bytes(), save(&restored).bytes());
}
