#![cfg(feature = "labs")]
//! Private task plans, with independent durations and dependency checks.
use cogore_content::{EthernetForward, HardwareProfile, Medium, PhysicsCatalog, Ps, path::*};
use cogore_sim::{geo, physical_timing};
use physical_timing::RatioPs;
use serde_json::{Value, json};
use std::collections::BTreeMap;

#[path = "../src/labs/path/compile_bulk.rs"]
mod bulk;
#[allow(dead_code)]
#[path = "../src/labs/path/compile_geometry.rs"]
mod compile_geometry;
#[allow(dead_code)]
#[path = "../src/labs/path/compile_resources.rs"]
mod compile_resources;
#[path = "../../content/src/path/validate_graph.rs"]
mod graph;
#[path = "../../content/src/path/validate_workload.rs"]
mod workload;

fn catalog(bytes_per_second: u64) -> PhysicsCatalog {
    let mut value: Value = serde_json::from_str(include_str!(
        "../../../packages/content/catalog/physics.json"
    ))
    .unwrap();
    value["profiles"] = json!([
        {"kind":"rawPort","id":"raw.peer","rateBps":bytes_per_second*8,"fixedPs":"0"},
        {"kind":"rawPort","id":"raw.network","rateBps":400_000_000_000_u64,"fixedPs":"0"},
        {"kind":"deviceDelay","id":"delay.five","fixedPs":"5"},
        {"kind":"gpu","id":"gpu.test","hbmCapacityBytes":80_000_000_000_u64,"hbmBytesPerSecond":3_350_000_000_000_u64,
         "peerBytesPerSecond":bytes_per_second,"peerTotalBytesPerSecond":bytes_per_second*2,"transferFixedPs":"0",
         "precisions":[{"precision":"bf16","operationsPerSecond":1_000_000_000_000_u64}]}
    ]);
    PhysicsCatalog::parse_json(&value.to_string()).unwrap()
}

fn node(n: usize) -> String {
    format!("g{n}")
}
fn edge(from: usize, to: usize) -> Value {
    json!({"fromNode":node(from),"toNode":node(to),"routeSlot":format!("slot_{from}_{to}")})
}
fn ring(ids: &[usize], alpha: u64) -> Value {
    json!({"kind":"ring","order":ids.iter().map(|&n| node(n)).collect::<Vec<_>>(),
        "edges":ids.iter().enumerate().map(|(at,&from)| edge(from,ids[(at+1)%ids.len()])).collect::<Vec<_>>(),"alphaPs":alpha.to_string()})
}
fn tree(ids: &[usize], alpha: u64) -> Value {
    let mut reduce = Vec::new();
    let mut broadcast = Vec::new();
    for power in 0..ids.len().ilog2() {
        let step = 1usize << power;
        for base in (0..ids.len()).step_by(step * 2) {
            reduce.push(edge(ids[base + step], ids[base]));
            broadcast.push(edge(ids[base], ids[base + step]));
        }
    }
    json!({"kind":"tree","order":ids.iter().map(|&n| node(n)).collect::<Vec<_>>(),"reduceEdges":reduce,"broadcastEdges":broadcast,"alphaPs":alpha.to_string()})
}

fn topology(value: &mut Value, edges: &[(usize, usize)]) {
    let mut resources = Vec::new();
    let mut segments = Vec::new();
    let mut routes = Vec::new();
    let mut bindings = Vec::new();
    for &(from, to) in edges {
        let id = format!("{from}_{to}");
        resources.push(json!({"kind":"rawEgress","id":format!("r_{id}"),"ownerNode":node(from),"port":format!("p_{to}"),"profileId":"raw.peer","queue":{"capacityBytes":0,"maxFrames":0}}));
        segments.push(json!({"kind":"wire","id":format!("s_{id}"),"from":node(from),"to":node(to),"resourceId":format!("r_{id}"),"geometryId":"length","medium":"vacuum"}));
        routes.push(json!({"id":format!("route_{id}"),"segments":[format!("s_{id}")]}));
        bindings.push(json!({"slot":format!("slot_{id}"),"routeId":format!("route_{id}")}));
    }
    value["resources"] = json!(resources);
    value["segments"] = json!(segments);
    value["routes"] = json!(routes);
    value["pathSets"] = json!([{"id":"set","bindings":bindings}]);
}

fn base(catalog: &PhysicsCatalog, size: usize) -> Value {
    let ids: Vec<_> = (0..size).collect();
    let mut value = json!({"kind":"path","schema":1,"physics":{"version":catalog.version,"sha256":physics_catalog_hash(catalog).unwrap()},
        "horizonPs":"3600000000000000","nodes":ids.iter().map(|&n|json!({"id":node(n),"device":{"kind":"gpu","profileId":"gpu.test"}})).collect::<Vec<_>>(),
        "distances":[],"geometries":[{"kind":"length","id":"length","lengthUm":0}],"resources":[],"segments":[],"routes":[],"pathSets":[],
        "workload":{"kind":"allReduce","collective":{"participants":ids.iter().map(|&n|node(n)).collect::<Vec<_>>(),"tensorBytes":size,"links":ring(&ids,0)},"releasePs":"0"},"controls":[]});
    topology(
        &mut value,
        &ids.iter()
            .enumerate()
            .map(|(at, &from)| (from, ids[(at + 1) % size]))
            .collect::<Vec<_>>(),
    );
    value
}

fn spec(value: Value) -> PathSpec {
    serde_json::from_value(value).unwrap()
}
fn compile(spec: &PathSpec, catalog: &PhysicsCatalog) -> Result<bulk::CompiledBulkSets, PathError> {
    graph::validate_graph(spec, catalog)?;
    workload::validate_workload(spec, catalog)?;
    compile_stage(spec, catalog)
}

// Stage failures bypass graph/workload guards, but use matching physical products.
fn compile_stage(
    spec: &PathSpec,
    catalog: &PhysicsCatalog,
) -> Result<bulk::CompiledBulkSets, PathError> {
    let resources = compile_resources::compile_resources(spec, catalog)?;
    let geometry = compile_geometry::compile_geometry(spec, catalog, &BTreeMap::new())?;
    bulk::compile_bulk(spec, catalog, &resources, &geometry)
}

// A separate DAG evaluator does not use the compiler's private Boundary values.
fn ends(plan: &bulk::BulkPlan) -> Vec<RatioPs> {
    let mut result = Vec::new();
    for (at, task) in plan.tasks.iter().enumerate() {
        let mut start = RatioPs::integer(plan.release_ps);
        for &dependency in
            &plan.dependencies[task.dependencies.start as usize..task.dependencies.end as usize]
        {
            assert!((dependency as usize) < at);
            start = start.checked_max(result[dependency as usize]).unwrap();
        }
        result.push(
            start
                .checked_add(plan.operations[task.operation_index as usize].duration())
                .unwrap(),
        );
    }
    result
}
fn total(plan: &bulk::BulkPlan) -> RatioPs {
    let values = ends(plan);
    plan.message_last_tasks
        .iter()
        .map(|&at| values[at as usize])
        .reduce(|a, b| a.checked_max(b).unwrap())
        .unwrap()
}

#[test]
fn eight_gpu_ring_matches_the_independent_alpha_beta_value() {
    let catalog = catalog(450_000_000_000);
    let mut value = base(&catalog, 8);
    value["workload"]["collective"]["tensorBytes"] = json!(1_000_000_000);
    value["workload"]["collective"]["links"]["alphaPs"] = json!("3000000");
    let input = spec(value);
    let before = serde_json::to_vec(&input).unwrap();
    let result = compile(&input, &catalog).unwrap();
    let plan = &result.plans[0];
    assert_eq!(total(plan), RatioPs::new(35_378_000_000, 9).unwrap());
    assert_eq!(total(plan).ceil().unwrap().get(), 3_930_888_889);
    assert_eq!(plan.tasks.len(), 126);
    assert_eq!(plan.operations.len(), 9);
    assert_eq!(plan.counts.edges, 216);
    assert_eq!(plan.messages, 1);
    assert_eq!(serde_json::to_vec(&input).unwrap(), before);
}

#[test]
fn all_gather_and_reduce_scatter_keep_cumulative_fractions() {
    let catalog = catalog(3_000_000_000_000);
    for kind in ["allReduce", "allGather", "reduceScatter"] {
        let mut value = base(&catalog, 3);
        value["workload"]["kind"] = json!(kind);
        value["workload"]["collective"]["tensorBytes"] = json!(6);
        let result = compile(&spec(value), &catalog).unwrap();
        let expected = if kind == "allReduce" { 8 } else { 4 };
        assert_eq!(total(&result.plans[0]), RatioPs::new(expected, 3).unwrap());
        assert_eq!(
            total(&result.plans[0]).ceil().unwrap().get(),
            if kind == "allReduce" { 3 } else { 2 }
        );
    }
}

#[test]
fn full_buffer_tree_has_reverse_broadcast_phase_order() {
    let catalog = catalog(1_000_000_000_000);
    let mut value = base(&catalog, 4);
    topology(
        &mut value,
        &[(1, 0), (3, 2), (2, 0), (0, 2), (0, 1), (2, 3)],
    );
    let mut links = tree(&[0, 1, 2, 3], 1);
    links["reduceEdges"].as_array_mut().unwrap().reverse();
    links["broadcastEdges"].as_array_mut().unwrap().reverse();
    value["workload"]["collective"]["links"] = links;
    value["workload"]["collective"]["tensorBytes"] = json!(8);
    let result = compile(&spec(value), &catalog).unwrap();
    let plan = &result.plans[0];
    assert_eq!(total(plan), RatioPs::integer(Ps::new(36)));
    let phases: Vec<_> = plan
        .tasks
        .iter()
        .filter_map(
            |task| match &plan.operations[task.operation_index as usize] {
                bulk::BulkOperation::Transfer { route_index, .. } => Some((
                    task.phase_index,
                    plan.routes[*route_index as usize].id.as_str(),
                )),
                _ => None,
            },
        )
        .collect();
    assert_eq!(
        phases,
        [
            (0, "route_3_2"),
            (0, "route_1_0"),
            (1, "route_2_0"),
            (2, "route_0_2"),
            (3, "route_2_3"),
            (3, "route_0_1")
        ]
    );
}

#[test]
fn hierarchical_barriers_keep_each_group_alpha_and_the_inter_ring() {
    let catalog = catalog(1_000_000_000_000);
    let mut value = base(&catalog, 4);
    topology(
        &mut value,
        &[(1, 0), (3, 2), (0, 2), (2, 0), (0, 1), (2, 3)],
    );
    value["workload"]["collective"]["tensorBytes"] = json!(8);
    value["workload"]["collective"]["links"] = json!({"kind":"hierarchical","groups":[{"id":"left","links":tree(&[0,1],1)},{"id":"right","links":tree(&[2,3],2)}],"inter":ring(&[0,2],3)});
    let result = compile(&spec(value), &catalog).unwrap();
    let plan = &result.plans[0];
    assert_eq!(total(plan), RatioPs::integer(Ps::new(34)));
    let times = ends(plan);
    let barriers: Vec<_> = plan
        .tasks
        .iter()
        .enumerate()
        .filter_map(|(at, task)| {
            matches!(
                plan.operations[task.operation_index as usize],
                bulk::BulkOperation::Barrier
            )
            .then_some(times[at].ceil().unwrap().get())
        })
        .collect();
    assert_eq!(barriers, [10, 17, 24, 34]);
}

#[test]
fn alpha_includes_unloaded_cost_exactly_once() {
    let catalog = catalog(1_000_000_000_000);
    let mut value = base(&catalog, 2);
    for (at, from) in [0, 1].into_iter().enumerate() {
        let id = format!("delay_{at}");
        value["segments"].as_array_mut().unwrap().push(json!({"kind":"delay","id":id,"from":node(from),"to":node(from),"delay":{"kind":"device","profileId":"delay.five"}}));
        value["routes"][at]["segments"]
            .as_array_mut()
            .unwrap()
            .insert(0, json!(id));
    }
    value["workload"]["collective"]["links"]["alphaPs"] = json!("4");
    let invalid = spec(value.clone());
    let before = serde_json::to_vec(&invalid).unwrap();
    assert_eq!(
        compile(&invalid, &catalog).unwrap_err().path,
        "workload.alphaPs"
    );
    assert_eq!(serde_json::to_vec(&invalid).unwrap(), before);
    value["workload"]["collective"]["links"]["alphaPs"] = json!("5");
    assert_eq!(
        total(&compile(&spec(value), &catalog).unwrap().plans[0])
            .ceil()
            .unwrap()
            .get(),
        12
    );
}

fn pipeline(
    catalog: &PhysicsCatalog,
    stages: usize,
    batches: u64,
    compute: u64,
    last: u64,
) -> Value {
    let mut value = base(catalog, stages.max(2));
    topology(
        &mut value,
        &(0..stages - 1).map(|at| (at, at + 1)).collect::<Vec<_>>(),
    );
    if stages == 1 {
        value["segments"] = json!([{"kind":"delay","id":"unused_delay","from":"g0","to":"g0","delay":{"kind":"device","profileId":"delay.five"}}]);
        value["routes"] = json!([{"id":"unused_route","segments":["unused_delay"]}]);
    }
    value["workload"] = json!({"kind":"pipeline","microbatches":batches,"firstReleasePs":"0","stages":(0..stages).map(|at| {
        let mut stage=json!({"id":format!("stage_{at}"),"compute":{"kind":"fixed","durationPs":(if at+1==stages {last}else{compute}).to_string()}});
        if at+1<stages {stage["output"]=json!({"routeSlot":format!("slot_{at}_{}",at+1),"bytes":1});}
        stage
    }).collect::<Vec<_>>()});
    value
}

#[test]
fn equal_pipeline_stages_obey_bubble_formula_and_reuse_operations() {
    let catalog = catalog(1_000_000_000_000);
    for (batches, expected) in [(4, 70), (32, 350)] {
        let result = compile(&spec(pipeline(&catalog, 4, batches, 9, 10)), &catalog).unwrap();
        let plan = &result.plans[0];
        assert_eq!(total(plan).ceil().unwrap().get(), expected);
        assert_eq!(plan.operations.len(), 7);
        assert_eq!(plan.message_last_tasks.len(), batches as usize);
    }
}

#[test]
fn unequal_pipeline_uses_both_stage_and_batch_dependencies() {
    let catalog = catalog(1_000_000_000_000);
    let result = compile(&spec(pipeline(&catalog, 2, 3, 1, 5)), &catalog).unwrap();
    let plan = &result.plans[0];
    let times: Vec<_> = ends(plan)
        .into_iter()
        .map(|time| time.ceil().unwrap().get())
        .collect();
    assert_eq!(times, [1, 2, 7, 3, 4, 12, 5, 6, 17]);
    assert_eq!(plan.operations.len(), 3);
    assert_eq!(
        plan.dependencies
            [plan.tasks[5].dependencies.start as usize..plan.tasks[5].dependencies.end as usize],
        [2, 4]
    );
}

fn gpu_compute() -> Value {
    json!({"kind":"gpuDecode","participants":["g0"],"precision":"bf16","weightBytesPerParticipant":16_000_000_000_u64,"operationsPerParticipant":"0"})
}

#[test]
fn gpu_compute_checks_memory_compute_precision_and_capacity() {
    let catalog = catalog(450_000_000_000);
    let mut value = pipeline(&catalog, 1, 1, 1, 1);
    value["workload"]["stages"][0]["compute"] = gpu_compute();
    let result = compile(&spec(value.clone()), &catalog).unwrap();
    assert_eq!(
        total(&result.plans[0]),
        RatioPs::new(320_000_000_000, 67).unwrap()
    );
    assert_eq!(total(&result.plans[0]).ceil().unwrap().get(), 4_776_119_403);
    value["workload"]["stages"][0]["compute"]["operationsPerParticipant"] = json!("10000000000");
    assert_eq!(
        total(&compile(&spec(value.clone()), &catalog).unwrap().plans[0])
            .ceil()
            .unwrap()
            .get(),
        10_000_000_000
    );
    value["workload"]["stages"][0]["compute"]["precision"] = json!("fp32");
    assert!(
        compile(&spec(value.clone()), &catalog)
            .unwrap_err()
            .message
            .contains("precision")
    );
    value["workload"]["stages"][0]["compute"]["precision"] = json!("bf16");
    value["workload"]["stages"][0]["compute"]["weightBytesPerParticipant"] =
        json!(80_000_000_001_u64);
    assert!(
        compile(&spec(value), &catalog)
            .unwrap_err()
            .message
            .contains("capacity")
    );
}

#[test]
fn zero_compute_and_work_after_horizon_are_not_physical_drops() {
    let catalog = catalog(450_000_000_000);
    let mut value = pipeline(&catalog, 1, 1, 1, 1);
    value["workload"]["stages"][0]["compute"] = gpu_compute();
    value["workload"]["stages"][0]["compute"]["weightBytesPerParticipant"] = json!(0);
    assert_eq!(
        total(&compile(&spec(value.clone()), &catalog).unwrap().plans[0])
            .ceil()
            .unwrap()
            .get(),
        0
    );
    value["horizonPs"] = json!("1");
    value["workload"]["stages"][0]["compute"] = json!({"kind":"fixed","durationPs":"10"});
    let result = compile(&spec(value), &catalog).unwrap();
    assert_eq!(result.plans[0].horizon_ps.get(), 1);
    assert_eq!(total(&result.plans[0]).ceil().unwrap().get(), 10);
}

#[test]
fn combined_event_overflow_rejects_but_full_u64_duration_is_valid() {
    let catalog = catalog(450_000_000_000);
    let mut value = pipeline(&catalog, 1, 1, 1, 1);
    value["workload"]["stages"][0]["compute"] = gpu_compute();
    value["workload"]["stages"][0]["compute"]["weightBytesPerParticipant"] = json!(0);
    value["workload"]["stages"][0]["compute"]["operationsPerParticipant"] =
        json!(u64::MAX.to_string());
    assert_eq!(
        total(&compile(&spec(value.clone()), &catalog).unwrap().plans[0])
            .ceil()
            .unwrap()
            .get(),
        u64::MAX
    );
    value["workload"]["firstReleasePs"] = json!("1");
    assert!(compile(&spec(value), &catalog).is_err());
}

#[test]
fn independent_sets_keep_authored_identity_and_separate_counts() {
    let catalog = catalog(450_000_000_000);
    let mut value = base(&catalog, 2);
    let mut second = value["pathSets"][0].clone();
    second["id"] = json!("other");
    value["pathSets"].as_array_mut().unwrap().push(second);
    value["comparison"] =
        json!({"leftPathSetId":"set","rightPathSetId":"other","metric":"completion"});
    let input = spec(value);
    let result = compile(&input, &catalog).unwrap();
    assert_eq!(result.plans[0].path_set_id.as_str(), "set");
    assert_eq!(result.plans[1].path_set_index, 1);
    assert_eq!(result.counts.tasks, 12);
    assert_eq!(result.counts.edges, 12);
    assert_eq!(result.plans[0].tasks, result.plans[1].tasks);
}

#[test]
fn task_expansion_rejects_the_first_excess_batch_before_task_building() {
    let catalog = catalog(450_000_000_000);
    let mut value = base(&catalog, 8);
    let collective = value["workload"]["collective"].clone();
    value["workload"] = json!({"kind":"pipeline","microbatches":372,"firstReleasePs":"0","stages":[{"id":"stage","compute":{"kind":"fixed","durationPs":"1"},"collective":collective}]});
    let result = compile(&spec(value.clone()), &catalog).unwrap();
    // 127 tasks and 224 internal edges per batch, then one edge between batches.
    assert_eq!(result.counts.tasks + result.counts.edges, 372 * 352 - 1);
    assert_eq!(result.plans[0].operations.len(), 10);
    value["workload"]["microbatches"] = json!(373);
    assert!(
        compile(&spec(value), &catalog)
            .unwrap_err()
            .message
            .contains("131072")
    );
}

fn network_hop(value: &mut Value, route_index: usize) {
    let first = value["routes"][route_index]["segments"][0]
        .as_str()
        .unwrap()
        .to_owned();
    let segment = value["segments"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|segment| segment["id"] == first)
        .unwrap();
    let target = segment["to"].clone();
    let nic = format!("nic_{route_index}");
    let resource = format!("net_r_{route_index}");
    let wire = format!("net_s_{route_index}");
    segment["to"] = json!(nic);
    value["nodes"]
        .as_array_mut()
        .unwrap()
        .push(json!({"id":nic,"device":{"kind":"nic"}}));
    value["resources"].as_array_mut().unwrap().push(json!({"kind":"rawEgress","id":resource,"ownerNode":nic,"port":"out","profileId":"raw.network","queue":{"capacityBytes":0,"maxFrames":0}}));
    value["segments"].as_array_mut().unwrap().push(json!({"kind":"wire","id":wire,"from":nic,"to":target,"resourceId":resource,"geometryId":"length","medium":"vacuum"}));
    value["routes"][route_index]["segments"]
        .as_array_mut()
        .unwrap()
        .push(json!(wire));
}

#[test]
fn network_hops_slow_collectives_and_one_slow_edge_sets_the_phase_maximum() {
    let catalog = catalog(450_000_000_000);
    let mut value = base(&catalog, 8);
    value["workload"]["collective"]["tensorBytes"] = json!(1_000_000_000);
    value["workload"]["collective"]["links"]["alphaPs"] = json!("3000000");
    let fast = total(&compile(&spec(value.clone()), &catalog).unwrap().plans[0]);
    for slow_edges in [1, 8] {
        let mut slower = value.clone();
        for index in 0..slow_edges {
            network_hop(&mut slower, index);
        }
        let result = compile(&spec(slower), &catalog).unwrap();
        let plan = &result.plans[0];
        assert_eq!(total(plan), RatioPs::integer(Ps::new(35_042_000_000)));
        assert_eq!(fast.checked_max(total(plan)).unwrap(), total(plan));
        assert_ne!(fast, total(plan));
        let route = plan
            .routes
            .iter()
            .find(|route| route.id.as_str() == "route_0_1")
            .unwrap();
        assert_eq!(route.bottleneck_per_byte, RatioPs::integer(Ps::new(20)));
        assert_eq!(route.serial_per_byte, RatioPs::new(200, 9).unwrap());
        assert_eq!(route.resources.len(), 2);
        assert_eq!(plan.operations.len(), 9);
    }
}

#[test]
fn pipeline_output_adds_all_raw_serialization_and_fixed_cost_once() {
    let catalog = catalog(1_000_000_000_000);
    let mut value = pipeline(&catalog, 2, 1, 2, 7);
    network_hop(&mut value, 0);
    value["segments"].as_array_mut().unwrap().push(json!({"kind":"delay","id":"delay","from":"g0","to":"g0","delay":{"kind":"device","profileId":"delay.five"}}));
    value["routes"][0]["segments"]
        .as_array_mut()
        .unwrap()
        .insert(0, json!("delay"));
    value["workload"]["stages"][0]["output"]["bytes"] = json!(3);
    let result = compile(&spec(value), &catalog).unwrap();
    let plan = &result.plans[0];
    // 2 Ps compute + 3 B * (1 + 20) Ps/B + 5 Ps delay + 7 Ps compute.
    assert_eq!(total(plan), RatioPs::integer(Ps::new(77)));
    assert_eq!(plan.routes[0].unloaded.device_ps.get(), 5);
    assert_eq!(plan.routes[0].unloaded.propagation_ps.get(), 0);
    assert_eq!(
        plan.operations[1],
        bulk::BulkOperation::Transfer {
            route_index: 0,
            bytes: 3,
            alpha_ps: None,
            duration: RatioPs::integer(Ps::new(68))
        }
    );
}

fn with_profile(catalog: &PhysicsCatalog, profile: Value) -> PhysicsCatalog {
    let mut value = serde_json::to_value(catalog).unwrap();
    value["profiles"].as_array_mut().unwrap().push(profile);
    PhysicsCatalog::parse_json(&value.to_string()).unwrap()
}

#[test]
fn pcie_collective_keeps_the_exact_lane_coding_ratio() {
    let catalog = with_profile(
        &catalog(450_000_000_000),
        json!({"kind":"pcie","id":"pcie.test","generation":"gen5","laneRateBps":32_000_000_000_u64,"codingDataBits":128,"codingWireBits":130,"fixedPs":"5"}),
    );
    let mut value = base(&catalog, 2);
    for index in 0..2 {
        value["resources"][index]["kind"] = json!("pcieEgress");
        value["resources"][index]["profileId"] = json!("pcie.test");
        value["resources"][index]["lanes"] = json!(16);
        let segment = value["segments"][index].as_object_mut().unwrap();
        segment.insert("kind".into(), json!("bus"));
        segment.remove("geometryId");
        segment.remove("medium");
    }
    value["workload"]["collective"]["tensorBytes"] = json!(3000);
    value["workload"]["collective"]["links"]["alphaPs"] = json!("5");
    let result = compile(&spec(value), &catalog).unwrap();
    let plan = &result.plans[0];
    // 2 * (5 + 1500 * 8 * 130 * 10^12 / (16 * 32*10^9 * 128)).
    assert_eq!(total(plan), RatioPs::new(3_047_515, 64).unwrap());
    assert_eq!(total(plan).ceil().unwrap().get(), 47_618);
    assert_eq!(plan.routes[0].unloaded.device_ps.get(), 5);
}

#[test]
fn singleton_local_groups_keep_only_the_inter_collective_tasks() {
    let catalog = catalog(1_000_000_000_000);
    let mut value = base(&catalog, 2);
    value["workload"]["collective"]["links"] = json!({"kind":"hierarchical","groups":[{"id":"a","links":tree(&[0],0)},{"id":"b","links":tree(&[1],0)}],"inter":ring(&[0,1],1)});
    let result = compile(&spec(value), &catalog).unwrap();
    assert_eq!(result.counts.tasks, 6);
    assert_eq!(result.counts.edges, 6);
    assert_eq!(total(&result.plans[0]), RatioPs::integer(Ps::new(4)));
}

#[test]
fn an_empty_standalone_tree_is_a_typed_error_in_the_count_pass() {
    let catalog = catalog(1_000_000_000_000);
    let mut value = base(&catalog, 2);
    value["workload"]["collective"]["links"] = tree(&[0], 0);
    value["pathSets"][0]["bindings"] = json!([]);
    let input = spec(value);
    let before = serde_json::to_vec(&input).unwrap();
    let error = compile_stage(&input, &catalog).unwrap_err();
    assert_eq!(error.path, "workload");
    assert_eq!(error.message, "A collective must emit at least one task.");
    assert_eq!(serde_json::to_vec(&input).unwrap(), before);
}

#[test]
fn exact_combined_task_and_edge_bound_passes_then_next_batch_rejects() {
    let catalog = catalog(450_000_000_000);
    let mut value = base(&catalog, 24);
    let groups: Vec<Vec<usize>> = vec![(0..7).collect(), (7..14).collect(), (14..23).collect()];
    let mut edges = vec![(23, 0), (0, 7), (7, 14)];
    for group in &groups {
        edges.extend(
            group
                .iter()
                .enumerate()
                .map(|(at, &from)| (from, group[(at + 1) % group.len()])),
        );
    }
    topology(&mut value, &edges);
    let mut stages = vec![
        json!({"id":"start","compute":{"kind":"fixed","durationPs":"1"},"output":{"routeSlot":"slot_23_0","bytes":1}}),
    ];
    for (index, group) in groups.iter().enumerate() {
        let mut stage = json!({"id":format!("stage_{index}"),"compute":{"kind":"fixed","durationPs":"1"},"collective":{"participants":group.iter().map(|&id|node(id)).collect::<Vec<_>>(),"tensorBytes":group.len(),"links":ring(group,0)}});
        if index < 2 {
            stage["output"] =
                json!({"routeSlot":if index==0 {"slot_0_7"} else {"slot_7_14"},"bytes":1});
        }
        stages.push(stage);
    }
    value["workload"] =
        json!({"kind":"pipeline","microbatches":132,"firstReleasePs":"0","stages":stages});
    let result = compile(&spec(value.clone()), &catalog).unwrap();
    // Per batch: 359 tasks. Internal and cross-batch edges give 132*993-4.
    assert_eq!(result.counts.tasks, 47_388);
    assert_eq!(result.counts.edges, 83_684);
    assert_eq!(result.counts.tasks + result.counts.edges, 131_072);
    assert_eq!(result.plans[0].operations.len(), 31);
    assert_eq!(result.plans[0].message_last_tasks.len(), 132);
    value["workload"]["microbatches"] = json!(133);
    let input = spec(value);
    let before = serde_json::to_vec(&input).unwrap();
    assert!(
        compile_stage(&input, &catalog)
            .unwrap_err()
            .message
            .contains("131072")
    );
    assert_eq!(serde_json::to_vec(&input).unwrap(), before);
}

#[test]
fn a_bad_second_set_rejects_the_whole_compile_without_changing_source() {
    let catalog = catalog(450_000_000_000);
    let mut value = base(&catalog, 2);
    let mut second = value["pathSets"][0].clone();
    second["id"] = json!("second");
    second["bindings"][0]["routeId"] = json!("absent");
    value["pathSets"].as_array_mut().unwrap().push(second);
    let input = spec(value);
    let before = serde_json::to_vec(&input).unwrap();
    let error = compile_stage(&input, &catalog).unwrap_err();
    assert_eq!(error.path, "pathSets");
    assert_eq!(error.message, "The bound route does not exist.");
    assert_eq!(serde_json::to_vec(&input).unwrap(), before);
}

#[test]
fn local_guards_reject_stale_catalog_and_missing_physical_products() {
    let catalog = catalog(450_000_000_000);
    let input = spec(base(&catalog, 2));
    let resources = compile_resources::compile_resources(&input, &catalog).unwrap();
    let geometry = compile_geometry::compile_geometry(&input, &catalog, &BTreeMap::new()).unwrap();
    let mut changed = catalog.clone();
    let HardwareProfile::DeviceDelay { fixed_ps, .. } = &mut changed.profiles[2] else {
        panic!("Fixture delay")
    };
    *fixed_ps = Ps::new(6);
    assert_eq!(changed.version, catalog.version);
    assert_eq!(
        bulk::compile_bulk(&input, &changed, &resources, &geometry)
            .unwrap_err()
            .path,
        "physics"
    );
    let mut missing_resource = resources.clone();
    missing_resource.resources.clear();
    assert_eq!(
        bulk::compile_bulk(&input, &catalog, &missing_resource, &geometry)
            .unwrap_err()
            .message,
        "The compiled service resource does not exist."
    );
    let mut missing_geometry = geometry.clone();
    missing_geometry.wires.clear();
    assert_eq!(
        bulk::compile_bulk(&input, &catalog, &resources, &missing_geometry)
            .unwrap_err()
            .message,
        "The compiled wire geometry does not exist."
    );
}

#[test]
fn direct_stage_rejects_late_release_and_explicit_frame_workloads() {
    let catalog = catalog(450_000_000_000);
    let mut value = base(&catalog, 2);
    value["horizonPs"] = json!("1");
    value["workload"]["releasePs"] = json!("2");
    assert_eq!(
        compile_stage(&spec(value.clone()), &catalog)
            .unwrap_err()
            .message,
        "The workload release is after the horizon."
    );
    value["workload"] = json!({"kind":"oneWay","routeSlot":"slot_0_1","message":{"kind":"raw","bytes":1},"releasePs":"0"});
    assert_eq!(
        compile_stage(&spec(value), &catalog).unwrap_err().message,
        "This compiler needs a collective or pipeline workload."
    );
}

#[test]
fn compute_uses_the_slowest_participant_and_direct_precision_capacity_guards() {
    let original = catalog(450_000_000_000);
    let mut slow = serde_json::to_value(&original.profiles[3]).unwrap();
    slow["id"] = json!("gpu.slow");
    slow["hbmBytesPerSecond"] = json!(1_000_000_000_000_u64);
    slow["precisions"][0]["operationsPerSecond"] = json!(500_000_000_000_u64);
    let catalog = with_profile(&original, slow);
    let mut value = pipeline(&catalog, 1, 1, 1, 1);
    value["nodes"][1]["device"]["profileId"] = json!("gpu.slow");
    value["workload"]["stages"][0]["compute"] = gpu_compute();
    value["workload"]["stages"][0]["compute"]["participants"] = json!(["g0", "g1"]);
    let result = compile(&spec(value.clone()), &catalog).unwrap();
    assert_eq!(
        total(&result.plans[0]),
        RatioPs::integer(Ps::new(16_000_000_000))
    );
    value["workload"]["stages"][0]["compute"]["operationsPerParticipant"] = json!("10000000000");
    let result = compile(&spec(value.clone()), &catalog).unwrap();
    assert_eq!(
        total(&result.plans[0]),
        RatioPs::integer(Ps::new(20_000_000_000))
    );
    value["workload"]["stages"][0]["compute"]["precision"] = json!("fp32");
    assert_eq!(
        compile_stage(&spec(value.clone()), &catalog)
            .unwrap_err()
            .message,
        "The GPU precision is not supported."
    );
    value["workload"]["stages"][0]["compute"]["precision"] = json!("bf16");
    value["workload"]["stages"][0]["compute"]["weightBytesPerParticipant"] =
        json!(80_000_000_001_u64);
    assert_eq!(
        compile_stage(&spec(value), &catalog).unwrap_err().message,
        "The weights do not fit GPU memory."
    );
}

#[test]
fn direct_stage_rejects_ethernet_and_routes_without_byte_service() {
    let catalog = with_profile(
        &catalog(450_000_000_000),
        json!({"kind":"ethernetPort","id":"eth.test","rateBps":400_000_000_000_u64,"fixedPs":"0","forward":{"kind":"source"}}),
    );
    let mut value = base(&catalog, 2);
    value["resources"][0]["kind"] = json!("ethernetEgress");
    value["resources"][0]["profileId"] = json!("eth.test");
    value["resources"][0]["mtuPayloadBytes"] = json!(1500);
    assert_eq!(
        compile_stage(&spec(value), &catalog).unwrap_err().message,
        "Alpha-beta transfers require raw routes."
    );
    let mut value = base(&catalog, 2);
    value["resources"] = json!([]);
    for segment in value["segments"].as_array_mut().unwrap() {
        let row = segment.as_object_mut().unwrap();
        row.insert("kind".into(), json!("delay"));
        row.insert(
            "delay".into(),
            json!({"kind":"device","profileId":"delay.five"}),
        );
        row.remove("resourceId");
        row.remove("geometryId");
        row.remove("medium");
    }
    assert_eq!(
        compile_stage(&spec(value), &catalog).unwrap_err().message,
        "A bulk route needs a byte service."
    );
}

#[test]
fn direct_pipeline_requires_output_only_on_nonfinal_stages() {
    let catalog = catalog(450_000_000_000);
    let mut value = pipeline(&catalog, 2, 1, 1, 1);
    value["workload"]["stages"][0]
        .as_object_mut()
        .unwrap()
        .remove("output");
    assert_eq!(
        compile_stage(&spec(value), &catalog).unwrap_err().message,
        "Every non-final stage needs an output."
    );
    let mut value = pipeline(&catalog, 2, 1, 1, 1);
    value["workload"]["stages"][1]["output"] = value["workload"]["stages"][0]["output"].clone();
    assert_eq!(
        compile_stage(&spec(value), &catalog).unwrap_err().message,
        "The last pipeline stage cannot have an output."
    );
}

#[test]
fn full_validation_rejects_concurrent_participant_and_resource_reuse() {
    let catalog = catalog(450_000_000_000);
    let mut value = pipeline(&catalog, 2, 2, 1, 1);
    for stage in value["workload"]["stages"].as_array_mut().unwrap() {
        stage["compute"] = gpu_compute();
    }
    assert!(
        compile(&spec(value.clone()), &catalog)
            .unwrap_err()
            .message
            .contains("share GPU participants")
    );
    value["workload"]["microbatches"] = json!(1);
    assert!(compile(&spec(value), &catalog).is_ok());
    let mut value = pipeline(&catalog, 3, 2, 1, 1);
    value["pathSets"][0]["bindings"][1]["routeId"] =
        value["pathSets"][0]["bindings"][0]["routeId"].clone();
    assert!(
        compile(&spec(value.clone()), &catalog)
            .unwrap_err()
            .message
            .contains("share egress resources")
    );
    value["workload"]["microbatches"] = json!(1);
    assert!(compile(&spec(value), &catalog).is_ok());
}

#[test]
fn stage_microbatch_limit_is_independent_of_the_expanded_task_limit() {
    let catalog = catalog(1_000_000_000_000);
    let result = compile(&spec(pipeline(&catalog, 8, 1024, 1, 1)), &catalog).unwrap();
    assert_eq!(result.counts.tasks, 15 * 1024);
    assert!(result.counts.tasks + result.counts.edges < 131_072);
    assert_eq!(result.plans[0].message_last_tasks.len(), 1024);
    assert_eq!(
        compile_stage(&spec(pipeline(&catalog, 9, 1024, 1, 1)), &catalog)
            .unwrap_err()
            .message,
        "Stage and microbatch product exceeds 8192."
    );
}
