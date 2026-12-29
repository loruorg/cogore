use cogore_sim_wasm::WasmSimulator;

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

fn session() -> WasmSimulator {
    let mut session = WasmSimulator::new();
    session
        .load(
            include_str!("../../../packages/content/levels/signal/signal-01.json"),
            include_str!("../../../packages/content/prices/2026-10.json"),
            "1",
        )
        .unwrap();
    session
        .set_board(include_str!(
            "../../../packages/content/levels/signal/signal-01.ref.json"
        ))
        .unwrap();
    session
}

fn packet_tick(session: &WasmSimulator) -> u32 {
    assert!(session.frame_len() >= 64);
    // The host owns this initialized packet until its next mutable call.
    let bytes = unsafe { std::slice::from_raw_parts(session.frame_ptr(), session.frame_len()) };
    u32::from_le_bytes(bytes[28..32].try_into().unwrap())
}

#[test]
fn a_full_run_keeps_exact_scrub_state_without_saved_timeline_frames() {
    let mut session = session();
    let report: serde_json::Value =
        serde_json::from_str(&session.run_summary(r#"{"timeline":false}"#).unwrap()).unwrap();
    assert_eq!(report["report"]["pass"], true);
    assert_eq!(report["timeline"]["frameCount"], 0);
    session.scrub_binary(599).unwrap();
    assert_eq!(packet_tick(&session), 599);
    session.scrub_binary(17).unwrap();
    assert_eq!(packet_tick(&session), 17);
    let after: serde_json::Value = serde_json::from_str(&session.summary().unwrap()).unwrap();
    assert_eq!(after["report"], report["report"]);
    assert_eq!(after["hash"], report["hash"]);
}

#[test]
fn live_steps_keep_seed_par_and_hint_options() {
    let mut session = session();
    session.start(r#"{"seed":"18446744073709551615","par":{"costUsdMonth":16,"p99Ms":70,"parts":1},"hintTier":3}"#).unwrap();
    session.step_binary(600, false).unwrap();
    let output: serde_json::Value = serde_json::from_str(&session.summary().unwrap()).unwrap();
    assert_eq!(output["report"]["pass"], true);
    assert_eq!(output["report"]["stars"], 2);
}

fn rate_level() -> cogore_content::LevelSpec {
    use serde_json::json;
    let mut level: cogore_content::LevelSpec = serde_json::from_str(include_str!(
        "../../../packages/content/levels/signal/signal-01.json"
    ))
    .unwrap();
    level.level_type = cogore_content::LevelType::Build;
    level.time.ticks = 100;
    level.time.tick_seconds = 0.1;
    level.limits = Default::default();
    level.limits.budget_usd_per_month = None;
    level.targets = serde_json::from_value(json!([{"metric":"errorRate","max":1}])).unwrap();
    level.events.clear();
    level.traffic = serde_json::from_value(json!({
        "primaryClass":"requests", "classes":[{
            "id":"requests","from":"users","reqBytes":128,"respBytes":128,"readRatio":0.25,
            "rate":{"base":100,"curve":"points","points":[
                {"at":0,"rate":100},{"at":0.099,"rate":100},
                {"at":0.1,"rate":0},{"at":10,"rate":0}]} }] }))
    .unwrap();
    level.given = serde_json::from_value(json!({
        "parts":[{"id":"users","type":"client.web","props":{"newConnectionRatio":0}},
                 {"id":"api","type":"svc.api.fast"}],
        "connections":[{"id":"link","from":{"node":"users","port":"out"},
                         "to":{"node":"api","port":"in"},"protocol":"http2"}],"zones":[]
    }))
    .unwrap();
    level
}
fn load_rate_level(level: &cogore_content::LevelSpec) -> WasmSimulator {
    let mut host = WasmSimulator::new();
    host.load(
        &serde_json::to_string(level).unwrap(),
        include_str!("../../../packages/content/prices/2026-10.json"),
        "1",
    )
    .unwrap();
    host
}
fn packet(host: &WasmSimulator) -> &[u8] {
    // No simulator call occurs while this borrowed packet is used.
    unsafe { std::slice::from_raw_parts(host.frame_ptr(), host.frame_len()) }
}

#[cfg(feature = "replay-state")]
#[test]
fn keyframe_storage_breaks_keep_exact_display_batch_means_and_marks() {
    let mut whole = load_rate_level(&rate_level());
    let mut split = load_rate_level(&rate_level());
    whole.start("{}").unwrap();
    split.start("{}").unwrap();
    split.keyframes_begin(&[11; 32], 4_000_000).unwrap();
    whole.step_binary(75, true).unwrap();
    split.step_binary_window(1, true, false).unwrap();
    split.keyframe_save().unwrap();
    split.step_binary_window(50, false, true).unwrap();
    split.keyframe_save().unwrap();
    split.step_binary_window(24, false, true).unwrap();
    let mut expected = packet(&whole).to_vec();
    let actual = packet(&split);
    // Each host call advances packet sequence; all measured data is identical.
    expected[16..20].copy_from_slice(&actual[16..20]);
    assert_eq!(expected, actual);
    assert_eq!(whole.summary().unwrap(), split.summary().unwrap());
}

#[cfg(feature = "replay-state")]
#[test]
fn a_scored_failure_on_a_keyframe_boundary_does_not_run_the_next_chunk() {
    let mut level = rate_level();
    level.targets = serde_json::from_value(serde_json::json!([
        {"metric":"cpuUtilization","max":0}
    ]))
    .unwrap();
    let mut expected = load_rate_level(&level);
    let mut chunked = load_rate_level(&level);
    let options = r#"{"stopOnFail":true}"#;
    let result = expected.run_summary(options).unwrap();
    chunked.begin_summary(options).unwrap();
    assert!(chunked.advance_summary(1).unwrap());
    assert_eq!(chunked.current_tick().unwrap(), 1);
    assert_eq!(chunked.summary().unwrap(), result);
}
fn u32_at(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap())
}
fn density_rates(host: &WasmSimulator) -> Vec<(u16, u8, f32)> {
    let bytes = packet(host);
    let count = u32_at(bytes, 64 + 8 * 16 + 4) as usize;
    let offset = u32_at(bytes, 64 + 8 * 16 + 8) as usize;
    (0..count)
        .map(|i| {
            let at = offset + i * 16;
            (
                u16::from_le_bytes(bytes[at..at + 2].try_into().unwrap()),
                bytes[at + 2],
                f32::from_le_bytes(bytes[at + 8..at + 12].try_into().unwrap()),
            )
        })
        .collect()
}
#[test]
fn binary_means_include_idle_ticks_and_pause_repeats_the_window() {
    let mut host = load_rate_level(&rate_level());
    host.start("{}").unwrap();
    host.step_binary(0, false).unwrap();
    assert_eq!(density_rates(&host), vec![(0, 0, 0.0), (0, 1, 0.0)]);
    assert_eq!(
        f64::from_le_bytes(packet(&host)[40..48].try_into().unwrap()),
        0.0
    );
    host.step_binary(10, false).unwrap();
    assert_eq!(density_rates(&host), vec![(0, 0, 2.5), (0, 1, 7.5)]);
    assert_eq!(u32_at(packet(&host), 24), 0);
    assert_eq!(u32_at(packet(&host), 28), 9);
    host.step_binary(0, false).unwrap();
    assert_eq!(density_rates(&host), vec![(0, 0, 2.5), (0, 1, 7.5)]);
    assert_eq!(u32_at(packet(&host), 24), 0);
    assert_eq!(u32_at(packet(&host), 28), 9);
    host.scrub_binary(0).unwrap();
    assert_eq!(density_rates(&host), vec![(0, 0, 25.0), (0, 1, 75.0)]);
    host.scrub_binary(9).unwrap();
    assert_eq!(density_rates(&host), vec![(0, 0, 0.0), (0, 1, 0.0)]);
    host.step_binary(0, false).unwrap();
    assert_eq!(density_rates(&host), vec![(0, 0, 2.5), (0, 1, 7.5)]);
}
#[test]
fn full_run_uses_last_tick_and_overflow_does_not_create_attempts() {
    let mut level = rate_level();
    level.time.ticks = 2000;
    level.traffic.classes[0].rate = serde_json::from_str(r#"{"base":100,"curve":"flat"}"#).unwrap();
    let mut host = load_rate_level(&level);
    host.start("{}").unwrap();
    host.step_binary(2000, false).unwrap();
    let expected = density_rates(&host);
    assert_eq!(expected, vec![(0, 0, 25.0), (0, 1, 75.0)]);
    assert_ne!(u32_at(packet(&host), 56) & 2, 0, "Marks overflow");
    let output: serde_json::Value = serde_json::from_str(&host.summary().unwrap()).unwrap();
    host.start(r#"{"visualBudget":{"globalPerSecond":0,"perConnectionPerSecond":0}}"#)
        .unwrap();
    host.step_binary(2000, false).unwrap();
    assert_eq!(density_rates(&host), expected);
    assert_eq!(u32_at(packet(&host), 64 + 6 * 16 + 4), 0);
    let quiet: serde_json::Value = serde_json::from_str(&host.summary().unwrap()).unwrap();
    assert_eq!(output["hash"], quiet["hash"]);
    host.run_summary("{}").unwrap();
    host.step_binary(0, false).unwrap();
    assert_eq!(density_rates(&host), expected);
    assert_eq!(u32_at(packet(&host), 24), 1999);
}
#[test]
fn protocol_checkpoint_starts_a_new_window_with_stable_union_indices() {
    // Survive waves (and their build windows) need the extended module.
    if !cogore_sim_wasm::extended() {
        return;
    }
    use serde_json::json;
    let mut level = rate_level();
    level.level_type = cogore_content::LevelType::Survive;
    level.traffic.classes[0].rate = serde_json::from_str(r#"{"base":100,"curve":"flat"}"#).unwrap();
    level.survive = Some(
        serde_json::from_value(json!({"requiredSloFraction":0,"waves":[{
            "at":0.5,"duration":9.5,"rateFactor":1,"budgetGrant":0,"buildSeconds":1,"events":[]
        }]}))
        .unwrap(),
    );
    let mut next = level.given.clone();
    next.connections[0].protocol = cogore_content::Protocol::Sse;
    next.connections[0].id = "new-link".into();
    let options = json!({"checkpoints":[{"tick":5,"board":next}]}).to_string();
    let mut host = load_rate_level(&level);
    host.start(&options).unwrap();
    host.step_binary(5, false).unwrap();
    let old = density_rates(&host);
    assert_eq!(old, vec![(0, 0, 25.0), (0, 1, 75.0)]);
    host.step_binary(0, false).unwrap();
    assert_eq!(density_rates(&host), old, "Pause before checkpoint tick");
    host.step_binary(1, false).unwrap();
    assert_eq!(u32_at(packet(&host), 24), 5);
    assert_eq!(density_rates(&host), vec![(1, 2, 10.0)]);
    host.start(&options).unwrap();
    host.step_binary(10, false).unwrap();
    assert_eq!(density_rates(&host), vec![(1, 2, 10.0)]);
    assert_eq!(u32_at(packet(&host), 24), 5);
    assert_ne!(u32_at(packet(&host), 56) & 2, 0);
    host.step_binary(0, false).unwrap();
    assert_eq!(density_rates(&host), vec![(1, 2, 10.0)]);
    assert_eq!(u32_at(packet(&host), 24), 5);
}

#[test]
fn live_packet_rate_batches_do_not_allocate_after_start() {
    let mut host = load_rate_level(&rate_level());
    host.start("{}").unwrap();
    host.step_binary(1, false).unwrap();
    begin();
    for _ in 0..40 {
        host.step_binary(2, false).unwrap();
        host.step_binary(0, false).unwrap();
    }
    let (allocations, _) = end();
    assert_eq!(allocations, 0);
}

#[test]
fn checkpoint_protocol_change_under_the_same_id_does_not_keep_old_kinds() {
    // Survive waves (and their build windows) need the extended module.
    if !cogore_sim_wasm::extended() {
        return;
    }
    use serde_json::json;
    let mut level = rate_level();
    level.level_type = cogore_content::LevelType::Survive;
    level.survive = Some(
        serde_json::from_value(json!({"requiredSloFraction":0,"waves":[{
            "at":0.5,"duration":9.5,"rateFactor":1,"budgetGrant":0,"buildSeconds":1,"events":[]
        }]}))
        .unwrap(),
    );
    let mut next = level.given.clone();
    next.connections[0].protocol = cogore_content::Protocol::Sse;
    let mut host = load_rate_level(&level);
    host.start(&json!({"checkpoints":[{"tick":5,"board":next}]}).to_string())
        .unwrap();
    host.step_binary(10, false).unwrap();
    assert_eq!(density_rates(&host), vec![(0, 2, 0.0)]);
    assert_eq!(u32_at(packet(&host), 24), 5);
}

#[test]
fn scrub_keeps_pause_epoch_and_reserves_faults_for_a_checkpoint_link() {
    // Survive waves (and their build windows) need the extended module.
    if !cogore_sim_wasm::extended() {
        return;
    }
    use serde_json::json;
    let mut level = rate_level();
    level.level_type = cogore_content::LevelType::Survive;
    level.survive = Some(
        serde_json::from_value(json!({"requiredSloFraction":0,"waves":[{
            "at":0.5,"duration":9.5,"rateFactor":1,"budgetGrant":0,"buildSeconds":1,"events":[]
        }]}))
        .unwrap(),
    );
    let mut next = level.given.clone();
    next.connections[0].id = "new-link".into();
    let options = json!({"checkpoints":[{"tick":5,"board":next}]}).to_string();
    let mut host = load_rate_level(&level);
    host.start(&options).unwrap();
    host.step_binary(6, false).unwrap();
    for _ in 0..12 {
        host.inject(
            &json!({"kind":"link_latency","at":0.8,"connection":"new-link","ms":1,"duration":1})
                .to_string(),
        )
        .unwrap();
    }
    let saved = host.summary().unwrap();
    let epoch = host.epoch();
    host.scrub_binary(0).unwrap();
    assert_eq!(host.epoch(), epoch);
    assert_eq!(host.summary().unwrap(), saved);
    host.step_binary(0, false).unwrap();
    assert_eq!(packet_tick(&host), 5);
    begin();
    host.step_binary(5, false).unwrap();
    let (allocations, _) = end();
    assert_eq!(allocations, 0);
    assert_eq!(host.epoch(), epoch);
}

#[cfg(feature = "replay-state")]
#[test]
fn stored_replay_keeps_late_injections_and_exact_next_live_step() {
    use serde_json::json;
    let mut level = rate_level();
    level.level_type = cogore_content::LevelType::Survive;
    level.survive = Some(
        serde_json::from_value(json!({"requiredSloFraction":0,"waves":[{
            "at":0.5,"duration":9.5,"rateFactor":1,"budgetGrant":0,"buildSeconds":1,"events":[]
        }]}))
        .unwrap(),
    );
    let mut next = level.given.clone();
    next.connections[0].id = "new-link".into();
    let options = json!({"checkpoints":[{"tick":5,"board":next}]}).to_string();
    let mut host = load_rate_level(&level);
    let mut expected = load_rate_level(&level);
    host.start(&options).unwrap();
    expected.start(&options).unwrap();
    host.keyframes_begin(&[19; 32], 4_000_000).unwrap();
    host.step_binary(1, false).unwrap();
    expected.step_binary(1, false).unwrap();
    fn save(host: &mut WasmSimulator) -> Vec<u8> {
        let length = host.keyframe_save().unwrap();
        // The host owns this initialized byte range until its next mutation.
        unsafe { std::slice::from_raw_parts(host.keyframe_ptr(), length) }.to_vec()
    }
    fn restore(host: &mut WasmSimulator, bytes: &[u8]) {
        let pointer = host.keyframe_prepare(bytes.len()).unwrap();
        // prepare returns the initialized incoming state range.
        unsafe { std::slice::from_raw_parts_mut(pointer, bytes.len()) }.copy_from_slice(bytes);
        host.keyframe_restore().unwrap();
    }
    let first = save(&mut host);
    host.step_binary(5, false).unwrap();
    expected.step_binary(5, false).unwrap();
    for _ in 0..12 {
        let event =
            json!({"kind":"link_latency","at":0.8,"connection":"new-link","ms":1,"duration":1})
                .to_string();
        host.inject(&event).unwrap();
        expected.inject(&event).unwrap();
    }
    host.step_binary(44, false).unwrap();
    expected.step_binary(44, false).unwrap();
    let current = save(&mut host);
    let epoch = host.epoch();
    let before = host.summary().unwrap();
    restore(&mut host, &first);
    host.keyframe_frame(49, false).unwrap();
    assert_eq!(host.summary().unwrap(), before);
    assert_eq!(host.epoch(), epoch);
    restore(&mut host, &current);
    assert_eq!(save(&mut host), current);
    begin();
    host.step_binary(1, false).unwrap();
    let (allocations, _) = end();
    assert_eq!(allocations, 0);
    expected.step_binary(1, false).unwrap();
    assert_eq!(host.summary().unwrap(), expected.summary().unwrap());
    let mut wanted = packet(&expected).to_vec();
    wanted[16..20].copy_from_slice(&packet(&host)[16..20]);
    assert_eq!(packet(&host), wanted);
}
