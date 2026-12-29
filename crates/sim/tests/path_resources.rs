#![cfg(feature = "labs")]
//! Private service plans. These tests do not prove scheduled Path completion.
use cogore_content::{
    EthernetForward, HardwareProfile, Medium, PcieGeneration, PhysicsCatalog, Ps, StackMode,
    path::*,
};
use cogore_sim::physical_timing;
use serde_json::{Value, json};

#[path = "../../content/src/path/validate_graph.rs"]
mod graph;
#[path = "../src/labs/path/compile_resources.rs"]
mod resources;
#[path = "../../content/src/path/validate_workload.rs"]
mod workload;

use resources::{
    CompiledResources, CompiledTransfer, DelayKind, FixedTerm, PayloadPurpose, ServiceLaw,
    TransferFrame, compile_resources, compile_transfer,
};

fn catalog() -> PhysicsCatalog {
    let mut value: Value = serde_json::from_str(include_str!(
        "../../../packages/content/catalog/physics.json"
    ))
    .unwrap();
    value["profiles"] = json!([
        {"kind":"ethernetPort","id":"eth.source","rateBps":400_000_000_000_u64,"fixedPs":"17000","forward":{"kind":"source"}},
        {"kind":"ethernetPort","id":"eth.store","rateBps":400_000_000_000_u64,"fixedPs":"19000","forward":{"kind":"storeAndForward"}},
        {"kind":"ethernetPort","id":"eth.cut","rateBps":400_000_000_000_u64,"fixedPs":"23000","forward":{"kind":"cutThrough","headerReadBytes":14}},
        {"kind":"rawPort","id":"raw.peer","rateBps":400_000_000_000_u64,"fixedPs":"17000"},
        {"kind":"rawPort","id":"raw.other","rateBps":200_000_000_000_u64,"fixedPs":"27000"},
        {"kind":"pcie","id":"pcie.test","generation":"gen5","laneRateBps":32_000_000_000_u64,"codingDataBits":128,"codingWireBits":130,"fixedPs":"31000"},
        {"kind":"nicReceive","id":"nic.test","fixedPs":"33000"},
        {"kind":"stack","id":"stack.kernel","mode":"kernel","sendPs":"6250000","receivePs":"7000000"},
        {"kind":"stack","id":"stack.bypass","mode":"bypass","sendPs":"2500000","receivePs":"3000000"},
        {"kind":"stack","id":"stack.rdma","mode":"rdma","sendPs":"900000","receivePs":"1100000"},
        {"kind":"deviceDelay","id":"device.fast","fixedPs":"100000"},
        {"kind":"deviceDelay","id":"device.slow","fixedPs":"100000000"},
        {"kind":"gpu","id":"gpu.test","hbmCapacityBytes":1_000_000_000,"hbmBytesPerSecond":1_000_000_000_000_u64,
            "peerBytesPerSecond":50_000_000_000_u64,"peerTotalBytesPerSecond":100_000_000_000_u64,"transferFixedPs":"17000",
            "precisions":[{"precision":"fp16","operationsPerSecond":1_000_000_000_000_u64}]},
        {"kind":"gpu","id":"gpu.other","hbmCapacityBytes":1_000_000_000,"hbmBytesPerSecond":1_000_000_000_000_u64,
            "peerBytesPerSecond":25_000_000_000_u64,"peerTotalBytesPerSecond":50_000_000_000_u64,"transferFixedPs":"27000",
            "precisions":[{"precision":"fp16","operationsPerSecond":1_000_000_000_000_u64}]}
    ]);
    PhysicsCatalog::parse_json(&value.to_string()).unwrap()
}

fn id(value: &str) -> PathId {
    PathId::new(value).unwrap()
}

fn fixture(catalog: &PhysicsCatalog, kind: &str) -> Value {
    let (resource, segment, message) = match kind {
        "ethernet" => (
            json!({"kind":"ethernetEgress","id":"r","ownerNode":"a","port":"out","profileId":"eth.source","mtuPayloadBytes":1500,
                "queue":{"capacityBytes":4096,"maxFrames":2}}),
            json!({"kind":"wire","id":"wire","from":"a","to":"b","resourceId":"r","geometryId":"g","medium":"vacuum"}),
            json!({"kind":"payload","bytes":1500}),
        ),
        "raw" => (
            json!({"kind":"rawEgress","id":"r","ownerNode":"a","port":"out","profileId":"raw.peer",
                "queue":{"capacityBytes":4096,"maxFrames":2}}),
            json!({"kind":"wire","id":"wire","from":"a","to":"b","resourceId":"r","geometryId":"g","medium":"vacuum"}),
            json!({"kind":"raw","bytes":1500}),
        ),
        "pcie" => (
            json!({"kind":"pcieEgress","id":"r","ownerNode":"a","port":"out","profileId":"pcie.test","lanes":16,
                "queue":{"capacityBytes":4096,"maxFrames":2}}),
            json!({"kind":"bus","id":"wire","from":"a","to":"b","resourceId":"r"}),
            json!({"kind":"raw","bytes":1500}),
        ),
        _ => panic!("Unknown fixture kind"),
    };
    json!({
        "kind":"path","schema":1,"physics":{"version":catalog.version,"sha256":physics_catalog_hash(catalog).unwrap()},
        "horizonPs":"1000000000","nodes":[{"id":"a","device":{"kind":"endpoint"}},{"id":"b","device":{"kind":"endpoint"}}],
        "distances":[],"geometries":[{"kind":"length","id":"g","lengthUm":100_000_000}],
        "resources":[resource],"segments":[segment],"routes":[{"id":"route","segments":["wire"]}],
        "pathSets":[{"id":"set","bindings":[{"slot":"forward","routeId":"route"}]}],
        "workload":{"kind":"oneWay","routeSlot":"forward","message":message,"releasePs":"0"},"controls":[]
    })
}

fn parse(value: Value) -> PathSpec {
    serde_json::from_value(value).unwrap()
}

fn compile(value: Value, catalog: &PhysicsCatalog) -> CompiledResources {
    let spec = parse(value);
    graph::validate_graph(&spec, catalog).unwrap();
    workload::validate_workload(&spec, catalog).unwrap();
    compile_resources(&spec, catalog).unwrap()
}

fn transfer(
    compiled: &CompiledResources,
    frame: TransferFrame,
    header: Option<u8>,
) -> CompiledTransfer {
    compile_transfer(compiled, &id("r"), frame, header).unwrap()
}

fn payload(bytes: u64) -> TransferFrame {
    TransferFrame::PayloadChunk {
        bytes,
        purpose: PayloadPurpose::Ordinary,
    }
}

fn ratio(value: physical_timing::RatioPs, numerator: u128, denominator: u128) {
    assert_eq!(
        (value.numerator(), value.denominator()),
        (numerator, denominator)
    );
}

fn rejected(spec: &PathSpec, catalog: &PhysicsCatalog, expected: &str) {
    // Check this compiler directly. Prior graph rejection must not hide a defect.
    let error = compile_resources(spec, catalog).unwrap_err().to_string();
    assert!(
        error.contains(expected),
        "Expected {expected:?}, got {error}"
    );
}

fn selected<'a>(catalog: &'a mut PhysicsCatalog, name: &str) -> &'a mut HardwareProfile {
    catalog
        .profiles
        .iter_mut()
        .find(|row| row.id() == name)
        .unwrap()
}

fn delay_only(value: &mut Value, rows: Vec<Value>) {
    value["resources"] = json!([]);
    value["segments"] = json!(rows);
    value["routes"][0]["segments"] = json!(
        value["segments"]
            .as_array()
            .unwrap()
            .iter()
            .map(|row| row["id"].clone())
            .collect::<Vec<_>>()
    );
    value["workload"]["message"] = json!({"kind":"raw","bytes":1});
}

#[test]
fn raw_service_has_one_separate_fixed_cost_and_no_ethernet_overhead() {
    let catalog = catalog();
    let compiled = compile(fixture(&catalog, "raw"), &catalog);
    let result = transfer(&compiled, TransferFrame::Raw { bytes: 1500 }, None);
    assert_eq!(result.resource_id, id("r"));
    assert_eq!(result.reservation_bytes, 1500);
    ratio(result.tail_ps, 30000, 1);
    ratio(result.occupancy_ps, 30000, 1);
    assert_eq!(result.header_ps, None);
    assert_eq!(result.fixed_ps.get(), 17000);
    assert_eq!(result.fixed_term, FixedTerm::Device);
    let resource = &compiled.resources[&id("r")];
    assert_eq!(
        (&resource.id, &resource.owner_node, &resource.port),
        (&id("r"), &id("a"), &id("out"))
    );
    assert_eq!(resource.profile_id.as_str(), "raw.peer");
    assert!(compiled.delays.is_empty());
}

#[test]
fn complete_mac_frames_and_payload_chunks_have_distinct_exact_service() {
    let catalog = catalog();
    let compiled = compile(fixture(&catalog, "ethernet"), &catalog);
    for (frame, reservation, tail, occupancy) in [
        (TransferFrame::EthernetMac { bytes: 64 }, 64, 1440, 1680),
        (
            TransferFrame::EthernetMac { bytes: 1500 },
            1500,
            30160,
            30400,
        ),
        (payload(1500), 1518, 30520, 30760),
        (payload(46), 64, 1440, 1680),
        (payload(47), 65, 1460, 1700),
        (
            TransferFrame::PayloadChunk {
                bytes: 0,
                purpose: PayloadPurpose::RttResponse,
            },
            64,
            1440,
            1680,
        ),
    ] {
        let result = transfer(&compiled, frame, None);
        assert_eq!(result.reservation_bytes, reservation);
        ratio(result.tail_ps, tail, 1);
        ratio(result.occupancy_ps, occupancy, 1);
        assert_eq!(result.header_ps, None);
        assert_eq!(result.fixed_ps.get(), 17000);
    }
}

#[test]
fn source_chunks_keep_each_frame_cost_without_segmenting_a_large_chunk() {
    let catalog = catalog();
    let compiled = compile(fixture(&catalog, "ethernet"), &catalog);
    let first = transfer(&compiled, payload(1500), None);
    let second = transfer(&compiled, payload(1), None);
    assert_eq!(first.reservation_bytes + second.reservation_bytes, 1582);
    ratio(first.tail_ps.checked_add(second.tail_ps).unwrap(), 31960, 1);
    ratio(
        first.occupancy_ps.checked_add(second.occupancy_ps).unwrap(),
        32440,
        1,
    );
    assert!(compile_transfer(&compiled, &id("r"), payload(1501), None).is_err());
}

#[test]
fn downstream_header_observation_does_not_use_the_current_port_threshold() {
    let catalog = catalog();
    for (profile, expected_forward, fixed) in [
        ("eth.source", EthernetForward::Source {}, 17000),
        ("eth.store", EthernetForward::StoreAndForward {}, 19000),
        (
            "eth.cut",
            EthernetForward::CutThrough {
                header_read_bytes: 14,
            },
            23000,
        ),
    ] {
        let mut value = fixture(&catalog, "ethernet");
        value["resources"][0]["profileId"] = json!(profile);
        let compiled = compile(value, &catalog);
        let ServiceLaw::Ethernet { forward, .. } = &compiled.resources[&id("r")].service else {
            panic!()
        };
        assert_eq!(*forward, expected_forward);
        for (threshold, expected) in [(14, 440), (64, 1440)] {
            let result = transfer(
                &compiled,
                TransferFrame::EthernetMac { bytes: 1500 },
                Some(threshold),
            );
            ratio(result.header_ps.unwrap(), expected, 1);
            ratio(result.tail_ps, 30160, 1);
            ratio(result.occupancy_ps, 30400, 1);
            assert_eq!(result.fixed_ps.get(), fixed);
        }
    }
}

#[test]
fn pcie_keeps_exact_coding_and_lane_ratios() {
    for (rate, lanes, data, wire, bytes, numerator, denominator, ceiling) in [
        (
            32_000_000_000_u64,
            16,
            128,
            130,
            1500,
            3_046_875_u128,
            128,
            23804,
        ),
        (8_000_000_000, 1, 128, 130, 4096, 4_160_000, 1, 4_160_000),
        (1, 1, 2, 3, 1, 12_000_000_000_000, 1, 12_000_000_000_000),
        (1_000_000_000_000_000, 16, 1, 1, 1, 1, 2000, 1),
    ] {
        let mut catalog = catalog();
        let HardwareProfile::Pcie {
            lane_rate_bps,
            coding_data_bits,
            coding_wire_bits,
            ..
        } = selected(&mut catalog, "pcie.test")
        else {
            panic!()
        };
        *lane_rate_bps = rate;
        *coding_data_bits = data;
        *coding_wire_bits = wire;
        let mut value = fixture(&catalog, "pcie");
        value["resources"][0]["lanes"] = json!(lanes);
        let compiled = compile(value, &catalog);
        let result = transfer(&compiled, TransferFrame::Raw { bytes }, None);
        ratio(result.tail_ps, numerator, denominator);
        assert_eq!(result.tail_ps, result.occupancy_ps);
        assert_eq!(result.tail_ps.ceil().unwrap().get(), ceiling);
        assert_eq!(result.reservation_bytes, bytes);
        assert_eq!(result.header_ps, None);
        assert_eq!(result.fixed_ps.get(), 31000);
        assert!(matches!(
            compiled.resources[&id("r")].service,
            ServiceLaw::Pcie {
                generation: PcieGeneration::Gen5,
                ..
            }
        ));
    }
}

#[test]
fn raw_and_ethernet_keep_sub_picosecond_ratios_and_valid_mtu_edges() {
    let mut catalog = catalog();
    for name in ["raw.peer", "eth.source"] {
        match selected(&mut catalog, name) {
            HardwareProfile::RawPort { rate_bps, .. }
            | HardwareProfile::EthernetPort { rate_bps, .. } => {
                *rate_bps = 1_000_000_000_000_000;
            }
            _ => panic!(),
        }
    }
    let raw = compile(fixture(&catalog, "raw"), &catalog);
    let raw = transfer(&raw, TransferFrame::Raw { bytes: 1 }, None);
    ratio(raw.tail_ps, 1, 125);
    ratio(raw.occupancy_ps, 1, 125);
    assert_eq!(raw.tail_ps.ceil().unwrap().get(), 1);
    let ethernet = compile(fixture(&catalog, "ethernet"), &catalog);
    let frame = transfer(
        &ethernet,
        TransferFrame::EthernetMac { bytes: 64 },
        Some(14),
    );
    ratio(frame.tail_ps, 72, 125);
    ratio(frame.occupancy_ps, 84, 125);
    ratio(frame.header_ps.unwrap(), 22, 125);
    for mtu in [46, 9000] {
        let mut value = fixture(&catalog, "ethernet");
        value["resources"][0]["mtuPayloadBytes"] = json!(mtu);
        let compiled = compile(value, &catalog);
        let frame = transfer(&compiled, payload(mtu), None);
        assert_eq!(frame.reservation_bytes, mtu + 18);
        assert!(compile_transfer(&compiled, &id("r"), payload(mtu + 1), None).is_err());
    }
}

#[test]
fn a_service_can_exceed_the_horizon_but_not_the_ps_integer_bound() {
    let mut catalog = catalog();
    let HardwareProfile::RawPort { rate_bps, .. } = selected(&mut catalog, "raw.peer") else {
        panic!()
    };
    *rate_bps = 1;
    let compiled = compile(fixture(&catalog, "raw"), &catalog);
    let result = transfer(&compiled, TransferFrame::Raw { bytes: 1_048_576 }, None);
    ratio(result.tail_ps, 8_388_608_000_000_000_000, 1);
    assert_eq!(
        result.tail_ps.ceil().unwrap().get(),
        8_388_608_000_000_000_000
    );
    let error = compile_transfer(
        &compiled,
        &id("r"),
        TransferFrame::Raw {
            bytes: 1_099_511_627_776,
        },
        None,
    )
    .unwrap_err();
    assert!(error.message.contains("integer bound"));
}

#[test]
fn pcie_overflow_rejects_without_clamping_or_truncating_its_rate() {
    let mut catalog = catalog();
    let HardwareProfile::Pcie {
        lane_rate_bps,
        coding_data_bits,
        coding_wire_bits,
        ..
    } = selected(&mut catalog, "pcie.test")
    else {
        panic!()
    };
    *lane_rate_bps = 1;
    *coding_data_bits = 1;
    *coding_wire_bits = 1024;
    let compiled = compile(fixture(&catalog, "pcie"), &catalog);
    let error = compile_transfer(
        &compiled,
        &id("r"),
        TransferFrame::Raw {
            bytes: 1_099_511_627_776,
        },
        None,
    )
    .unwrap_err();
    assert!(error.message.contains("integer bound"));
}

#[test]
fn fixed_term_ownership_changes_the_label_without_adding_cost() {
    let catalog = catalog();
    for kind in ["ethernet", "raw", "pcie"] {
        for owner in [
            "endpoint",
            "switch",
            "nic",
            "stack",
            "bus",
            "city",
            "landing",
            "ground",
            "satellite",
            "tower",
        ] {
            let mut value = fixture(&catalog, kind);
            value["nodes"][0]["device"] = json!({"kind":owner});
            let compiled = compile(value, &catalog);
            let result = transfer(
                &compiled,
                if kind == "ethernet" {
                    payload(1500)
                } else {
                    TransferFrame::Raw { bytes: 1500 }
                },
                None,
            );
            assert_eq!(
                result.fixed_term,
                if owner == "switch" {
                    FixedTerm::Switching
                } else {
                    FixedTerm::Device
                }
            );
            assert_eq!(
                result.fixed_ps.get(),
                if kind == "pcie" { 31000 } else { 17000 }
            );
            assert!(compiled.delays.is_empty());
        }
    }
}

#[test]
fn gpu_peer_rate_and_fixed_cost_match_the_selected_profiles_once() {
    let catalog = catalog();
    let mut value = fixture(&catalog, "raw");
    value["nodes"][0]["device"] = json!({"kind":"gpu","profileId":"gpu.test"});
    let compiled = compile(value.clone(), &catalog);
    let result = transfer(&compiled, TransferFrame::Raw { bytes: 1500 }, None);
    assert_eq!(result.fixed_ps.get(), 17000);
    assert_eq!(result.fixed_term, FixedTerm::Device);
    ratio(result.tail_ps, 30000, 1);

    value["nodes"][0]["device"]["profileId"] = json!("gpu.other");
    rejected(&parse(value.clone()), &catalog, "one-direction peer rate");
    value["resources"][0]["profileId"] = json!("raw.other");
    let changed = compile(value, &catalog);
    let result = transfer(&changed, TransferFrame::Raw { bytes: 1500 }, None);
    assert_eq!(result.fixed_ps.get(), 27000);
    ratio(result.tail_ps, 60000, 1);

    for altered in ["raw.peer", "gpu.test"] {
        let mut catalog = catalog.clone();
        match selected(&mut catalog, altered) {
            HardwareProfile::RawPort { fixed_ps, .. } => *fixed_ps = Ps::new(17001),
            HardwareProfile::Gpu {
                transfer_fixed_ps, ..
            } => *transfer_fixed_ps = Ps::new(17001),
            _ => panic!(),
        }
        let mut value = fixture(&catalog, "raw");
        value["nodes"][0]["device"] = json!({"kind":"gpu","profileId":"gpu.test"});
        rejected(&parse(value), &catalog, "GPU transfer fixed cost");
    }
}

#[test]
fn gpu_peer_equality_does_not_replace_independent_ethernet_or_pcie_service() {
    let catalog = catalog();
    for kind in ["ethernet", "pcie"] {
        let mut value = fixture(&catalog, kind);
        value["nodes"][0]["device"] = json!({"kind":"gpu","profileId":"gpu.other"});
        let compiled = compile(value, &catalog);
        assert_eq!(
            compiled.resources[&id("r")].fixed_ps.get(),
            if kind == "pcie" { 31000 } else { 17000 }
        );
        assert_eq!(compiled.resources[&id("r")].fixed_term, FixedTerm::Device);
    }
}

#[test]
fn stack_direction_nic_and_device_actions_have_one_explicit_owner() {
    let catalog = catalog();
    let mut value = fixture(&catalog, "raw");
    let mut rows = Vec::new();
    for (at, profile) in ["stack.kernel", "stack.bypass", "stack.rdma"]
        .iter()
        .enumerate()
    {
        for direction in ["send", "receive"] {
            rows.push(
                json!({"kind":"delay","id":format!("stack-{at}-{direction}"),"from":"a","to":"a",
                "delay":{"kind":"stack","profileId":profile,"direction":direction}}),
            );
        }
    }
    for (kind, profile) in [("nicReceive", "nic.test"), ("device", "device.fast")] {
        rows.push(json!({"kind":"delay","id":kind,"from":"a","to":"a","delay":{"kind":kind,"profileId":profile}}));
    }
    delay_only(&mut value, rows);
    let compiled = compile(value, &catalog);
    assert!(compiled.resources.is_empty());
    assert_eq!(compiled.delays.len(), 8);
    for (at, mode, send, receive) in [
        (0, StackMode::Kernel, 6250000, 7000000),
        (1, StackMode::Bypass, 2500000, 3000000),
        (2, StackMode::Rdma, 900000, 1100000),
    ] {
        for (direction, label, expected) in [
            (StackDirection::Send, "send", send),
            (StackDirection::Receive, "receive", receive),
        ] {
            let name = id(&format!("stack-{at}-{label}"));
            let delay = &compiled.delays[&name];
            assert_eq!(delay.id, name);
            assert_eq!((&delay.from, &delay.to), (&id("a"), &id("a")));
            assert_eq!(delay.fixed_ps.get(), expected);
            assert_eq!(delay.fixed_term, FixedTerm::Stack);
            assert_eq!(delay.kind, DelayKind::Stack { mode, direction });
            assert_eq!(
                delay.profile_id.as_str(),
                format!("stack.{}", mode.as_str())
            );
        }
    }
    assert_eq!(
        compiled.delays[&id("nicReceive")].kind,
        DelayKind::NicReceive
    );
    assert_eq!(compiled.delays[&id("nicReceive")].fixed_ps.get(), 33000);
    assert_eq!(
        compiled.delays[&id("nicReceive")].fixed_term,
        FixedTerm::Device
    );
    assert_eq!(compiled.delays[&id("device")].kind, DelayKind::Device);
    assert_eq!(compiled.delays[&id("device")].fixed_term, FixedTerm::Device);
    assert_eq!(compiled.delays[&id("device")].fixed_ps.get(), 100000);
}

#[test]
fn kernel_bypass_difference_is_cost_resolution_not_measured_rtt() {
    let catalog = catalog();
    let costs: Vec<u64> = ["stack.kernel", "stack.bypass"]
        .iter()
        .map(|profile| {
            let mut value = fixture(&catalog, "raw");
            delay_only(
                &mut value,
                (0..4)
                    .map(|at| {
                        json!({"kind":"delay","id":format!("d-{at}"),"from":"a","to":"a",
            "delay":{"kind":"stack","profileId":profile,"direction":"send"}})
                    })
                    .collect(),
            );
            compile(value, &catalog)
                .delays
                .values()
                .map(|row| row.fixed_ps.get())
                .sum()
        })
        .collect();
    assert_eq!(costs, [25_000_000, 10_000_000]);
    assert_eq!(costs[0] - costs[1], 15_000_000);
}

#[test]
fn metal01_resolves_fifty_distinct_actions_without_byte_service() {
    let catalog = catalog();
    let mut value = fixture(&catalog, "raw");
    delay_only(
        &mut value,
        (0..50)
            .map(|at| {
                json!({"kind":"delay","id":format!("delay-{at}"),"from":"a","to":"a",
        "delay":{"kind":"device","profileId":if at < 40 { "device.fast" } else { "device.slow" }}})
            })
            .collect(),
    );
    let compiled = compile(value, &catalog);
    assert!(compiled.resources.is_empty());
    assert_eq!(compiled.delays.len(), 50);
    assert_eq!(
        compiled
            .delays
            .values()
            .filter(|row| row.fixed_ps.get() == 100000)
            .count(),
        40
    );
    assert_eq!(
        compiled
            .delays
            .values()
            .filter(|row| row.fixed_ps.get() == 100000000)
            .count(),
        10
    );
    assert_eq!(
        compiled
            .delays
            .values()
            .map(|row| row.fixed_ps.get())
            .sum::<u64>(),
        1_004_000_000
    );
}

#[test]
fn queue_limits_are_metadata_and_zero_capacity_is_valid() {
    let catalog = catalog();
    for (capacity, frames) in [(0, 0), (16_777_216, 8192)] {
        let mut value = fixture(&catalog, "ethernet");
        value["resources"][0]["queue"] = json!({"capacityBytes":capacity,"maxFrames":frames});
        let compiled = compile(value, &catalog);
        assert_eq!(
            compiled.resources[&id("r")].queue,
            QueueLimit {
                capacity_bytes: capacity,
                max_frames: frames
            }
        );
        ratio(
            transfer(&compiled, payload(1500), None).occupancy_ps,
            30760,
            1,
        );
    }
    let mut value = fixture(&catalog, "raw");
    value["resources"][0]["queue"]["maxFrames"] = json!(8192);
    let mut other = value["resources"][0].clone();
    other["id"] = json!("unused");
    other["port"] = json!("unused");
    other["queue"]["maxFrames"] = json!(1);
    value["resources"].as_array_mut().unwrap().push(other);
    rejected(&parse(value), &catalog, "at most 8192");
}

#[test]
fn unused_resources_and_delays_compile_and_still_check_their_profiles() {
    let catalog = catalog();
    let mut value = fixture(&catalog, "raw");
    let mut other = value["resources"][0].clone();
    other["id"] = json!("unused");
    other["port"] = json!("unused");
    value["resources"].as_array_mut().unwrap().push(other);
    let mut unused_wire = value["segments"][0].clone();
    unused_wire["id"] = json!("unused-wire");
    unused_wire["resourceId"] = json!("unused");
    value["segments"].as_array_mut().unwrap().push(unused_wire);
    value["segments"].as_array_mut().unwrap().push(
        json!({"kind":"delay","id":"unused-delay","from":"b","to":"b",
        "delay":{"kind":"nicReceive","profileId":"nic.test"}}),
    );
    let compiled = compile(value.clone(), &catalog);
    assert_eq!(compiled.resources.len(), 2);
    assert_eq!(compiled.delays.len(), 1);
    value["resources"][1]["profileId"] = json!("missing");
    rejected(
        &parse(value.clone()),
        &catalog,
        "hardware profile does not exist",
    );
    value["resources"][1]["profileId"] = json!("raw.peer");
    value["segments"][2]["delay"]["profileId"] = json!("raw.peer");
    rejected(&parse(value), &catalog, "match the delay kind");
}

#[test]
fn missing_references_and_wrong_profile_kinds_reject_in_this_stage() {
    let catalog = catalog();
    for (kind, wrong) in [
        ("ethernet", "raw.peer"),
        ("raw", "pcie.test"),
        ("pcie", "eth.source"),
    ] {
        let mut value = fixture(&catalog, kind);
        value["resources"][0]["profileId"] = json!(wrong);
        rejected(&parse(value), &catalog, "match the resource kind");
    }
    let mut value = fixture(&catalog, "raw");
    value["resources"][0]["ownerNode"] = json!("missing");
    rejected(&parse(value), &catalog, "resource owner does not exist");
    let mut value = fixture(&catalog, "raw");
    value["nodes"][0]["device"] = json!({"kind":"gpu","profileId":"missing"});
    rejected(
        &parse(value.clone()),
        &catalog,
        "hardware profile does not exist",
    );
    value["nodes"][0]["device"]["profileId"] = json!("raw.peer");
    rejected(&parse(value), &catalog, "GPU node needs a GPU profile");
    let mut value = fixture(&catalog, "raw");
    delay_only(
        &mut value,
        vec![json!({"kind":"delay","id":"d","from":"a","to":"missing",
        "delay":{"kind":"device","profileId":"device.fast"}})],
    );
    rejected(&parse(value), &catalog, "delay endpoint does not exist");
    let compiled = compile(fixture(&catalog, "raw"), &catalog);
    assert!(
        compile_transfer(
            &compiled,
            &id("missing"),
            TransferFrame::Raw { bytes: 1 },
            None
        )
        .is_err()
    );
}

#[test]
fn duplicate_physical_ports_reject_without_relying_on_graph_validation() {
    let catalog = catalog();
    let mut value = fixture(&catalog, "raw");
    let mut second = value["resources"][0].clone();
    second["id"] = json!("second");
    value["resources"].as_array_mut().unwrap().push(second);
    rejected(&parse(value), &catalog, "physical output port");
}

#[test]
fn transfer_framing_zero_size_and_observation_bounds_reject() {
    let catalog = catalog();
    let ethernet = compile(fixture(&catalog, "ethernet"), &catalog);
    for frame in [
        payload(0),
        payload(1501),
        payload(u64::MAX),
        TransferFrame::EthernetMac { bytes: 63 },
        TransferFrame::EthernetMac { bytes: 1519 },
        TransferFrame::Raw { bytes: 64 },
    ] {
        assert!(compile_transfer(&ethernet, &id("r"), frame, None).is_err());
    }
    for threshold in [0, 13, 65, 255] {
        assert!(compile_transfer(&ethernet, &id("r"), payload(1500), Some(threshold)).is_err());
    }
    for kind in ["raw", "pcie"] {
        let compiled = compile(fixture(&catalog, kind), &catalog);
        for frame in [
            payload(1),
            TransferFrame::EthernetMac { bytes: 64 },
            TransferFrame::Raw { bytes: 0 },
            TransferFrame::Raw {
                bytes: 1_099_511_627_777,
            },
            TransferFrame::Raw { bytes: u64::MAX },
        ] {
            assert!(compile_transfer(&compiled, &id("r"), frame, None).is_err());
        }
        assert!(
            compile_transfer(
                &compiled,
                &id("r"),
                TransferFrame::Raw { bytes: 1 },
                Some(14)
            )
            .is_err()
        );
        assert!(
            compile_transfer(
                &compiled,
                &id("r"),
                TransferFrame::Raw {
                    bytes: 1_099_511_627_776
                },
                None
            )
            .is_ok()
        );
    }
}

#[test]
fn programmatic_mtu_lane_and_queue_bounds_reject_before_compilation() {
    let catalog = catalog();
    for mtu in [0, 45, 9001, u64::MAX] {
        let mut spec = parse(fixture(&catalog, "ethernet"));
        let PathResource::EthernetEgress {
            mtu_payload_bytes, ..
        } = &mut spec.resources[0]
        else {
            panic!()
        };
        *mtu_payload_bytes = mtu;
        rejected(&spec, &catalog, "path");
    }
    for count in [0, 3, 32, u64::MAX] {
        let mut spec = parse(fixture(&catalog, "pcie"));
        let PathResource::PcieEgress { lanes, .. } = &mut spec.resources[0] else {
            panic!()
        };
        *lanes = count;
        rejected(&spec, &catalog, "path");
    }
    for (bytes, frames) in [(16_777_217, 0), (0, 8193)] {
        let mut spec = parse(fixture(&catalog, "raw"));
        let PathResource::RawEgress { queue, .. } = &mut spec.resources[0] else {
            panic!()
        };
        *queue = QueueLimit {
            capacity_bytes: bytes,
            max_frames: frames,
        };
        rejected(&spec, &catalog, "path");
    }
}

#[test]
fn invalid_catalog_rates_fixed_times_and_coding_bounds_reject() {
    let original = catalog();
    let spec = parse(fixture(&original, "pcie"));
    for rate in [0, 1_000_000_000_000_001, u64::MAX] {
        for name in ["eth.source", "raw.peer", "pcie.test"] {
            let mut catalog = original.clone();
            match selected(&mut catalog, name) {
                HardwareProfile::EthernetPort { rate_bps, .. }
                | HardwareProfile::RawPort { rate_bps, .. } => *rate_bps = rate,
                HardwareProfile::Pcie { lane_rate_bps, .. } => *lane_rate_bps = rate,
                _ => panic!(),
            }
            rejected(&spec, &catalog, "profiles");
        }
    }
    for (data, wire) in [(0, 130), (128, 0), (1025, 1025), (130, 128)] {
        let mut catalog = original.clone();
        let HardwareProfile::Pcie {
            coding_data_bits,
            coding_wire_bits,
            ..
        } = selected(&mut catalog, "pcie.test")
        else {
            panic!()
        };
        *coding_data_bits = data;
        *coding_wire_bits = wire;
        rejected(&spec, &catalog, "profiles");
    }
    let mut catalog = original.clone();
    let HardwareProfile::RawPort { fixed_ps, .. } = selected(&mut catalog, "raw.peer") else {
        panic!()
    };
    *fixed_ps = Ps::new(3_600_000_000_000_001);
    rejected(&spec, &catalog, "profiles");
}

#[test]
fn physics_binding_rejects_a_changed_valid_catalog_or_version() {
    let catalog = catalog();
    let spec = parse(fixture(&catalog, "raw"));
    let mut changed = catalog.clone();
    let HardwareProfile::RawPort { fixed_ps, .. } = selected(&mut changed, "raw.peer") else {
        panic!()
    };
    *fixed_ps = Ps::new(17001);
    changed.validate().unwrap();
    rejected(&spec, &changed, "physics.sha256");
    let mut changed = catalog.clone();
    changed.version = "physics-other".to_owned();
    changed.validate().unwrap();
    rejected(&spec, &changed, "physics.version");
}

#[test]
fn input_bytes_stay_unchanged_and_profile_lookup_uses_ids() {
    let catalog = catalog();
    let spec = parse(fixture(&catalog, "ethernet"));
    let before = serde_json::to_vec(&spec).unwrap();
    let catalog_before = serde_json::to_vec(&catalog).unwrap();
    let result = compile_resources(&spec, &catalog).unwrap();
    transfer(&result, payload(1500), Some(64));
    assert!(compile_transfer(&result, &id("r"), payload(0), None).is_err());
    assert_eq!(serde_json::to_vec(&spec).unwrap(), before);
    assert_eq!(serde_json::to_vec(&catalog).unwrap(), catalog_before);
    let mut reordered = catalog.clone();
    reordered.profiles.reverse();
    let changed = compile(fixture(&reordered, "ethernet"), &reordered);
    assert_eq!(result, changed);
    let mut invalid = spec.clone();
    let PathResource::EthernetEgress { profile_id, .. } = &mut invalid.resources[0] else {
        panic!()
    };
    *profile_id = ProfileId::new("missing").unwrap();
    let before_error = serde_json::to_vec(&invalid).unwrap();
    assert!(compile_resources(&invalid, &catalog).is_err());
    assert_eq!(serde_json::to_vec(&invalid).unwrap(), before_error);
}
