use cogore_content::{BoardSnapshot, Connection, Endpoint, LevelSpec, LevelType, Part, Protocol};
use cogore_sim::{SimInput, SimOptions, Simulator};
use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
};

struct MeasuredAllocator;
thread_local! {
    static ENABLED: Cell<bool> = const { Cell::new(false) };
    static ALLOCATIONS: Cell<usize> = const { Cell::new(0) };
    static LIVE: Cell<isize> = const { Cell::new(0) };
    static PEAK: Cell<usize> = const { Cell::new(0) };
}
fn record(bytes: isize, allocation: bool) {
    if ENABLED.try_with(Cell::get).unwrap_or(false) {
        if allocation {
            ALLOCATIONS.with(|value| value.set(value.get() + 1));
        }
        LIVE.with(|value| {
            value.set(value.get() + bytes);
            PEAK.with(|peak| peak.set(peak.get().max(value.get().max(0) as usize)));
        });
    }
}
// Each test counts allocations only on its own thread. The allocator still
// uses the system allocator for every address and alignment.
unsafe impl GlobalAlloc for MeasuredAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let pointer = unsafe { System.alloc(layout) };
        if !pointer.is_null() {
            record(layout.size() as isize, true);
        }
        pointer
    }
    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        record(-(layout.size() as isize), false);
        unsafe { System.dealloc(pointer, layout) };
    }
    unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        let pointer = unsafe { System.realloc(pointer, layout, size) };
        if !pointer.is_null() {
            record(size as isize - layout.size() as isize, true);
        }
        pointer
    }
}
#[global_allocator]
static ALLOCATOR: MeasuredAllocator = MeasuredAllocator;

fn begin() {
    ALLOCATIONS.set(0);
    LIVE.set(0);
    PEAK.set(0);
    ENABLED.set(true);
}
fn end() -> (usize, usize) {
    ENABLED.set(false);
    (ALLOCATIONS.get(), PEAK.get())
}
fn input() -> SimInput {
    let level: LevelSpec = serde_json::from_str(include_str!(
        "../../../packages/content/levels/signal/signal-01.json"
    ))
    .unwrap();
    let board: BoardSnapshot = serde_json::from_str(include_str!(
        "../../../packages/content/levels/signal/signal-01.ref.json"
    ))
    .unwrap();
    SimInput {
        seed: level.seed,
        level,
        board,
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

#[test]
fn steady_ticks_do_not_allocate_after_start() {
    let mut engine = Simulator::default().engine(&input()).unwrap();
    engine.step(1).unwrap();
    begin();
    let result = engine.step(100);
    let (allocations, _) = end();
    result.unwrap();
    assert_eq!(allocations, 0);
}

#[test]
fn maximum_display_packet_reuses_its_storage_without_allocation() {
    use cogore_sim::{
        ClassGauge, ConnectionGauge, FrameSnapshot, PartGauge, PulseDirection, PulseKind,
        PulseOutcome, PulseSpawn, StreamDensity, VisualStream,
        visual::packet::{MAX_PULSES, PacketMeta, PacketWriter},
    };
    let frame = FrameSnapshot {
        parts: vec![PartGauge::default(); 500],
        connections: vec![ConnectionGauge::default(); 1500],
        classes: vec![ClassGauge::default(); 4],
        ..Default::default()
    };
    let visual = VisualStream {
        pulses: (0..MAX_PULSES)
            .map(|index| PulseSpawn {
                connection: (index % 900) as u16,
                tick: 0,
                t0: 0.1,
                speed: 50.0,
                class: (index % 4) as u16,
                size: 16,
                outcome: PulseOutcome::Retry,
                kind: PulseKind::Write,
                turn: 255,
                dir: PulseDirection::Response,
                flags: 1,
                relaunch_at: Some(0.5),
                replica_lag_ms: None,
            })
            .collect(),
        densities: (0..12_000)
            .map(|index| StreamDensity {
                tick: 0,
                connection: (index / 8) as u16,
                class: ((index / 2) % 4) as u16,
                density: 0,
                outcome: PulseOutcome::Ok,
                kind: if index % 2 == 0 {
                    PulseKind::Read
                } else {
                    PulseKind::Write
                },
                dir: PulseDirection::Request,
                rate: 0.0,
                flags: 0,
            })
            .collect(),
    };
    let mut writer = PacketWriter::new();
    let meta = PacketMeta {
        simulation_time: 0.2,
        ..Default::default()
    };
    let pointer = writer.write(meta, &frame, &visual).unwrap().as_ptr();
    begin();
    let mut same = true;
    let mut used = 0;
    for _ in 0..10 {
        let bytes = writer.write(meta, &frame, &visual).unwrap();
        same &= bytes.as_ptr() == pointer;
        used = bytes.len();
    }
    let (allocations, _) = end();
    assert!(same);
    assert_eq!(allocations, 0);
    assert!(used < 360_000);
}

#[test]
fn time_lapse_keeps_the_display_budget_and_does_not_change_the_report() {
    let mut input = input();
    input.level.time.tick_seconds = 86_400.0;
    input.level.time.ticks = 100;
    let simulator = Simulator::default();
    let output = simulator.run(&input).unwrap();
    assert!(output.visual.unwrap().pulses.len() <= 12_000);
    input.options.visual = false;
    assert_eq!(output.report, simulator.run(&input).unwrap().report);
}

fn largest_board() -> SimInput {
    let mut input = input();
    input.level.level_type = LevelType::Build;
    input.level.limits = Default::default();
    input.level.limits.budget_usd_per_month = None;
    input.level.time.ticks = 5_000;
    input.level.traffic.classes[0].from = "node-000".into();
    input.level.traffic.classes[0].rate.base = 100.0;
    input.board.zones.clear();
    input.board.parts = (0..500)
        .map(|index| Part {
            id: format!("node-{index:03}"),
            part_type: if index == 0 {
                "client.web"
            } else {
                "svc.api.fast"
            }
            .into(),
            ..Default::default()
        })
        .collect();
    input.board.connections.clear();
    for offset in 1..=4 {
        for from in 0..500 - offset {
            if input.board.connections.len() == 1500 {
                break;
            }
            input.board.connections.push(Connection {
                id: format!("link-{from:03}-{:03}", from + offset),
                from: Endpoint {
                    node: format!("node-{from:03}"),
                    port: "out".into(),
                },
                to: Endpoint {
                    node: format!("node-{:03}", from + offset),
                    port: "in".into(),
                },
                protocol: Protocol::Http2,
                ..Default::default()
            });
        }
    }
    assert_eq!(input.board.connections.len(), 1500);
    input.level.given = input.board.clone();
    input
}

#[test]
fn largest_board_stays_below_the_memory_limit_and_scrubs_exactly() {
    let input = largest_board();
    let simulator = Simulator::default();
    begin();
    let result = simulator.engine(&input);
    let (_, peak) = end();
    let mut engine = result.unwrap();
    assert!(peak < 64_000_000, "peak {peak} bytes");
    engine.step(18).unwrap();
    let exact = engine.frame().clone();
    engine.step(2).unwrap();
    assert_eq!(engine.snapshot_at(17).unwrap(), exact);
    begin();
    let result = engine.step(10);
    let (allocations, _) = end();
    result.unwrap();
    assert_eq!(allocations, 0);
}

#[test]
fn four_class_cache_board_stays_below_the_memory_limit() {
    let mut input = largest_board();
    for part in input.board.parts.iter_mut().skip(1) {
        part.part_type = "cache.redis".into();
    }
    input.level.given = input.board.clone();
    let class = input.level.traffic.classes[0].clone();
    input.level.traffic.classes = (0..4)
        .map(|index| {
            let mut class = class.clone();
            class.id = format!("traffic-{index}");
            class
        })
        .collect();
    input.level.traffic.primary_class = "traffic-0".into();
    for target in &mut input.level.targets {
        target.class = None;
    }
    let simulator = Simulator::default();
    begin();
    let result = simulator.engine(&input);
    let (_, peak) = end();
    let mut engine = result.unwrap();
    assert!(peak < 64_000_000, "peak {peak} bytes");
    engine.step(1).unwrap();
    begin();
    let result = engine.step(5);
    let (allocations, _) = end();
    result.unwrap();
    assert_eq!(allocations, 0);
}

#[test]
fn four_class_queue_board_stays_below_the_memory_limit() {
    let mut input = largest_board();
    for part in input.board.parts.iter_mut().skip(1) {
        part.part_type = "queue.rabbit".into();
    }
    input.level.given = input.board.clone();
    let class = input.level.traffic.classes[0].clone();
    input.level.traffic.classes = (0..4)
        .map(|index| {
            let mut class = class.clone();
            class.id = format!("traffic-{index}");
            class
        })
        .collect();
    input.level.traffic.primary_class = "traffic-0".into();
    for target in &mut input.level.targets {
        target.class = None;
    }
    let simulator = Simulator::default();
    begin();
    let result = simulator.engine(&input);
    let (_, peak) = end();
    let mut engine = result.unwrap();
    eprintln!("Queue board peak: {peak} bytes");
    assert!(peak < 64_000_000, "peak {peak} bytes");
    engine.step(1).unwrap();
    begin();
    let result = engine.step(2);
    let (allocations, _) = end();
    result.unwrap();
    assert_eq!(allocations, 0);
}

#[test]
fn least_connections_reuses_all_routing_scratch_after_start() {
    let level: LevelSpec = serde_json::from_str(include_str!(
        "../../../packages/content/levels/scale/scale-02.json"
    ))
    .unwrap();
    let board = serde_json::from_str(include_str!(
        "../../../packages/content/levels/scale/scale-02.ref.json"
    ))
    .unwrap();
    let selected = SimInput {
        seed: level.seed,
        level,
        board,
        answer: Some(cogore_content::PlayerAnswer::Choose {
            option: "least-connections".into(),
        }),
        checkpoints: vec![],
        lab: None,
        par: None,
        options: SimOptions {
            visual: true,
            ..Default::default()
        },
    };
    let mut engine = Simulator::default().engine(&selected).unwrap();
    engine.step(1).unwrap();
    begin();
    let result = engine.step(100);
    let (allocations, _) = end();
    result.unwrap();
    assert_eq!(allocations, 0);
}

#[test]
fn four_class_read_quorum_board_stays_bounded_and_reuses_tick_storage() {
    let mut input = largest_board();
    input.level.level_type = cogore_content::LevelType::Tune;
    for part in input.board.parts.iter_mut().skip(1) {
        part.part_type = "db.kv".into();
        for (name, value) in [("replicas", 3.0), ("readQuorum", 2.0), ("writeQuorum", 2.0)] {
            part.props
                .insert(name.into(), cogore_content::PropertyValue::Number(value));
        }
        input.level.replication_timing.insert(
            part.id.clone(),
            cogore_content::ReplicaTiming {
                apply_delay_seconds: vec![0.05, 0.05, 0.15],
            },
        );
    }
    input.level.given = input.board.clone();
    let class = input.level.traffic.classes[0].clone();
    input.level.traffic.classes = (0..4)
        .map(|index| {
            let mut class = class.clone();
            class.id = format!("traffic-{index}");
            class
        })
        .collect();
    input.level.traffic.primary_class = "traffic-0".into();
    for target in &mut input.level.targets {
        target.class = None;
    }
    let simulator = Simulator::default();
    begin();
    let result = simulator.engine(&input);
    let (_, peak) = end();
    let mut engine = result.unwrap();
    eprintln!("Read-quorum board peak: {peak} bytes");
    assert!(peak < 64_000_000, "peak {peak} bytes");
    engine.step(1).unwrap();
    begin();
    let result = engine.step(5);
    let (allocations, _) = end();
    result.unwrap();
    assert_eq!(allocations, 0);
}

#[test]
fn live_construction_does_not_reserve_an_archive_that_it_will_discard() {
    let input = largest_board();
    let simulator = Simulator::default();
    begin();
    let archived = simulator.engine(&input);
    let (_, archived_peak) = end();
    let mut archived = archived.unwrap();
    archived.live_mode();
    begin();
    let live = simulator.live_engine(&input);
    let (_, live_peak) = end();
    let mut live = live.unwrap();
    assert!(
        live_peak + 4 * 1024 * 1024 < archived_peak,
        "live {live_peak}, archived {archived_peak}"
    );
    live.step(10).unwrap();
    archived.step(10).unwrap();
    assert_eq!(live.frame(), archived.frame());
    assert_eq!(live.visual_frame(), archived.visual_frame());
    assert_eq!(
        serde_json::to_value(live.output()).unwrap(),
        serde_json::to_value(archived.output()).unwrap()
    );
}
