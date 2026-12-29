#![cfg(feature = "labs")]
//! Actual event execution through the private selected-design factory.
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
#[path = "../src/labs/path/alpha_cost.rs"]
mod alpha_cost;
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
#[path = "../src/labs/path/runtime_alpha.rs"]
mod runtime_alpha;
#[path = "../../content/src/path/validate_workload.rs"]
mod workload;
use alpha_cost::{PathTimingTerms, Term};
use compile_design::{CompiledDesign, compile_abstract_design};
use compile_geometry as geometry;
use runtime_alpha::*;

fn catalog(rate: u64) -> PhysicsCatalog {
    let mut value: Value = serde_json::from_str(include_str!(
        "../../../packages/content/catalog/physics.json"
    ))
    .unwrap();
    value["profiles"] = json!([
        {"kind":"rawPort","id":"raw.port","rateBps":rate*8,"fixedPs":"0"},
        {"kind":"rawPort","id":"raw.slow","rateBps":400_000_000_000_u64,"fixedPs":"0"},
        {"kind":"deviceDelay","id":"delay.five","fixedPs":"5"},
        {"kind":"gpu","id":"gpu.test","hbmCapacityBytes":80_000_000_000_u64,"hbmBytesPerSecond":3_350_000_000_000_u64,
         "peerBytesPerSecond":rate,"peerTotalBytesPerSecond":rate*2,"transferFixedPs":"0",
         "precisions":[{"precision":"bf16","operationsPerSecond":1_000_000_000_000_u64}]}
    ]);
    PhysicsCatalog::parse_json(&value.to_string()).unwrap()
}

fn ring(catalog: &PhysicsCatalog, size: usize, bytes: u64, alpha: u64) -> Value {
    let mut resources = Vec::new();
    let mut segments = Vec::new();
    let mut routes = Vec::new();
    let mut bindings = Vec::new();
    let mut edges = Vec::new();
    for from in 0..size {
        let to = (from + 1) % size;
        resources.push(json!({"kind":"rawEgress","id":format!("r{from}"),"ownerNode":format!("g{from}"),"port":"out","profileId":"raw.port","queue":{"capacityBytes":0,"maxFrames":0}}));
        segments.push(json!({"kind":"wire","id":format!("s{from}"),"from":format!("g{from}"),"to":format!("g{to}"),"resourceId":format!("r{from}"),"geometryId":"length","medium":"vacuum"}));
        routes.push(json!({"id":format!("route{from}"),"segments":[format!("s{from}")]}));
        bindings.push(json!({"slot":format!("slot{from}"),"routeId":format!("route{from}")}));
        edges.push(json!({"fromNode":format!("g{from}"),"toNode":format!("g{to}"),"routeSlot":format!("slot{from}")}));
    }
    let ids: Vec<_> = (0..size).map(|n| format!("g{n}")).collect();
    json!({"kind":"path","schema":1,"physics":{"version":catalog.version,"sha256":physics_catalog_hash(catalog).unwrap()},
        "horizonPs":"3600000000000000","nodes":ids.iter().map(|id|json!({"id":id,"device":{"kind":"gpu","profileId":"gpu.test"}})).collect::<Vec<_>>(),
        "distances":[],"geometries":[{"kind":"length","id":"length","lengthUm":0}],
        "resources":resources,"segments":segments,"routes":routes,"pathSets":[{"id":"set","bindings":bindings}],
        "workload":{"kind":"allReduce","collective":{"participants":ids,"tensorBytes":bytes,
            "links":{"kind":"ring","order":ids,"edges":edges,"alphaPs":alpha.to_string()}},"releasePs":"0"},"controls":[]})
}

fn pipeline(catalog: &PhysicsCatalog, batches: u64, durations: &[u64]) -> Value {
    let mut value = ring(catalog, durations.len().max(2), 2, 0);
    let mut stages = Vec::new();
    let mut bindings = Vec::new();
    for (at, duration) in durations.iter().enumerate() {
        let mut stage = json!({"id":format!("stage{at}"),"compute":{"kind":"fixed","durationPs":duration.to_string()}});
        if at + 1 < durations.len() {
            stage["output"] = json!({"routeSlot":format!("slot{at}"),"bytes":1});
            bindings.push(json!({"slot":format!("slot{at}"),"routeId":format!("route{at}")}));
        }
        stages.push(stage);
    }
    value["pathSets"][0]["bindings"] = json!(bindings);
    value["workload"] =
        json!({"kind":"pipeline","microbatches":batches,"firstReleasePs":"0","stages":stages});
    value
}

fn add_slow_hop(value: &mut Value, from: usize) {
    let target = value["segments"][from]["to"].clone();
    let nic = format!("nic{from}");
    let resource = format!("net{from}");
    let segment = format!("wire{from}");
    value["segments"][from]["to"] = json!(nic);
    value["nodes"]
        .as_array_mut()
        .unwrap()
        .push(json!({"id":nic,"device":{"kind":"nic"}}));
    value["resources"].as_array_mut().unwrap().push(json!({"kind":"rawEgress","id":resource,
        "ownerNode":nic,"port":"out","profileId":"raw.slow","queue":{"capacityBytes":0,"maxFrames":0}}));
    value["segments"]
        .as_array_mut()
        .unwrap()
        .push(json!({"kind":"wire","id":segment,
        "from":nic,"to":target,"resourceId":resource,"geometryId":"length","medium":"vacuum"}));
    value["routes"][from]["segments"]
        .as_array_mut()
        .unwrap()
        .push(json!(segment));
}
fn design(value: Value, catalog: &PhysicsCatalog) -> Arc<CompiledDesign> {
    let source: PathSpec = serde_json::from_value(value).unwrap();
    let selected: PathSelection = serde_json::from_value(json!({"controls":[]})).unwrap();
    Arc::new(compile_abstract_design(&source, &selected, catalog).unwrap())
}
fn run(design: Arc<CompiledDesign>, chunk: u16) -> AlphaSession {
    let mut session = AlphaSession::new(design, 0).unwrap();
    loop {
        let step = session.step(chunk).unwrap();
        assert!(step.processed <= chunk);
        assert!(step.trace_count <= usize::from(step.processed) * 4);
        if matches!(step.status, RunStatus::AllTerminal | RunStatus::Horizon) {
            break;
        }
    }
    session
}
fn laws(snapshot: &AlphaSnapshot) {
    for row in &snapshot.resources {
        assert!(
            row.completed_transfers <= row.started_transfers
                && row.started_transfers <= row.planned_transfers
        );
        assert!(row.completed_bytes <= row.started_bytes && row.started_bytes <= row.planned_bytes);
        assert!(
            !row.completed_service_ps
                .checked_cmp(row.planned_service_ps)
                .unwrap()
                .is_gt()
        );
    }
    for row in &snapshot.messages {
        if let Some(latency) = row.latency_ps {
            assert_eq!(row.critical_path.total().unwrap(), latency);
        } else {
            assert_eq!(row.state.terminal_ps, None);
        }
    }
    for event in &snapshot.events {
        assert_eq!(event.time_ps, event.exact_time.ceil().unwrap());
    }
    assert!(snapshot.events.windows(2).all(|rows| rows[0] < rows[1]));
}

#[test]
fn eight_gpu_ring_executes_exact_phases_and_real_resource_work() {
    let physics = catalog(450_000_000_000);
    let compiled = design(ring(&physics, 8, 1_000_000_000, 3_000_000), &physics);
    let session = run(compiled, 256);
    let final_state = session.snapshot().unwrap();
    assert_eq!(final_state.status, RunStatus::AllTerminal);
    assert_eq!(final_state.time_ps.get(), 3_930_888_889);
    assert_eq!(final_state.cursor, 253); // One release and two events for each of126 tasks.
    assert_eq!(
        final_state.messages[0].critical_path.get(Term::Setup).get(),
        42_000_000
    );
    assert_eq!(
        final_state.messages[0]
            .critical_path
            .get(Term::Serialization)
            .get(),
        3_888_888_889
    );
    assert!(final_state.events.is_empty());
    for resource in &final_state.resources {
        assert_eq!(resource.completed_transfers, 14);
        assert_eq!(resource.completed_bytes, 1_750_000_000);
        assert_eq!(
            resource.completed_service_ps,
            RatioPs::new(35_000_000_000, 9).unwrap()
        );
    }
    assert_eq!(
        session
            .trace()
            .iter()
            .filter(|row| row.action == TraceAction::CollectivePhaseStart)
            .count(),
        14
    );
    assert_eq!(
        session
            .trace()
            .iter()
            .filter(|row| row.action == TraceAction::CollectivePhaseComplete)
            .count(),
        14
    );
    laws(&final_state);
}

#[test]
fn exact_fractions_cross_phases_without_per_phase_rounding() {
    let physics = catalog(3_000_000_000_000);
    let mut value = ring(&physics, 2, 2, 0);
    value["workload"]["releasePs"] = json!("7");
    let compiled = design(value, &physics);
    let mut session = AlphaSession::new(compiled, 0).unwrap();
    loop {
        let step = session.step(1).unwrap();
        laws(&session.snapshot().unwrap());
        if step.status == RunStatus::AllTerminal {
            break;
        }
    }
    let state = session.snapshot().unwrap();
    assert_eq!(state.time_ps.get(), 8);
    assert_eq!(state.messages[0].latency_ps.unwrap().get(), 1);
    assert_eq!(
        state.messages[0]
            .critical_path
            .get(Term::Serialization)
            .get(),
        1
    );
    assert_eq!(
        state.tasks.last().unwrap().state.finish_at,
        Some(RatioPs::new(23, 3).unwrap())
    );
}

#[test]
fn chunks_preserve_every_event_trace_and_final_state() {
    let physics = catalog(3_000_000_000_000);
    let compiled = design(ring(&physics, 3, 3, 1), &physics);
    let expected = run(Arc::clone(&compiled), 256);
    for chunk in [1, 2, 17, 255, 256] {
        let session = run(Arc::clone(&compiled), chunk);
        assert_eq!(session.snapshot().unwrap(), expected.snapshot().unwrap());
        assert_eq!(session.trace(), expected.trace());
    }
}

#[test]
fn horizon_retains_exact_future_work_and_no_successful_latency() {
    let physics = catalog(1_000_000_000_000);
    let mut value = pipeline(&physics, 2, &[10]);
    value["horizonPs"] = json!("5");
    let session = run(design(value, &physics), 256);
    let state = session.snapshot().unwrap();
    assert_eq!(state.status, RunStatus::Horizon);
    assert_eq!(state.time_ps.get(), 5);
    assert_eq!(state.tasks[0].state.status, TaskStatus::Running);
    assert_eq!(state.tasks[1].state.status, TaskStatus::Blocked);
    for message in &state.messages {
        assert!(message.state.released);
        assert_eq!(message.latency_ps, None);
        assert_eq!(message.critical_path.get(Term::Compute).get(), 5);
    }
    assert_eq!(state.events.len(), 1);
    assert_eq!(state.events[0].exact_time, RatioPs::integer(Ps::new(10)));
    laws(&state);
}

#[test]
fn horizon_at_completion_drains_zero_duration_barriers() {
    let physics = catalog(1_000_000_000_000);
    for (horizon, expected) in [(1, RunStatus::Horizon), (2, RunStatus::AllTerminal)] {
        let mut value = ring(&physics, 2, 2, 0);
        value["horizonPs"] = json!(horizon.to_string());
        let state = run(design(value, &physics), 1).snapshot().unwrap();
        assert_eq!(state.status, expected);
        laws(&state);
    }
}

#[test]
fn a_large_same_time_bucket_keeps_the_step_bound() {
    let physics = catalog(1_000_000_000_000);
    let compiled = design(pipeline(&physics, 1024, &[1]), &physics);
    let mut session = AlphaSession::new(Arc::clone(&compiled), 0).unwrap();
    let first = session.step(256).unwrap();
    assert_eq!(first.processed, 256);
    let state = session.snapshot().unwrap();
    assert_eq!(state.status, RunStatus::Running);
    assert_eq!(state.time_ps.get(), 0);
    assert_eq!(state.events[0].time_ps.get(), 0);
    let complete = run(compiled, 256).snapshot().unwrap();
    assert_eq!(complete.time_ps.get(), 1024);
    assert_eq!(complete.cursor, 3072);
    laws(&complete);
}

#[test]
fn replay_restores_each_cursor_and_scrub_keeps_the_live_state() {
    let physics = catalog(3_000_000_000_000);
    let compiled = design(pipeline(&physics, 3, &[1, 5]), &physics);
    let mut session = AlphaSession::new(Arc::clone(&compiled), 0).unwrap();
    let mut history = vec![session.snapshot().unwrap()];
    loop {
        let before = session.snapshot().unwrap();
        let mut restored = AlphaSession::restore(Arc::clone(&compiled), 0, &before).unwrap();
        assert_eq!(restored.snapshot().unwrap(), before);
        let step = session.step(1).unwrap();
        assert_eq!(restored.step(1).unwrap(), step);
        let state = session.snapshot().unwrap();
        assert_eq!(restored.snapshot().unwrap(), state);
        assert_eq!(restored.trace(), session.trace());
        laws(&state);
        history.push(state);
        if step.status == RunStatus::AllTerminal {
            break;
        }
    }
    let live = session.snapshot().unwrap();
    assert_eq!(
        live.messages
            .iter()
            .map(|row| row.latency_ps.unwrap().get())
            .collect::<Vec<_>>(),
        [7, 12, 17]
    );
    for state in history {
        assert_eq!(session.scrub(state.cursor).unwrap(), state);
    }
    assert_eq!(session.snapshot().unwrap(), live);
    let mut forged = live.clone();
    forged.next_serial += 1;
    assert!(AlphaSession::restore(compiled, 0, &forged).is_err());
}

#[test]
fn current_cursor_scrub_allocates_only_the_snapshot_at_each_run_status() {
    fn counted<T>(read: impl FnOnce() -> T) -> (T, usize) {
        ALLOCATION_COUNT.set(0);
        COUNT_ACTIVE.set(true);
        let result = read();
        COUNT_ACTIVE.set(false);
        (result, ALLOCATION_COUNT.get())
    }
    fn compare(session: &AlphaSession) {
        let (expected, snapshot_allocations) = counted(|| session.snapshot());
        let expected = expected.unwrap();
        let (actual, scrub_allocations) = counted(|| session.scrub(expected.cursor));
        assert_eq!(actual.unwrap(), expected);
        assert_eq!(scrub_allocations, snapshot_allocations);
        assert!(session.scrub(expected.cursor + 1).is_err());
        assert_eq!(session.snapshot().unwrap(), expected);
    }

    let physics = catalog(3_000_000_000_000);
    let mut horizon = pipeline(&physics, 2, &[10]);
    horizon["horizonPs"] = json!("5");
    for source in [
        ring(&physics, 8, 1_000_000_000, 3_000_000),
        pipeline(&physics, 1024, &[1, 5]),
        horizon,
    ] {
        let mut session = AlphaSession::new(design(source, &physics), 0).unwrap();
        compare(&session);
        session.step(1).unwrap();
        compare(&session);
        session.step(256).unwrap();
        compare(&session);
        loop {
            let step = session.step(256).unwrap();
            if matches!(step.status, RunStatus::AllTerminal | RunStatus::Horizon) {
                break;
            }
        }
        compare(&session);
    }
}

#[test]
fn unused_declared_resources_keep_zero_rows() {
    let physics = catalog(1_000_000_000_000);
    let state = run(design(pipeline(&physics, 1, &[2]), &physics), 256)
        .snapshot()
        .unwrap();
    assert_eq!(state.resources.len(), 2);
    for resource in state.resources {
        assert_eq!(resource.planned_transfers, 0);
        assert_eq!(resource.started_transfers, 0);
        assert_eq!(resource.completed_transfers, 0);
        assert_eq!(resource.planned_service_ps, RatioPs::integer(Ps::new(0)));
    }
}

#[test]
fn invalid_step_and_wrong_model_leave_inputs_intact() {
    let physics = catalog(1_000_000_000_000);
    let compiled = design(ring(&physics, 2, 2, 0), &physics);
    assert!(AlphaSession::new(Arc::clone(&compiled), 2).is_err());
    let mut session = AlphaSession::new(compiled, 0).unwrap();
    let before = session.snapshot().unwrap();
    assert!(session.step(0).is_err());
    assert!(session.step(257).is_err());
    assert_eq!(session.snapshot().unwrap(), before);
    let mut value = ring(&physics, 2, 2, 0);
    value["workload"] = json!({"kind":"oneWay","routeSlot":"slot0","message":{"kind":"raw","bytes":1},"releasePs":"0"});
    value["pathSets"][0]["bindings"] = json!([{"slot":"slot0","routeId":"route0"}]);
    assert!(AlphaSession::new(design(value, &physics), 0).is_err());
}

#[test]
fn interval_after_observation_adds_nothing_and_preserves_prior_terms() {
    let mut terms = PathTimingTerms::ZERO;
    terms.values[Term::Compute as usize] = 2;
    let mut last = Some(Term::Compute);
    let rows = [alpha_cost::Interval {
        term: Term::Serialization,
        duration: RatioPs::new(1, 3).unwrap(),
    }];
    let end = alpha_cost::observe_cost(
        &rows,
        RatioPs::integer(Ps::new(10)),
        RatioPs::integer(Ps::new(5)),
        &mut terms,
        &mut last,
    )
    .unwrap();
    assert_eq!(end, RatioPs::integer(Ps::new(10)));
    assert_eq!(terms.total().unwrap().get(), 2);
    assert_eq!(last, Some(Term::Compute));
}

#[test]
fn heterogeneous_slow_port_controls_collective_time_without_fake_queue_work() {
    let physics = catalog(450_000_000_000);
    let mut value = ring(&physics, 8, 1_000_000_000, 3_000_000);
    add_slow_hop(&mut value, 3);
    let state = run(design(value, &physics), 256).snapshot().unwrap();
    assert_eq!(state.time_ps.get(), 35_042_000_000);
    assert_eq!(state.messages[0].critical_path.get(Term::Queue).get(), 0);
    assert_eq!(
        state
            .resources
            .iter()
            .find(|row| row.resource_id.as_str() == "net3")
            .unwrap()
            .completed_service_ps,
        RatioPs::integer(Ps::new(35_000_000_000))
    );
    laws(&state);
}

#[test]
fn zero_compute_has_finite_events_at_the_release_time() {
    let physics = catalog(1_000_000_000_000);
    let mut value = pipeline(&physics, 1024, &[1]);
    value["workload"]["stages"][0]["compute"] = json!({"kind":"gpuDecode","participants":["g0"],
        "precision":"bf16","weightBytesPerParticipant":0,"operationsPerParticipant":"0"});
    let session = run(design(value, &physics), 1);
    let state = session.snapshot().unwrap();
    assert_eq!(state.time_ps.get(), 0);
    assert_eq!(state.cursor, 3072);
    assert_eq!(state.messages.len(), 1024);
    assert!(
        state
            .messages
            .iter()
            .all(|row| row.latency_ps == Some(Ps::new(0)))
    );
    laws(&state);
}

#[test]
fn distinct_exact_times_with_one_integer_key_preserve_exact_dependency_maxima() {
    let mut physics = catalog(3_000_000_000_000);
    // One port takes2/3 ps per byte, the other takes1/3 ps. Both complete at1 ps.
    let mut raw = serde_json::to_value(&physics).unwrap();
    raw["profiles"][1]["rateBps"] = json!(12_000_000_000_000_u64);
    physics = PhysicsCatalog::parse_json(&raw.to_string()).unwrap();
    let mut value = ring(&physics, 2, 2, 0);
    add_slow_hop(&mut value, 0);
    let state = run(design(value, &physics), 1).snapshot().unwrap();
    assert_eq!(
        state.tasks[2].state.finish_at,
        Some(RatioPs::new(2, 3).unwrap())
    );
    assert_eq!(
        state.tasks[5].state.finish_at,
        Some(RatioPs::new(4, 3).unwrap())
    );
    assert_eq!(state.time_ps.get(), 2);
    laws(&state);
}

#[test]
fn separate_path_sets_have_independent_runtime_state() {
    let physics = catalog(1_000_000_000_000);
    let mut value = ring(&physics, 2, 2, 0);
    let mut second = value["pathSets"][0].clone();
    second["id"] = json!("other");
    value["pathSets"].as_array_mut().unwrap().push(second);
    value["comparison"] =
        json!({"leftPathSetId":"set","rightPathSetId":"other","metric":"completion"});
    let compiled = design(value, &physics);
    let mut first = AlphaSession::new(Arc::clone(&compiled), 0).unwrap();
    let second = AlphaSession::new(compiled, 1).unwrap();
    let before = second.snapshot().unwrap();
    first.step(256).unwrap();
    assert_eq!(first.snapshot().unwrap().status, RunStatus::AllTerminal);
    assert_eq!(second.snapshot().unwrap(), before);
    assert_eq!(before.path_set_id.as_str(), "other");
}

#[test]
fn causal_tie_chooses_serialization_and_keeps_the_earlier_observation() {
    let physics = catalog(1_000_000_000_000);
    let compiled = design(pipeline(&physics, 2, &[2, 3]), &physics);
    let mut session = AlphaSession::new(compiled, 0).unwrap();
    let mut earlier = None;
    loop {
        let step = session.step(1).unwrap();
        let state = session.snapshot().unwrap();
        if state.time_ps.get() == 5 {
            assert_eq!(state.messages[1].critical_path.get(Term::Compute).get(), 4);
            assert_eq!(
                state.messages[1]
                    .critical_path
                    .get(Term::Serialization)
                    .get(),
                1
            );
            earlier = Some(state);
        }
        if step.status == RunStatus::AllTerminal {
            break;
        }
    }
    let state = session.snapshot().unwrap();
    assert_eq!(state.messages[1].latency_ps.unwrap().get(), 9);
    assert_eq!(state.messages[1].critical_path.get(Term::Compute).get(), 7);
    assert_eq!(
        state.messages[1]
            .critical_path
            .get(Term::Serialization)
            .get(),
        2
    );
    let earlier = earlier.unwrap();
    assert_eq!(session.scrub(earlier.cursor).unwrap(), earlier);
    laws(&state);
}

#[test]
fn mixed_fractional_compute_and_service_use_absolute_ceiling_differences() {
    let mut raw = serde_json::to_value(catalog(3_000_000_000_000)).unwrap();
    raw["profiles"][3]["hbmBytesPerSecond"] = json!(3_000_000_000_000_u64);
    let physics = PhysicsCatalog::parse_json(&raw.to_string()).unwrap();
    let mut value = pipeline(&physics, 1, &[1, 1]);
    for index in 0..2 {
        value["workload"]["stages"][index]["compute"] = json!({"kind":"gpuDecode","participants":[format!("g{index}")],
            "precision":"bf16","weightBytesPerParticipant":1,"operationsPerParticipant":"0"});
    }
    let state = run(design(value, &physics), 1).snapshot().unwrap();
    assert_eq!(state.time_ps.get(), 1);
    assert_eq!(state.messages[0].critical_path.get(Term::Compute).get(), 1);
    assert_eq!(
        state.messages[0]
            .critical_path
            .get(Term::Serialization)
            .get(),
        0
    );
    assert_eq!(
        state.resources[0].completed_service_ps,
        RatioPs::new(1, 3).unwrap()
    );
    laws(&state);
}

#[test]
fn successful_steps_allocate_no_memory() {
    let physics = catalog(450_000_000_000);
    let compiled = design(ring(&physics, 8, 1_000_000_000, 3_000_000), &physics);
    let mut session = AlphaSession::new(compiled, 0).unwrap();
    ALLOCATION_COUNT.with(|count| count.set(0));
    COUNT_ACTIVE.with(|active| active.set(true));
    let step = session.step(256);
    COUNT_ACTIVE.with(|active| active.set(false));
    assert_eq!(ALLOCATION_COUNT.with(|count| count.get()), 0);
    assert_eq!(step.unwrap().status, RunStatus::AllTerminal);
}

#[test]
fn a_late_preflight_error_preserves_state_and_the_next_event() {
    let physics = catalog(1_000_000_000_000);
    let compiled = design(ring(&physics, 2, 2, 0), &physics);
    let mut session = AlphaSession::new(compiled, 0).unwrap();
    session.step(3).unwrap(); // Release and both transfer starts.
    session.inject_completed_bytes_for_test(0, u64::MAX);
    let before = session.snapshot().unwrap();
    let trace = session.trace().to_vec();
    assert!(matches!(before.events[0].action, EventAction::Complete(0)));
    assert!(session.step(1).is_err());
    assert_eq!(session.snapshot().unwrap(), before);
    assert_eq!(session.trace(), trace);
}

#[test]
fn replay_rejects_a_different_design_with_identical_dynamic_work() {
    let physics = catalog(1_000_000_000_000);
    let value = ring(&physics, 2, 2, 0);
    let original = design(value.clone(), &physics);
    let state = AlphaSession::new(original, 0).unwrap().snapshot().unwrap();
    let mut changed = value;
    changed["controls"] = json!([{"kind":"profile","id":"rate","target":{"kind":"resource","resourceId":"r0"},
        "allowedProfileIds":["raw.port"]}]);
    let different = design(changed, &physics);
    let different_state = AlphaSession::new(Arc::clone(&different), 0)
        .unwrap()
        .snapshot()
        .unwrap();
    assert_eq!(state.events, different_state.events);
    assert_eq!(state.tasks, different_state.tasks);
    assert_ne!(state.design_digest, different_state.design_digest);
    assert!(AlphaSession::restore(different, 0, &state).is_err());
}

#[allow(
    dead_code,
    reason = "Fixed pre-repair runtime for direct state parity."
)]
#[path = "support/runtime_alpha_before.rs"]
mod old_runtime_alpha;

#[test]
fn compact_task_storage_matches_the_fixed_runtime_at_every_event() {
    let mut statuses = std::collections::BTreeSet::new();
    let mut observed = 0usize;
    for rate in [1_000_000_000_000, 3_000_000_000_000] {
        let physics = catalog(rate);
        let mut zero = pipeline(&physics, 3, &[1]);
        zero["workload"]["stages"][0]["compute"] = json!({"kind":"gpuDecode","participants":["g0"],
            "precision":"bf16","weightBytesPerParticipant":0,"operationsPerParticipant":"0"});
        let mut inputs = vec![
            ring(&physics, 2, 2, 0),
            ring(&physics, 8, 1_000_000, 7),
            zero,
            pipeline(&physics, 4, &[5, 2, 9]),
        ];
        let mut horizon = pipeline(&physics, 4, &[5, 2, 9]);
        horizon["horizonPs"] = json!("3");
        inputs.push(horizon);
        let mut delayed = ring(&physics, 3, 9, 1);
        delayed["workload"]["releasePs"] = json!("11");
        inputs.push(delayed);
        for value in inputs {
            let compiled = design(value, &physics);
            let mut before =
                old_runtime_alpha::AlphaSession::new(Arc::clone(&compiled), 0).unwrap();
            let mut after = AlphaSession::new(compiled, 0).unwrap();
            loop {
                let expected = before.snapshot().unwrap();
                let actual = after.snapshot().unwrap();
                assert_eq!(format!("{actual:?}"), format!("{expected:?}"));
                assert_eq!(
                    format!("{:?}", after.trace()),
                    format!("{:?}", before.trace())
                );
                for task in &actual.tasks {
                    statuses.insert(format!("{:?}", task.state.status));
                }
                observed += 1;
                let old_step = before.step(1).unwrap();
                let new_step = after.step(1).unwrap();
                assert_eq!(format!("{new_step:?}"), format!("{old_step:?}"));
                if new_step.processed == 0 {
                    break;
                }
            }
            for cursor in [
                0,
                1,
                after.snapshot().unwrap().cursor / 2,
                after.snapshot().unwrap().cursor,
            ] {
                assert_eq!(
                    format!("{:?}", after.scrub(cursor).unwrap()),
                    format!("{:?}", before.scrub(cursor).unwrap())
                );
            }
            let mut fork = after.fork_command().unwrap();
            assert_eq!(fork.snapshot().unwrap(), after.snapshot().unwrap());
            assert_eq!(
                format!("{:?}", fork.step(1).unwrap()),
                format!("{:?}", before.step(1).unwrap())
            );
        }
    }
    assert_eq!(
        statuses,
        ["Blocked", "Ready", "Running", "Completed"]
            .into_iter()
            .map(String::from)
            .collect()
    );
    assert!(observed > 600);
    println!(
        "Exact event snapshot pairs: {observed}; all four task statuses and old/current scrub cursors."
    );
}
