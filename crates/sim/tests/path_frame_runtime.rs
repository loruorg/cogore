#![cfg(feature = "labs")]
//! Real private event execution through the sealed selected-design compiler.
use cogore_content::{EthernetForward, HardwareProfile, Medium, PhysicsCatalog, Ps, path::*};
use cogore_sim::resources;
use cogore_sim::{geo, physical_timing};
use physical_timing::RatioPs;
use serde_json::{Value, json};
use std::sync::Arc;
struct CountAllocations;
thread_local! {
    static COUNT_ACTIVE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static ALLOCATION_COUNT: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}
fn count_allocation() {
    let _ = COUNT_ACTIVE.try_with(|active| {
        if active.get() {
            let _ = ALLOCATION_COUNT.try_with(|count| count.set(count.get() + 1));
        }
    });
}
unsafe impl std::alloc::GlobalAlloc for CountAllocations {
    unsafe fn alloc(&self, layout: std::alloc::Layout) -> *mut u8 {
        count_allocation();
        unsafe { std::alloc::GlobalAlloc::alloc(&std::alloc::System, layout) }
    }
    unsafe fn alloc_zeroed(&self, layout: std::alloc::Layout) -> *mut u8 {
        count_allocation();
        unsafe { std::alloc::GlobalAlloc::alloc_zeroed(&std::alloc::System, layout) }
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: std::alloc::Layout, new_size: usize) -> *mut u8 {
        count_allocation();
        unsafe { std::alloc::GlobalAlloc::realloc(&std::alloc::System, ptr, layout, new_size) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: std::alloc::Layout) {
        unsafe { std::alloc::GlobalAlloc::dealloc(&std::alloc::System, ptr, layout) }
    }
}
#[global_allocator]
static ALLOCATOR: CountAllocations = CountAllocations;

#[allow(dead_code)]
#[path = "../src/labs/path/bind_board.rs"]
mod bind_board;
#[path = "../src/labs/path/compile_bulk.rs"]
mod compile_bulk;
#[allow(dead_code)]
#[path = "../src/labs/path/compile_design.rs"]
mod compile_design;
#[allow(dead_code)]
#[path = "../src/labs/path/compile_frames.rs"]
mod compile_frames;
#[path = "../src/labs/path/compile_geometry.rs"]
mod compile_geometry;
#[path = "../src/labs/path/compile_resources.rs"]
mod compile_resources;
#[path = "../../content/src/path/validate_controls.rs"]
mod controls;
#[allow(dead_code)]
#[path = "../src/labs/path/fork.rs"]
mod fork;
#[path = "../../content/src/path/validate_graph.rs"]
mod graph;
#[allow(dead_code)]
#[path = "../src/labs/path/part_map.rs"]
mod part_map;
#[path = "../../content/src/path/validate_workload.rs"]
mod workload;
use compile_design::compile_abstract_design;

use compile_geometry as geometry;

#[allow(dead_code)]
#[path = "../src/labs/path/alpha_cost.rs"]
mod alpha_cost;
#[path = "../src/labs/path/runtime_frames.rs"]
mod runtime_frames;
use alpha_cost::Term;
use runtime_frames::*;

fn catalog() -> PhysicsCatalog {
    let mut value: Value = serde_json::from_str(include_str!(
        "../../../packages/content/catalog/physics.json"
    ))
    .unwrap();
    value["profiles"] = json!([
        {"kind":"ethernetPort","id":"source","rateBps":400000000000_u64,"fixedPs":"0","forward":{"kind":"source"}},
        {"kind":"ethernetPort","id":"sf","rateBps":400000000000_u64,"fixedPs":"0","forward":{"kind":"storeAndForward"}},
        {"kind":"ethernetPort","id":"ct","rateBps":400000000000_u64,"fixedPs":"0","forward":{"kind":"cutThrough","headerReadBytes":64}},
        {"kind":"rawPort","id":"raw","rateBps":8000000000000_u64,"fixedPs":"0"},
        {"kind":"pcie","id":"pcie","generation":"gen5","laneRateBps":32000000000_u64,"codingDataBits":128,"codingWireBits":130,"fixedPs":"0"},
        {"kind":"deviceDelay","id":"zero","fixedPs":"0"},
        {"kind":"deviceDelay","id":"ten","fixedPs":"10"},
        {"kind":"deviceDelay","id":"fast","fixedPs":"100000"},
        {"kind":"deviceDelay","id":"slow","fixedPs":"100000000"}
    ]);
    PhysicsCatalog::parse_json(&value.to_string()).unwrap()
}
fn fixture(catalog: &PhysicsCatalog, hops: usize, profile: &str, bytes: u64) -> Value {
    let mut value = json!({"kind":"path","schema":1,"physics":{"version":catalog.version,"sha256":physics_catalog_hash(catalog).unwrap()},
        "horizonPs":"1000000000","nodes":[{"id":"a","device":{"kind":"endpoint"}},{"id":"b","device":{"kind":"endpoint"}}],
        "distances":[],"geometries":[{"kind":"length","id":"g","lengthUm":0}],"resources":[],"segments":[],"routes":[],
        "pathSets":[{"id":"set","bindings":[{"slot":"forward","routeId":"route"}]}],
        "workload":{"kind":"oneWay","routeSlot":"forward","message":{"kind":"ethernetFrame","bytes":bytes},"releasePs":"0"},"controls":[]});
    let mut actions = Vec::new();
    for at in 0..hops {
        let name = format!("r{at}");
        let (from, to) = if at % 2 == 0 { ("a", "b") } else { ("b", "a") };
        value["resources"].as_array_mut().unwrap().push(json!({"kind":"ethernetEgress","id":name,"ownerNode":from,"port":name,"profileId":if at==0{"source"}else{profile},"mtuPayloadBytes":1500,"queue":{"capacityBytes":4096,"maxFrames":16}}));
        value["segments"].as_array_mut().unwrap().push(json!({"kind":"wire","id":name,"from":from,"to":to,"resourceId":name,"geometryId":"g","medium":"vacuum"}));
        actions.push(name);
    }
    value["routes"] = json!([{"id":"route","segments":actions}]);
    value
}
fn compile(value: Value, catalog: &PhysicsCatalog) -> Arc<compile_design::CompiledDesign> {
    Arc::new(
        compile_abstract_design(
            &serde_json::from_value(value).unwrap(),
            &PathSelection::default(),
            catalog,
        )
        .unwrap(),
    )
}
fn open(value: Value, catalog: &PhysicsCatalog) -> FrameSession {
    FrameSession::new(compile(value, catalog), 0).unwrap()
}
fn run(session: &mut FrameSession, chunk: u16) -> FrameSnapshot {
    loop {
        let step = session.step(chunk).unwrap();
        let state = session.snapshot().unwrap();
        assert!(step.processed <= chunk);
        assert!(step.trace_count <= 1024);
        assert_eq!(
            state.totals.scheduled_messages,
            state.totals.not_released_messages + state.totals.released_messages
        );
        if matches!(step.status, RunStatus::AllTerminal | RunStatus::Horizon) {
            return state;
        }
        assert!(step.processed > 0);
    }
}
fn burst(value: &mut Value, count: u64, interval: u64) {
    let message = value["workload"]["message"].clone();
    value["workload"] = json!({"kind":"burst","sources":[{"id":"source","routeSlot":"forward","message":message,"count":count,"firstReleasePs":"0","intervalPs":interval.to_string()}]});
}
fn rate(catalog: &mut PhysicsCatalog, id: &str, bps: u64) {
    for row in &mut catalog.profiles {
        match row {
            HardwareProfile::EthernetPort {
                id: at, rate_bps, ..
            }
            | HardwareProfile::RawPort {
                id: at, rate_bps, ..
            } if at == id => *rate_bps = bps,
            _ => {}
        }
    }
}
fn raw(value: &mut Value) {
    value["workload"]["message"]["kind"] = json!("raw");
    for row in value["resources"].as_array_mut().unwrap() {
        row["kind"] = json!("rawEgress");
        row["profileId"] = json!("raw");
        row.as_object_mut().unwrap().remove("mtuPayloadBytes");
    }
}
fn delay(value: &mut Value, after: usize, id: &str, profile: &str) {
    let actions = value["routes"][0]["segments"].as_array().unwrap();
    let node = if after == 0 {
        "a"
    } else {
        let previous = actions[after - 1].as_str().unwrap();
        value["segments"]
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["id"] == previous)
            .unwrap()["to"]
            .as_str()
            .unwrap()
    }
    .to_owned();
    value["segments"].as_array_mut().unwrap().push(json!({"kind":"delay","id":id,"from":node,"to":node,"delay":{"kind":"device","profileId":profile}}));
    value["routes"][0]["segments"]
        .as_array_mut()
        .unwrap()
        .insert(after, json!(id));
}

#[test]
fn complete_64_byte_frame_has_separate_tail_and_ifg_boundaries() {
    let catalog = catalog();
    let mut session = open(fixture(&catalog, 1, "sf", 64), &catalog);
    let mut tail = None;
    loop {
        session.step(1).unwrap();
        let state = session.snapshot().unwrap();
        if state.messages[0].state.outcome == Outcome::Completed && tail.is_none() {
            tail = Some(state.clone());
        }
        if state.complete {
            break;
        }
    }
    let tail = tail.unwrap();
    assert_eq!(tail.time_ps.get(), 1440);
    assert!(!tail.complete);
    assert_eq!(tail.resources[0].totals.in_service_frames, 1);
    assert_eq!(tail.messages[0].latency_ps.unwrap().get(), 1440);
    assert_eq!(
        tail.messages[0]
            .critical_path
            .get(Term::Serialization)
            .get(),
        1440
    );
    assert_eq!(tail.messages[0].critical_path.get(Term::Setup).get(), 0);
    let final_state = session.snapshot().unwrap();
    assert_eq!(final_state.time_ps.get(), 1680);
    assert!(final_state.pass);
    assert_eq!(
        final_state.resources[0]
            .totals
            .wire_occupancy_bits_completed,
        672
    );
    assert_eq!(final_state.resources[0].totals.tails_received_bytes, 64);
}

#[test]
fn two_hops_match_independent_store_and_cut_through_values() {
    let catalog = catalog();
    for (profile, expected) in [("sf", 60320), ("ct", 31600)] {
        let mut session = open(fixture(&catalog, 2, profile, 1500), &catalog);
        let state = run(&mut session, 1);
        assert_eq!(state.messages[0].latency_ps.unwrap().get(), expected);
        assert_eq!(
            state.messages[0].critical_path.total().unwrap().get(),
            expected
        );
        assert_eq!(state.messages[0].critical_path.get(Term::Queue).get(), 0);
        assert_eq!(
            state.resources[0].totals.wire_occupancy_bits_completed,
            12160
        );
        assert_eq!(
            state.resources[1].totals.wire_occupancy_bits_completed,
            12160
        );
    }
}

#[test]
fn cut_through_obeys_faster_and_slower_output_tail_constraints() {
    for (bps, expected) in [(800000000000, 30160), (200000000000, 61760)] {
        let mut catalog = catalog();
        rate(&mut catalog, "ct", bps);
        let mut session = open(fixture(&catalog, 2, "ct", 1500), &catalog);
        let state = run(&mut session, 256);
        assert_eq!(state.messages[0].latency_ps.unwrap().get(), expected);
        assert_eq!(
            state.messages[0].critical_path.total().unwrap().get(),
            expected
        );
        assert_eq!(state.messages[0].critical_path.get(Term::Queue).get(), 0);
        let starts: Vec<_> = session
            .trace_rows()
            .iter()
            .filter(|row| row.action == TraceAction::TransmitStart)
            .map(|row| row.time_ps.get())
            .collect();
        assert_eq!(starts[1], if bps == 800000000000 { 15080 } else { 1440 });
    }
}

#[test]
fn both_queue_limits_and_zero_waiting_capacity_apply_to_full_frames() {
    let catalog = catalog();
    for (bytes, frames, cause) in [
        (63, 4, DropCause::QueueBytes),
        (4096, 0, DropCause::QueueFrames),
        (0, 0, DropCause::Both),
    ] {
        let mut value = fixture(&catalog, 1, "sf", 64);
        value["resources"][0]["queue"] = json!({"capacityBytes":bytes,"maxFrames":frames});
        burst(&mut value, 2, 0);
        let mut session = open(value, &catalog);
        let state = run(&mut session, 1);
        assert!(state.complete);
        assert!(!state.pass);
        assert_eq!(state.totals.completed_messages, 1);
        assert_eq!(state.totals.failed_messages, 1);
        assert_eq!(state.messages[1].state.cause.unwrap().1, cause);
        assert!(state.messages[1].latency_ps.is_none());
        let row = &state.resources[0].totals;
        assert_eq!(row.admitted_frames, 1);
        assert_eq!(row.dropped_reservation_bytes, 64);
        assert_eq!(row.service_completed_frames, 1);
    }
}

#[test]
fn fifo_dispatch_precedes_equal_time_arrivals() {
    let catalog = catalog();
    let mut value = fixture(&catalog, 1, "sf", 64);
    value["resources"][0]["queue"] = json!({"capacityBytes":64,"maxFrames":1});
    value["workload"] = json!({"kind":"burst","sources":[
        {"id":"first","routeSlot":"forward","count":2,"message":{"kind":"ethernetFrame","bytes":64},"firstReleasePs":"0","intervalPs":"0"},
        {"id":"later","routeSlot":"forward","count":1,"message":{"kind":"ethernetFrame","bytes":64},"firstReleasePs":"1680","intervalPs":"0"}]});
    let mut session = open(value, &catalog);
    let state = run(&mut session, 1);
    assert!(state.pass);
    let starts: Vec<_> = session
        .trace_rows()
        .iter()
        .filter(|row| row.action == TraceAction::TransmitStart)
        .map(|row| (row.message_index, row.time_ps.get()))
        .collect();
    assert_eq!(starts, [(0, 0), (1, 1680), (2, 3360)]);
    assert_eq!(state.messages[1].critical_path.get(Term::Queue).get(), 1680);
    assert_eq!(state.messages[2].critical_path.get(Term::Queue).get(), 1680);
}

#[test]
fn port_free_at_the_arrival_time_allows_zero_capacity_service() {
    let catalog = catalog();
    let mut value = fixture(&catalog, 1, "sf", 64);
    value["resources"][0]["queue"] = json!({"capacityBytes":0,"maxFrames":0});
    burst(&mut value, 3, 1680);
    let mut session = open(value, &catalog);
    let state = run(&mut session, 256);
    assert!(state.pass);
    assert_eq!(state.resources[0].totals.admitted_frames, 3);
    assert_eq!(state.resources[0].totals.queued_frames, 0);
}

#[test]
fn reserved_rtt_response_activates_after_success_and_device_reply_delay() {
    let catalog = catalog();
    let mut value = fixture(&catalog, 2, "sf", 64);
    value["resources"][1]["profileId"] = json!("source");
    value["routes"] = json!([{"id":"route","segments":["r0"]},{"id":"reverse","segments":["r1"]}]);
    value["pathSets"][0]["bindings"]
        .as_array_mut()
        .unwrap()
        .push(json!({"slot":"reverse","routeId":"reverse"}));
    value["workload"] = json!({"kind":"rtt","requestSlot":"forward","responseSlot":"reverse","request":{"kind":"payload","bytes":1},"response":{"kind":"payload","bytes":0},"replyDelayPs":"10","releasePs":"0"});
    let mut session = open(value, &catalog);
    let state = run(&mut session, 1);
    assert_eq!(state.messages[0].latency_ps.unwrap().get(), 2890);
    assert_eq!(state.messages[0].critical_path.get(Term::Device).get(), 10);
    assert_eq!(state.totals.logical_payload_bytes, 1);
    assert_eq!(state.resources[1].totals.tails_received_bytes, 64);
    assert_eq!(
        session
            .trace_rows()
            .iter()
            .find(|row| row.action == TraceAction::ReplyRelease)
            .unwrap()
            .time_ps
            .get(),
        1450
    );
}

#[test]
fn failed_request_keeps_accepted_work_but_never_releases_response() {
    let catalog = catalog();
    let mut value = fixture(&catalog, 2, "sf", 64);
    value["resources"][0]["mtuPayloadBytes"] = json!(46);
    value["resources"][0]["queue"] = json!({"capacityBytes":0,"maxFrames":0});
    value["resources"][1]["profileId"] = json!("source");
    value["routes"] = json!([{"id":"route","segments":["r0"]},{"id":"reverse","segments":["r1"]}]);
    value["pathSets"][0]["bindings"]
        .as_array_mut()
        .unwrap()
        .push(json!({"slot":"reverse","routeId":"reverse"}));
    value["workload"] = json!({"kind":"rtt","requestSlot":"forward","responseSlot":"reverse","request":{"kind":"payload","bytes":47},"response":{"kind":"payload","bytes":0},"replyDelayPs":"0","releasePs":"0"});
    let mut session = open(value, &catalog);
    let state = run(&mut session, 1);
    assert_eq!(state.totals.failed_messages, 1);
    assert_eq!(state.messages[0].state.terminal_ps, Some(Ps::new(0)));
    assert_eq!(state.resources[0].totals.service_completed_frames, 1);
    assert_eq!(state.resources[1].totals.offered_frames, 0);
    assert_eq!(state.frames[2].outcome, FrameOutcome::NotReleased);
    assert!(
        !session
            .trace_rows()
            .iter()
            .any(|row| row.action == TraceAction::ReplyRelease)
    );
}

#[test]
fn future_release_stays_unreleased_in_partial_steps() {
    let catalog = catalog();
    let mut value = fixture(&catalog, 1, "sf", 64);
    burst(&mut value, 2, 10000);
    let mut session = open(value, &catalog);
    session.step(1).unwrap();
    let partial = session.snapshot().unwrap();
    assert_eq!(partial.time_ps.get(), 0);
    assert_eq!(partial.totals.not_released_messages, 1);
    assert_eq!(partial.messages[1].critical_path.total().unwrap().get(), 0);
    assert!(partial.messages[1].latency_ps.is_none());
    assert_eq!(partial.status, RunStatus::Running);
    assert!(run(&mut session, 256).pass);
}

#[test]
fn horizon_keeps_future_slow_service_and_exact_pending_state() {
    let mut catalog = catalog();
    rate(&mut catalog, "raw", 1);
    let mut value = fixture(&catalog, 1, "sf", 1048576);
    raw(&mut value);
    value["horizonPs"] = json!("3600000000000000");
    let mut session = open(value, &catalog);
    let state = run(&mut session, 1);
    assert_eq!(state.status, RunStatus::Horizon);
    assert!(!state.complete);
    assert!(!state.pass);
    assert_eq!(state.totals.pending_messages, 1);
    assert_eq!(state.resources[0].totals.in_service_frames, 1);
    assert_eq!(
        state.resources[0].totals.wire_occupancy_bits_in_service,
        3600
    );
    assert_eq!(state.events[0].time_ps.get(), 8388608000000000000);
    assert!(state.messages[0].state.terminal_ps.is_none());
    assert_eq!(
        state.messages[0].critical_path.total().unwrap().get(),
        3600000000000000
    );
}

#[test]
fn propagation_and_ifg_have_independent_conservation_views() {
    let catalog = catalog();
    let mut value = fixture(&catalog, 1, "sf", 64);
    value["geometries"][0]["lengthUm"] = json!(1000000);
    value["horizonPs"] = json!(2000.to_string());
    let mut session = open(value, &catalog);
    let state = run(&mut session, 1);
    let row = &state.resources[0].totals;
    assert_eq!(row.service_completed_frames, 1);
    assert_eq!(row.in_service_frames, 0);
    assert_eq!(row.tails_sent_frames, 1);
    assert_eq!(row.in_propagation_frames, 1);
    assert_eq!(row.tails_received_frames, 0);
    assert_eq!(state.events[0].time_ps.get(), 4776);
    assert_eq!(
        state.messages[0]
            .critical_path
            .get(Term::Serialization)
            .get(),
        1440
    );
    assert_eq!(
        state.messages[0].critical_path.get(Term::Propagation).get(),
        560
    );
}

#[test]
fn delays_shift_header_and_tail_without_early_frame_delivery() {
    let catalog = catalog();
    let mut value = fixture(&catalog, 2, "ct", 1500);
    delay(&mut value, 1, "zero", "zero");
    delay(&mut value, 2, "d1", "ten");
    delay(&mut value, 3, "d2", "ten");
    value["horizonPs"] = json!("2000");
    let mut session = open(value.clone(), &catalog);
    let state = run(&mut session, 1);
    assert_eq!(state.totals.pending_messages, 1);
    assert!(state.messages[0].state.terminal_ps.is_none());
    assert_eq!(
        state.visits[4].unwrap().upstream_header_at,
        RatioPs::integer(Ps::new(1460))
    );
    assert_eq!(
        state.visits[4].unwrap().upstream_tail_at,
        RatioPs::integer(Ps::new(30180))
    );
    assert_eq!(state.resources[1].totals.tails_received_frames, 0);
    value["horizonPs"] = json!("1000000");
    let mut session = open(value, &catalog);
    let state = run(&mut session, 1);
    assert_eq!(state.messages[0].latency_ps.unwrap().get(), 31620);
    assert_eq!(state.messages[0].critical_path.get(Term::Device).get(), 20);
}

#[test]
fn leading_and_trailing_delays_charge_once() {
    let catalog = catalog();
    let mut value = fixture(&catalog, 1, "sf", 64);
    delay(&mut value, 0, "before", "ten");
    delay(&mut value, 2, "after", "ten");
    let mut session = open(value, &catalog);
    let state = run(&mut session, 1);
    assert_eq!(state.messages[0].latency_ps.unwrap().get(), 1460);
    assert_eq!(state.messages[0].critical_path.get(Term::Device).get(), 20);
    assert_eq!(
        state.messages[0]
            .critical_path
            .get(Term::Serialization)
            .get(),
        1440
    );
}

#[test]
fn leading_delay_on_many_source_frames_uses_separate_start_events() {
    let catalog = catalog();
    let mut value = fixture(&catalog, 1, "sf", 64);
    value["resources"][0]["mtuPayloadBytes"] = json!(46);
    value["workload"]["message"] = json!({"kind":"payload","bytes":460});
    delay(&mut value, 0, "before", "zero");
    let mut session = open(value, &catalog);
    session.step(1).unwrap();
    assert_eq!(session.trace_rows().len(), 1);
    let state = run(&mut session, 1);
    assert!(state.pass);
    assert_eq!(
        session
            .trace_rows()
            .iter()
            .filter(|row| row.action == TraceAction::DelayStart)
            .count(),
        10
    );
}

#[test]
fn metal01_executes_fifty_distinct_delay_actions() {
    let catalog = catalog();
    let mut value = fixture(&catalog, 1, "sf", 1);
    value["resources"] = json!([]);
    value["segments"] = json!([]);
    value["routes"][0]["segments"] = json!([]);
    value["workload"]["message"] = json!({"kind":"raw","bytes":1});
    value["horizonPs"] = json!("2000000000");
    for at in 0..50 {
        delay(
            &mut value,
            at,
            &format!("d{at}"),
            if at < 40 { "fast" } else { "slow" },
        );
    }
    let mut session = open(value, &catalog);
    let state = run(&mut session, 1);
    assert!(state.pass);
    assert_eq!(state.messages[0].latency_ps.unwrap().get(), 1004000000);
    assert_eq!(
        state.messages[0].critical_path.get(Term::Device).get(),
        1004000000
    );
    assert_eq!(state.messages[0].critical_path.get(Term::Queue).get(), 0);
    assert_eq!(
        state.messages[0]
            .critical_path
            .get(Term::Serialization)
            .get(),
        0
    );
    assert_eq!(state.cursor, 101);
    assert!(state.resources.is_empty());
}

#[test]
fn every_chunk_size_and_every_cursor_replays_the_same_real_run() {
    let catalog = catalog();
    let mut value = fixture(&catalog, 2, "ct", 1500);
    burst(&mut value, 3, 100);
    let design = compile(value, &catalog);
    let mut baseline = FrameSession::new(Arc::clone(&design), 0).unwrap();
    let mut states = vec![baseline.snapshot().unwrap()];
    while !matches!(
        baseline.snapshot().unwrap().status,
        RunStatus::AllTerminal | RunStatus::Horizon
    ) {
        baseline.step(1).unwrap();
        states.push(baseline.snapshot().unwrap());
    }
    let expected = baseline.snapshot().unwrap();
    let trace = baseline.trace_rows().to_vec();
    for chunk in 1..=256 {
        let mut session = FrameSession::new(Arc::clone(&design), 0).unwrap();
        assert_eq!(run(&mut session, chunk), expected);
        assert_eq!(session.trace_rows(), trace);
    }
    for state in states {
        assert_eq!(baseline.scrub(state.cursor).unwrap(), state);
        let restored = FrameSession::restore(Arc::clone(&design), 0, &state).unwrap();
        assert_eq!(restored.snapshot().unwrap(), state);
    }
    assert_eq!(baseline.snapshot().unwrap(), expected);
    let mut altered = expected.clone();
    altered.resources[0].totals.offered_frames += 1;
    assert!(FrameSession::restore(design, 0, &altered).is_err());
    assert!(baseline.scrub(expected.cursor + 1).is_err());
}

#[test]
fn due_events_at_horizon_drain_without_exceeding_step_budget() {
    let catalog = catalog();
    let mut value = fixture(&catalog, 1, "sf", 64);
    value["horizonPs"] = json!("1440");
    let mut session = open(value, &catalog);
    loop {
        let step = session.step(1).unwrap();
        assert!(step.processed <= 1);
        if step.status == RunStatus::Horizon {
            break;
        }
    }
    let state = session.snapshot().unwrap();
    assert_eq!(state.messages[0].state.outcome, Outcome::Completed);
    assert_eq!(state.events.len(), 1);
    assert!(matches!(state.events[0].action, EventAction::PortFree(_)));
    assert!(!state.complete);
}

#[test]
fn unused_resources_are_zero_and_sessions_do_not_share_queues() {
    let catalog = catalog();
    let mut value = fixture(&catalog, 2, "sf", 64);
    value["routes"][0]["segments"] = json!(["r0"]);
    let design = compile(value, &catalog);
    let mut left = FrameSession::new(Arc::clone(&design), 0).unwrap();
    let right = FrameSession::new(design, 0).unwrap();
    let state = run(&mut left, 256);
    assert_eq!(state.resources[1].totals, ResourceTotals::default());
    assert_eq!(
        right.snapshot().unwrap().resources[0].totals,
        ResourceTotals::default()
    );
}

#[test]
fn invalid_mode_set_steps_and_event_arithmetic_preserve_prior_state() {
    let catalog = catalog();
    let design = compile(fixture(&catalog, 1, "sf", 64), &catalog);
    assert!(FrameSession::new(Arc::clone(&design), 1).is_err());
    let mut session = FrameSession::new(design, 0).unwrap();
    let before = session.snapshot().unwrap();
    assert!(session.step(0).is_err());
    assert!(session.step(257).is_err());
    assert_eq!(session.snapshot().unwrap(), before);
    let mut catalog = catalog;
    rate(&mut catalog, "source", 999999999999989);
    rate(&mut catalog, "ct", 999999999999967);
    let mut value = fixture(&catalog, 2, "ct", 1500);
    value["workload"]["releasePs"] = json!("3000000000000000");
    value["horizonPs"] = json!("3600000000000000");
    let mut session = open(value, &catalog);
    session.step(1).unwrap();
    let before = session.snapshot().unwrap();
    assert!(session.step(1).is_err());
    assert_eq!(session.snapshot().unwrap(), before);
}

fn fan_in(catalog: &PhysicsCatalog, count: usize, interval: u64) -> Value {
    let mut value = fixture(catalog, 1, "sf", 1500);
    value["horizonPs"] = json!("2000000000");
    value["nodes"] = json!([{"id":"hub","device":{"kind":"endpoint"}},{"id":"sink","device":{"kind":"endpoint"}}]);
    value["resources"] = json!([{"kind":"ethernetEgress","id":"shared","ownerNode":"hub","port":"out","profileId":"sf","mtuPayloadBytes":1500,"queue":{"capacityBytes":4500,"maxFrames":3}}]);
    value["segments"] = json!([{"kind":"wire","id":"shared","from":"hub","to":"sink","resourceId":"shared","geometryId":"g","medium":"vacuum"}]);
    value["routes"] = json!([]);
    value["pathSets"][0]["bindings"] = json!([]);
    let mut sources = Vec::new();
    for at in 0..count {
        let node = format!("n{at:03}");
        let resource = format!("src{at:03}");
        let route = format!("route{at:03}");
        value["nodes"]
            .as_array_mut()
            .unwrap()
            .push(json!({"id":node,"device":{"kind":"endpoint"}}));
        value["resources"].as_array_mut().unwrap().push(json!({"kind":"ethernetEgress","id":resource,"ownerNode":node,"port":"out","profileId":"source","mtuPayloadBytes":1500,"queue":{"capacityBytes":0,"maxFrames":0}}));
        value["segments"].as_array_mut().unwrap().push(json!({"kind":"wire","id":resource,"from":node,"to":"hub","resourceId":resource,"geometryId":"g","medium":"vacuum"}));
        value["routes"]
            .as_array_mut()
            .unwrap()
            .push(json!({"id":route,"segments":[resource,"shared"]}));
        value["pathSets"][0]["bindings"]
            .as_array_mut()
            .unwrap()
            .push(json!({"slot":route,"routeId":route}));
        sources.push(json!({"id":node,"routeSlot":route,"count":1,"message":{"kind":"ethernetFrame","bytes":1500},"firstReleasePs":(at as u64*interval).to_string(),"intervalPs":"0"}));
    }
    value["workload"] = json!({"kind":"burst","sources":sources});
    value
}

#[test]
fn one_hundred_distinct_sources_share_one_finite_egress() {
    let mut catalog = catalog();
    rate(&mut catalog, "sf", 1000000000);
    for (count, interval, drops) in [(100, 0, 96), (4, 0, 0), (100, 12160000, 0)] {
        let mut session = open(fan_in(&catalog, count, interval), &catalog);
        let state = run(&mut session, 1);
        let shared = &state
            .resources
            .iter()
            .find(|row| row.resource_id.as_str() == "shared")
            .unwrap()
            .totals;
        assert_eq!(shared.offered_frames, count as u64);
        assert_eq!(shared.dropped_frames, drops);
        assert_eq!(state.totals.failed_messages, drops);
        assert_eq!(
            state
                .resources
                .iter()
                .filter(|row| row.resource_id.as_str().starts_with("src"))
                .map(|row| row.totals.tails_received_frames)
                .sum::<u64>(),
            count as u64
        );
        if drops > 0 {
            let first_drop = session
                .trace_rows()
                .iter()
                .position(|row| matches!(row.action, TraceAction::Dropped(_)))
                .unwrap();
            assert!(
                session
                    .trace_rows()
                    .range(first_drop + 1..session.trace_rows().len())
                    .any(|row| row.action == TraceAction::ReceiveTail && row.message_index == 99)
            );
            assert!(
                session
                    .trace_rows()
                    .iter()
                    .any(|row| row.queue == Some((4500, 3)))
            );
        }
    }
}

#[test]
fn unequal_fractional_header_and_tail_can_have_one_integer_ceiling() {
    let mut catalog = catalog();
    rate(&mut catalog, "source", 1000000000000000);
    rate(&mut catalog, "ct", 1000000000000000);
    if let HardwareProfile::EthernetPort { forward, .. } = &mut catalog.profiles[2] {
        *forward = EthernetForward::CutThrough {
            header_read_bytes: 14,
        };
    }
    let mut value = fixture(&catalog, 2, "ct", 64);
    delay(&mut value, 1, "d0", "zero");
    delay(&mut value, 2, "d1", "ten");
    let mut session = open(value, &catalog);
    let state = run(&mut session, 1);
    assert!(state.pass);
    let visit = state.visits[3].unwrap();
    assert_eq!(visit.upstream_header_at, RatioPs::new(1272, 125).unwrap());
    assert_eq!(visit.upstream_tail_at, RatioPs::new(1322, 125).unwrap());
    assert_eq!(
        visit.upstream_header_at.ceil().unwrap(),
        visit.upstream_tail_at.ceil().unwrap()
    );
    assert_ne!(visit.upstream_header_at, visit.upstream_tail_at);
    assert_eq!(state.messages[0].latency_ps.unwrap().get(), 12);
    assert_eq!(state.resources[1].totals.offered_frames, 1);
    let starts: Vec<_> = session
        .trace_rows()
        .iter()
        .filter(|row| row.action == TraceAction::TransmitStart)
        .map(|row| row.time_ps.get())
        .collect();
    assert_eq!(starts, [0, 11]);
}

#[test]
fn compiled_fixed_geometry_and_delay_terms_are_charged_once() {
    let mut catalog = catalog();
    if let HardwareProfile::EthernetPort { fixed_ps, .. } = &mut catalog.profiles[0] {
        *fixed_ps = Ps::new(7);
    }
    let mut value = fixture(&catalog, 1, "sf", 64);
    value["distances"] = json!([{"kind":"literal","id":"d","distanceUm":0}]);
    value["geometries"][0] = json!({"kind":"satelliteChain","id":"g","distanceId":"d","altitudeMm":1000,"links":1,"zigzagPpm":1000000,"forwardPsPerSatellite":"3"});
    delay(&mut value, 0, "before", "ten");
    delay(&mut value, 2, "after", "ten");
    let mut session = open(value, &catalog);
    let state = run(&mut session, 1);
    assert_eq!(state.messages[0].latency_ps.unwrap().get(), 8145);
    assert_eq!(state.messages[0].critical_path.get(Term::Device).get(), 27);
    assert_eq!(
        state.messages[0].critical_path.get(Term::Switching).get(),
        6
    );
    assert_eq!(
        state.messages[0].critical_path.get(Term::Propagation).get(),
        6672
    );
    assert_eq!(
        state.messages[0]
            .critical_path
            .get(Term::Serialization)
            .get(),
        1440
    );
}

#[test]
fn pcie_uses_exact_coding_rate_for_tail_and_partial_wire_bits() {
    let catalog = catalog();
    let mut value = fixture(&catalog, 1, "sf", 128);
    raw(&mut value);
    value["resources"][0]["kind"] = json!("pcieEgress");
    value["resources"][0]["profileId"] = json!("pcie");
    value["resources"][0]["lanes"] = json!(16);
    value["segments"][0]["kind"] = json!("bus");
    value["segments"][0]
        .as_object_mut()
        .unwrap()
        .remove("geometryId");
    value["segments"][0]
        .as_object_mut()
        .unwrap()
        .remove("medium");
    value["horizonPs"] = json!("1000");
    let mut session = open(value.clone(), &catalog);
    let state = run(&mut session, 1);
    assert_eq!(
        state.resources[0].totals.wire_occupancy_bits_in_service,
        504
    );
    assert_eq!(
        state.visits[0].unwrap().tx_tail_at,
        Some(RatioPs::new(8125, 4).unwrap())
    );
    value["horizonPs"] = json!("10000");
    let mut session = open(value, &catalog);
    let state = run(&mut session, 1);
    assert_eq!(state.messages[0].latency_ps.unwrap().get(), 2032);
    assert_eq!(
        state.resources[0].totals.wire_occupancy_bits_completed,
        1024
    );
}

#[test]
fn trace_count_is_checked_before_dynamic_state_and_bulk_mode_rejects() {
    let catalog = catalog();
    let mut value = fixture(&catalog, 128, "sf", 64);
    burst(&mut value, 1024, 0);
    let design = compile(value, &catalog);
    assert!(FrameSession::new(design, 0).is_err());
    let mut value = fixture(&catalog, 1, "sf", 64);
    value["pathSets"][0]["bindings"] = json!([]);
    value["workload"] = json!({"kind":"pipeline","stages":[{"id":"only","compute":{"kind":"fixed","durationPs":"1"}}],"microbatches":1,"firstReleasePs":"0"});
    assert!(FrameSession::new(compile(value, &catalog), 0).is_err());
}

#[test]
fn cut_through_reserves_the_whole_mac_frame_before_the_tail_arrives() {
    let catalog = catalog();
    for (count, capacity, expected) in
        [(2, 1499, DropCause::QueueBytes), (3, 1500, DropCause::Both)]
    {
        let mut value = fan_in(&catalog, count, 0);
        value["resources"][0]["profileId"] = json!("ct");
        value["resources"][0]["queue"] =
            json!({"capacityBytes":capacity,"maxFrames":if count==2{8}else{1}});
        let mut session = open(value, &catalog);
        let mut drop_state = None;
        loop {
            session.step(1).unwrap();
            let state = session.snapshot().unwrap();
            if state.totals.failed_messages > 0 && drop_state.is_none() {
                drop_state = Some(state.clone());
            }
            if state.complete {
                break;
            }
        }
        let dropped = drop_state.unwrap();
        assert_eq!(dropped.time_ps.get(), 1440);
        assert_eq!(dropped.messages[count - 1].state.cause.unwrap().1, expected);
        assert!(
            dropped
                .resources
                .iter()
                .filter(|row| row.resource_id.as_str().starts_with("src"))
                .all(|row| row.totals.tails_received_frames == 0)
        );
        if count == 3 {
            assert_eq!(dropped.resources[0].totals.queued_reservation_bytes, 1500);
        }
        let state = session.snapshot().unwrap();
        assert_eq!(
            state
                .resources
                .iter()
                .filter(|row| row.resource_id.as_str().starts_with("src"))
                .map(|row| row.totals.tails_received_frames)
                .sum::<u64>(),
            count as u64
        );
    }
}

#[test]
fn source_payload_padding_and_splitting_are_not_repeated_at_later_ports() {
    let catalog = catalog();
    let mut value = fixture(&catalog, 2, "sf", 64);
    value["workload"]["message"] = json!({"kind":"payload","bytes":1501});
    let mut session = open(value, &catalog);
    let state = run(&mut session, 1);
    assert!(state.pass);
    assert_eq!(state.totals.logical_payload_bytes, 1501);
    assert_eq!(state.totals.logical_complete_frame_bytes, 0);
    assert_eq!(state.frames.len(), 2);
    for row in state.resources {
        assert_eq!(row.totals.offered_frames, 2);
        assert_eq!(row.totals.tails_received_bytes, 1582);
        assert_eq!(row.totals.wire_occupancy_bits_completed, 12976);
    }
}

#[test]
fn pending_horizon_restore_keeps_waiting_and_future_event_order() {
    let catalog = catalog();
    let mut value = fixture(&catalog, 1, "sf", 1500);
    value["horizonPs"] = json!("100");
    burst(&mut value, 3, 0);
    let design = compile(value, &catalog);
    let mut session = FrameSession::new(Arc::clone(&design), 0).unwrap();
    let state = run(&mut session, 1);
    assert_eq!(state.resources[0].waiting.len(), 2);
    assert_eq!(state.resources[0].totals.queued_reservation_bytes, 3000);
    assert_eq!(state.messages[1].critical_path.get(Term::Queue).get(), 100);
    assert_eq!(
        FrameSession::restore(design, 0, &state)
            .unwrap()
            .snapshot()
            .unwrap(),
        state
    );
    assert_eq!(session.scrub(state.cursor).unwrap(), state);
}

#[test]
fn an_intervening_delay_retains_its_tail_after_header_progress_and_loss() {
    let catalog = catalog();
    let mut value = fan_in(&catalog, 2, 0);
    value["resources"][0]["profileId"] = json!("ct");
    value["resources"][0]["queue"] = json!({"capacityBytes":0,"maxFrames":0});
    for at in 0..2 {
        let name = format!("delay{at}");
        value["segments"].as_array_mut().unwrap().push(json!({"kind":"delay","id":name,"from":"hub","to":"hub","delay":{"kind":"device","profileId":"ten"}}));
        value["routes"][at]["segments"]
            .as_array_mut()
            .unwrap()
            .insert(1, json!(name));
    }
    value["horizonPs"] = json!("2000");
    let mut session = open(value, &catalog);
    let state = run(&mut session, 1);
    assert_eq!(state.totals.failed_messages, 1);
    assert_eq!(state.visits[1].unwrap().phase, VisitPhase::Delay);
    assert_eq!(state.visits[4].unwrap().phase, VisitPhase::Delay);
    assert!(
        state
            .events
            .iter()
            .any(|event| event.action == EventAction::DelayComplete(4)
                && event.time_ps.get() == 30170)
    );
    assert_eq!(state.resources[0].totals.offered_frames, 2);
    assert_eq!(
        session
            .trace_rows()
            .iter()
            .filter(|row| row.action == TraceAction::DelayStart)
            .count(),
        2
    );
    assert_eq!(
        session
            .trace_rows()
            .iter()
            .filter(|row| row.action == TraceAction::DelayComplete)
            .count(),
        0
    );
}

#[test]
fn private_replay_rejects_another_design_with_equal_physical_work() {
    let catalog = catalog();
    let mut value = fixture(&catalog, 1, "sf", 64);
    let first = compile(value.clone(), &catalog);
    let mut session = FrameSession::new(Arc::clone(&first), 0).unwrap();
    let state = run(&mut session, 256);
    value["controls"] = json!([{"kind":"profile","id":"unused","target":{"kind":"resource","resourceId":"r0"},"allowedProfileIds":["source"]}]);
    let second = compile(value, &catalog);
    let mut other = FrameSession::new(Arc::clone(&second), 0).unwrap();
    let other_state = run(&mut other, 256);
    assert_eq!(state.frames, other_state.frames);
    assert_eq!(state.visits, other_state.visits);
    assert_eq!(state.resources, other_state.resources);
    assert_eq!(session.trace_rows(), other.trace_rows());
    assert_ne!(state.design_digest, other_state.design_digest);
    assert!(FrameSession::restore(second, 0, &state).is_err());
    assert_eq!(
        FrameSession::restore(first, 0, &state)
            .unwrap()
            .snapshot()
            .unwrap(),
        state
    );
}

#[test]
fn frame_events_allocate_only_for_bounded_array_growth() {
    let (path_row_bytes, trace_row_bytes) = FrameSession::history_row_bytes_for_test();
    // The growth unit is 1024 rows. Both row types must keep its spare data
    // within the unchanged 64 KiB bound on every compiled target.
    for row_bytes in [path_row_bytes, trace_row_bytes] {
        assert!(row_bytes > 0 && row_bytes <= 64);
        assert!(1023 * row_bytes <= 65_536);
    }
    let catalog = catalog();
    let mut queued = fixture(&catalog, 2, "ct", 64);
    queued["workload"]["message"] = json!({"kind":"payload","bytes":1501});
    burst(&mut queued, 4, 0);
    let mut rtt = fixture(&catalog, 2, "ct", 64);
    rtt["workload"] = json!({"kind":"rtt","requestSlot":"forward","responseSlot":"forward","request":{"kind":"payload","bytes":1501},"response":{"kind":"payload","bytes":47},"replyDelayPs":"10","releasePs":"0"});
    let mut delayed = fixture(&catalog, 1, "sf", 64);
    delayed["resources"][0]["mtuPayloadBytes"] = json!(46);
    delayed["workload"]["message"] = json!({"kind":"payload","bytes":460});
    delay(&mut delayed, 0, "start", "zero");
    let cases = [queued, rtt, delayed, fan_in(&catalog, 100, 0)];
    for value in cases {
        let design = compile(value, &catalog);
        let mut session = FrameSession::new(Arc::clone(&design), 0).unwrap();
        let mut growing_events = 0;
        let mut fixed_events = 0;
        loop {
            let before = session.storage_for_test();
            ALLOCATION_COUNT.with(|count| count.set(0));
            COUNT_ACTIVE.with(|active| active.set(true));
            let step = session.step(1).unwrap();
            COUNT_ACTIVE.with(|active| active.set(false));
            let allocations = ALLOCATION_COUNT.with(|count| count.get());
            let after = session.storage_for_test();
            let mut grown = 0;
            for ((name, _, old_capacity), (next_name, used, capacity)) in before.iter().zip(&after)
            {
                assert_eq!(name, next_name);
                if old_capacity != capacity {
                    assert!(
                        ["paths", "trace", "heap"].contains(name),
                        "Unexpected storage growth: {name}"
                    );
                    assert!(capacity > old_capacity);
                    assert!(
                        *capacity - *used <= 65_536,
                        "Too much spare storage for {name}"
                    );
                    grown += if ["paths", "trace"].contains(name) {
                        let row_bytes = if *name == "trace" {
                            FrameSession::history_row_bytes_for_test().1
                        } else {
                            FrameSession::history_row_bytes_for_test().0
                        };
                        // Each new page and its pointer-table reserve are fallible.
                        (capacity / row_bytes).div_ceil(16)
                            - (old_capacity / row_bytes).div_ceil(16)
                            + 1
                    } else {
                        1
                    };
                }
            }
            assert_eq!(
                allocations, grown,
                "Only changed path, trace or heap buffers may allocate."
            );
            if grown == 0 {
                fixed_events += 1;
            } else {
                growing_events += 1;
            }
            if matches!(step.status, RunStatus::AllTerminal | RunStatus::Horizon) {
                break;
            }
        }
        assert!(growing_events > 0);
        assert!(fixed_events > 0);
        assert!(session.snapshot().unwrap().complete);
    }
}

#[test]
fn command_fork_shares_visit_storage_and_only_copies_changed_rows() {
    let catalog = catalog();
    let mut value = fixture(&catalog, 32, "sf", 64);
    burst(&mut value, 32, 0);
    let design = compile(value, &catalog);
    let accepted = FrameSession::new(design, 0).unwrap();
    let before = accepted.snapshot().unwrap();
    let mut candidate = accepted.fork_command().unwrap();
    let ((shared, pages), shared_indexes) = accepted.shared_storage_for_test(&candidate);
    assert!(pages > 1);
    assert_eq!(shared, pages);
    assert!(shared_indexes);
    assert_eq!(candidate.snapshot().unwrap(), before);
    candidate.step(1).unwrap();
    let ((shared, after_pages), shared_indexes) = accepted.shared_storage_for_test(&candidate);
    assert_eq!(pages, after_pages);
    assert!(shared > 0 && shared < pages);
    assert!(shared_indexes);
    assert_eq!(accepted.snapshot().unwrap(), before);
    assert_eq!(candidate.snapshot().unwrap().cursor, 1);

    // Both handles remain usable after they no longer own the same visit pages.
    let mut accepted = accepted;
    accepted.step(1).unwrap();
    assert_eq!(accepted.snapshot().unwrap(), candidate.snapshot().unwrap());
    let expected = run(&mut accepted, 256);
    assert_eq!(run(&mut candidate, 1), expected);
    assert_eq!(accepted.trace_rows(), candidate.trace_rows());
}

#[test]
fn visit_copy_failure_before_and_after_candidate_work_keeps_accepted_state() {
    let catalog = catalog();
    let mut value = fixture(&catalog, 32, "sf", 64);
    burst(&mut value, 32, 0);
    let design = compile(value, &catalog);
    for copies in [0, 1, 2, 3] {
        let mut accepted = FrameSession::new(Arc::clone(&design), 0).unwrap();
        accepted.step(1).unwrap();
        let mut control = accepted.fork_command().unwrap();
        let before = accepted.snapshot().unwrap();
        let before_trace = accepted.trace_rows().to_vec();
        let mut candidate = accepted.fork_command().unwrap();
        let failure = fork::with_allocation_failure(copies, || candidate.step(256)).unwrap_err();
        assert_eq!(failure.message, "Command storage is unavailable.");
        let candidate_state = candidate.snapshot().unwrap();
        if copies < 3 {
            assert_eq!(candidate_state, before);
        } else {
            assert!(
                candidate_state.cursor > before.cursor
                    && candidate_state.cursor < before.cursor + 256
            );
        }
        assert_eq!(accepted.snapshot().unwrap(), before);
        assert_eq!(accepted.trace_rows(), before_trace);
        drop(candidate);
        accepted.step(1).unwrap();
        control.step(1).unwrap();
        assert_eq!(accepted.snapshot().unwrap(), control.snapshot().unwrap());
        assert_eq!(run(&mut accepted, 256), run(&mut control, 256));
        assert_eq!(accepted.trace_rows(), control.trace_rows());
    }
}

#[test]
fn deepest_rtt_routes_use_a_bounded_iterative_observation_walk() {
    let catalog = catalog();
    let mut value = fixture(&catalog, 128, "ct", 1500);
    value["workload"] = json!({"kind":"rtt","requestSlot":"forward","responseSlot":"forward","request":{"kind":"ethernetFrame","bytes":1500},"response":{"kind":"payload","bytes":0},"replyDelayPs":"0","releasePs":"0"});
    let design = compile(value, &catalog);
    let mut session = FrameSession::new(Arc::clone(&design), 0).unwrap();
    let state = run(&mut session, 256);
    assert!(state.pass);
    assert_eq!(state.messages[0].latency_ps.unwrap().get(), 397360);
    assert_eq!(
        state.messages[0].critical_path.total().unwrap().get(),
        397360
    );
    assert_eq!(session.scrub(state.cursor).unwrap(), state);
    assert_eq!(
        FrameSession::restore(design, 0, &state)
            .unwrap()
            .snapshot()
            .unwrap(),
        state
    );
}

#[test]
fn maximum_frame_rtt_observes_distinct_tails_with_shared_request_history() {
    let catalog = catalog();
    let mut value = fixture(&catalog, 2, "sf", 64);
    for resource in value["resources"].as_array_mut().unwrap() {
        resource["mtuPayloadBytes"] = json!(46);
        resource["queue"] = json!({"capacityBytes":524288,"maxFrames":4096});
    }
    // Each leg has 4096 padded 64-byte MAC frames. Tail service is 1440 ps;
    // port occupancy is 1680 ps. Two hops finish a leg at 4095*1680 + 2880 ps.
    value["workload"] = json!({"kind":"rtt","requestSlot":"forward","responseSlot":"forward","request":{"kind":"payload","bytes":188416},"response":{"kind":"payload","bytes":188416},"replyDelayPs":"0","releasePs":"0"});
    let mut session = open(value, &catalog);
    loop {
        let step = session.step(256).unwrap();
        if step.status == RunStatus::AllTerminal {
            break;
        }
        assert!(step.processed > 0);
        assert_ne!(step.status, RunStatus::Horizon);
    }
    let state = session.snapshot().unwrap();
    assert!(state.pass);
    assert_eq!(state.frames.len(), 8192);
    assert_eq!(state.visits.len(), 16384);
    assert_eq!(state.messages[0].latency_ps.unwrap().get(), 13_764_960);
    assert_eq!(
        state.messages[0].critical_path.total().unwrap().get(),
        13_764_960
    );
    assert_eq!(state.totals.logical_payload_bytes, 376832);
    for (at, frame) in state.frames.iter().enumerate() {
        let leg_base = if at < 4096 { 0 } else { 6_882_480 };
        let expected = leg_base + (at % 4096) as u64 * 1680 + 2880;
        assert_eq!(frame.outcome, FrameOutcome::Delivered);
        assert_eq!(frame.terminal_ps.unwrap().get(), expected);
        assert_eq!(state.frame_paths[at].total().unwrap().get(), expected);
    }
    for resource in &state.resources {
        assert_eq!(resource.totals.dropped_frames, 0);
        assert_eq!(resource.totals.tails_received_frames, 8192);
        assert_eq!(resource.totals.wire_occupancy_bits_completed, 5_505_024);
    }
}

#[test]
fn shared_history_keeps_exact_order_and_owns_only_changed_tail_pages() {
    let catalog = catalog();
    let mut value = fixture(&catalog, 2, "sf", 64);
    burst(&mut value, 32, 0);
    let design = compile(value, &catalog);
    let mut accepted = FrameSession::new(design, 0).unwrap();
    accepted.step(17).unwrap();
    let before = accepted.snapshot().unwrap();
    let before_trace = accepted.trace_rows().to_vec();
    let mut candidate = accepted.fork_command().unwrap();
    for (shared, total) in [
        accepted.shared_history_for_test(&candidate).0,
        accepted.shared_history_for_test(&candidate).1,
    ] {
        assert!(total > 1);
        assert_eq!(shared, total);
    }
    candidate.step(32).unwrap();
    for (shared, total) in [
        accepted.shared_history_for_test(&candidate).0,
        accepted.shared_history_for_test(&candidate).1,
    ] {
        assert!(shared > 0 && shared < total);
    }
    assert_eq!(accepted.snapshot().unwrap(), before);
    assert_eq!(accepted.trace_rows(), before_trace);
    accepted.step(32).unwrap();
    assert_eq!(accepted.snapshot().unwrap(), candidate.snapshot().unwrap());
    assert_eq!(accepted.trace_rows(), candidate.trace_rows());
    let rows = accepted.trace_rows();
    let owned = rows.to_vec();
    let slice = TraceRows::Slice(&owned);
    for start in 0..=rows.len() {
        for end in start..=rows.len() {
            assert_eq!(
                rows.range(start..end).collect::<Vec<_>>(),
                owned[start..end].iter().collect::<Vec<_>>()
            );
        }
    }
    assert_eq!(rows, slice);
    assert_eq!(
        rows.iter().rev().copied().collect::<Vec<_>>(),
        owned.iter().rev().copied().collect::<Vec<_>>()
    );
    for cursor in 0..=before.cursor + 2 {
        assert_eq!(
            rows.partition_point(|row| row.cursor <= cursor),
            owned.partition_point(|row| row.cursor <= cursor)
        );
    }
    assert!(rows.get(rows.len()).is_none());
    let state = run(&mut accepted, 256);
    assert_eq!(run(&mut candidate, 1), state);
    assert_eq!(accepted.trace_rows(), candidate.trace_rows());
}

#[test]
fn partial_history_page_allocation_failure_keeps_rows_and_allows_retry() {
    let catalog = catalog();
    let mut value = fixture(&catalog, 4, "sf", 64);
    burst(&mut value, 32, 0);
    let design = compile(value, &catalog);
    // The first event needs a visit page plus new path and trace pages. These
    // faults stop inside both page groups, after some storage is allocated.
    for after in [2, 8, 70, 100] {
        let mut accepted = FrameSession::new(Arc::clone(&design), 0).unwrap();
        let before = accepted.snapshot().unwrap();
        let mut candidate = accepted.fork_command().unwrap();
        let failure = fork::with_allocation_failure(after, || candidate.step(1)).unwrap_err();
        assert_eq!(failure.message, "Command storage is unavailable.");
        assert_eq!(candidate.snapshot().unwrap(), before);
        assert_eq!(accepted.snapshot().unwrap(), before);
        assert_eq!(accepted.trace_rows().len(), 0);
        assert_eq!(candidate.trace_rows().len(), 0);
        candidate.step(1).unwrap();
        accepted.step(1).unwrap();
        assert_eq!(candidate.snapshot().unwrap(), accepted.snapshot().unwrap());
        assert_eq!(candidate.trace_rows(), accepted.trace_rows());
        assert_eq!(run(&mut candidate, 7), run(&mut accepted, 256));
        assert_eq!(candidate.trace_rows(), accepted.trace_rows());
    }
}
