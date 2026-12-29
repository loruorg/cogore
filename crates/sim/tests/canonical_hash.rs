use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
    collections::BTreeMap,
};

use cogore_content::{BoardSnapshot, Event, LevelSpec};
pub use cogore_sim::{SimInput, SimOptions, TestReport, VisualBudget};
use serde::{Serialize, ser::SerializeMap};

#[path = "../src/canonical_hash.rs"]
mod canonical_hash;
#[path = "support/canonical_hash_dyn.rs"]
mod dynamic_writer;

struct MeasuredAllocator;
thread_local! {
    static ENABLED: Cell<bool> = const { Cell::new(false) };
    static LIVE: Cell<isize> = const { Cell::new(0) };
    static PEAK: Cell<usize> = const { Cell::new(0) };
}
fn record(bytes: isize) {
    if ENABLED.try_with(Cell::get).unwrap_or(false) {
        LIVE.with(|value| {
            value.set(value.get() + bytes);
            PEAK.with(|peak| peak.set(peak.get().max(value.get().max(0) as usize)));
        });
    }
}
unsafe impl GlobalAlloc for MeasuredAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let pointer = unsafe { System.alloc(layout) };
        if !pointer.is_null() {
            record(layout.size() as isize);
        }
        pointer
    }
    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        record(-(layout.size() as isize));
        unsafe { System.dealloc(pointer, layout) };
    }
    unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        let pointer = unsafe { System.realloc(pointer, layout, size) };
        if !pointer.is_null() {
            record(size as isize - layout.size() as isize);
        }
        pointer
    }
}
#[global_allocator]
static ALLOCATOR: MeasuredAllocator = MeasuredAllocator;

fn measured<T>(operation: impl FnOnce() -> T) -> (T, usize) {
    LIVE.set(0);
    PEAK.set(0);
    ENABLED.set(true);
    let value = operation();
    ENABLED.set(false);
    (value, PEAK.get())
}
fn input() -> SimInput {
    let level: LevelSpec = serde_json::from_str(include_str!(
        "../../../packages/content/levels/signal/signal-01.json"
    ))
    .unwrap();
    let board = serde_json::from_str(include_str!(
        "../../../packages/content/levels/signal/signal-01.ref.json"
    ))
    .unwrap();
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
fn oracle(
    input: &SimInput,
    board: &BoardSnapshot,
    events: &[Event],
    report: &TestReport,
) -> Vec<u8> {
    let mut old = input.clone();
    old.options.visual = false;
    old.options.visual_budget = VisualBudget::default();
    old.board = board.clone();
    old.level.events.extend_from_slice(events);
    serde_json::to_vec(&(serde_json::to_value(&old).unwrap(), report)).unwrap()
}
fn assert_bytes(input: &SimInput, board: &BoardSnapshot, events: &[Event], report: &TestReport) {
    let old = oracle(input, board, events, report);
    let mut baseline = Vec::new();
    dynamic_writer::write(&mut baseline, input, board, events, report).unwrap();
    assert_eq!(baseline, old);
    assert_eq!(
        dynamic_writer::hash(input, board, events, report),
        *blake3::hash(&old).as_bytes()
    );
    let mut new = Vec::new();
    canonical_hash::write(&mut new, input, board, events, report).unwrap();
    assert_eq!(new, old);
    assert_eq!(
        canonical_hash::hash(input, board, events, report),
        *blake3::hash(&old).as_bytes()
    );
}

#[test]
fn overrides_preserve_old_bytes_and_do_not_change_input() {
    let mut input = input();
    input.seed = u64::MAX;
    input.level.events = vec![Event::LinkLatency {
        at: 0.1,
        connection: input.board.connections[0].id.clone(),
        ms: 0.0,
        duration: None,
    }];
    let initial = input.board.clone();
    input.checkpoints.push(cogore_content::BoardCheckpoint {
        tick: 10,
        board: initial.clone(),
    });
    input.board.parts[0].x += 100.0;
    input.options.visual = true;
    input.options.visual_budget.global_per_second = 900;
    input.options.stop_on_fail = true;
    input.options.hint_tier = 2;
    let before = serde_json::to_vec(&input).unwrap();
    let injected = vec![
        Event::Cut {
            at: 2.0,
            connection: initial.connections[0].id.clone(),
            duration: Some(1.0),
        },
        Event::Heal {
            at: 3.0,
            connection: initial.connections[0].id.clone(),
        },
        Event::LinkLatency {
            at: 2.0,
            connection: initial.connections[0].id.clone(),
            ms: 23.5,
            duration: None,
        },
    ];
    let report = TestReport {
        p99_ms: -0.0,
        p50_ms: 1e-7,
        ..TestReport::default()
    };
    assert_bytes(&input, &initial, &injected, &report);
    assert_eq!(before, serde_json::to_vec(&input).unwrap());
    let hash = canonical_hash::hash(&input, &initial, &injected, &report);
    input.options.visual = false;
    input.options.visual_budget = VisualBudget::default();
    assert_eq!(
        hash,
        canonical_hash::hash(&input, &initial, &injected, &report)
    );
    input.options.stop_on_fail = false;
    assert_ne!(
        hash,
        canonical_hash::hash(&input, &initial, &injected, &report)
    );
}

fn canonical_oracle<T: Serialize + ?Sized>(value: &T) {
    let old = serde_json::to_value(value).and_then(|value| serde_json::to_vec(&value));
    let mut new = Vec::new();
    let result = canonical_hash::canonical(&mut new, value);
    let mut baseline = Vec::new();
    let dynamic = dynamic_writer::canonical(&mut baseline, value);
    match old {
        Ok(old) => {
            result.unwrap();
            assert_eq!(old, new);
            dynamic.unwrap();
            assert_eq!(old, baseline);
        }
        Err(_) => {
            assert!(result.is_err());
            assert!(dynamic.is_err());
        }
    }
}

#[derive(Serialize)]
enum Variant {
    Unit,
    Newtype(BTreeMap<String, f64>),
    Tuple(u64, String),
    Struct { z: bool, a: f64 },
}
#[derive(Serialize)]
struct Outer {
    z: Vec<Variant>,
    a: f32,
    #[serde(skip_serializing_if = "Option::is_none")]
    omitted: Option<u32>,
}
#[test]
fn every_value_shape_uses_value_number_string_and_object_rules() {
    let keys = BTreeMap::from([
        ("é".into(), -0.0),
        ("𐀀".into(), f64::MIN_POSITIVE),
        ("10".into(), 1e12),
        ("2".into(), 9_007_199_254_740_991.0),
        ("__proto__".into(), 1e-6),
        ("\"\\\n\u{0000}".into(), f64::MAX),
    ]);
    canonical_oracle(&Outer {
        z: vec![
            Variant::Unit,
            Variant::Newtype(keys),
            Variant::Tuple(u64::MAX, "x\n\t".into()),
            Variant::Struct { z: true, a: 1.0 },
        ],
        a: 0.1_f32,
        omitted: None,
    });
    for number in [
        0.0,
        -0.0,
        1.0,
        -1.0,
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::from_bits(1),
        1e-30,
        1e30,
    ] {
        canonical_oracle(&number);
    }
    canonical_oracle(&u128::from(u64::MAX));
    canonical_oracle(&u128::MAX);
    canonical_oracle(&i128::from(i64::MIN));
    canonical_oracle(&i128::MIN);
    canonical_oracle(&BTreeMap::from([(false, 1), (true, 2)]));
    canonical_oracle(&BTreeMap::from([(2_u64, 1), (10_u64, 2)]));
    canonical_oracle(&BTreeMap::from([(None::<u32>, 1)]));
}

struct Repeated;
impl Serialize for Repeated {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(Some(4))?;
        map.serialize_entry("z", &1)?;
        map.serialize_entry("a", &2)?;
        map.serialize_entry("z", &3)?;
        map.serialize_entry(&0.1_f32, &4)?;
        map.end()
    }
}
#[test]
fn repeated_map_keys_keep_the_last_value_and_float_keys_keep_their_format() {
    canonical_oracle(&Repeated);
}

#[test]
fn failures_from_the_output_writer_are_returned() {
    struct Refuse;
    impl std::io::Write for Refuse {
        fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
            Err(std::io::Error::other("full"))
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let input = input();
    let error = canonical_hash::write(
        &mut Refuse,
        &input,
        &input.board,
        &[],
        &TestReport::default(),
    )
    .unwrap_err();
    assert!(error.is_io());
}

#[test]
fn maximum_board_hash_uses_bounded_scratch_and_keeps_old_bytes() {
    let mut input = input();
    let part = input.board.parts[0].clone();
    input.board.parts = (0..500)
        .map(|i| {
            let mut part = part.clone();
            part.id = format!("node-{i:03}");
            part.props = (0..32)
                .map(|p| {
                    (
                        format!("property-{p:02}"),
                        cogore_content::board::PropertyValue::Number(p as f64),
                    )
                })
                .collect();
            part
        })
        .collect();
    let link = input.board.connections[0].clone();
    input.board.connections = (0..1500)
        .map(|i| {
            let mut link = link.clone();
            link.id = format!("link-{i:04}");
            link.from.node = format!("node-{:03}", i % 499);
            link.to.node = format!("node-{:03}", i % 499 + 1);
            link
        })
        .collect();
    input.level.given = input.board.clone();
    let class = input.level.traffic.classes[0].clone();
    input.level.traffic.classes = (0..4)
        .map(|i| {
            let mut class = class.clone();
            class.id = format!("class-{i}");
            class
        })
        .collect();
    let report = TestReport::default();
    let (old, old_peak) = measured(|| oracle(&input, &input.board, &[], &report));
    let (new, new_peak) = measured(|| canonical_hash::hash(&input, &input.board, &[], &report));
    assert_eq!(new, *blake3::hash(&old).as_bytes());
    assert!(new_peak < 3 * 1024 * 1024, "new scratch {new_peak}");
    assert!(new_peak * 4 < old_peak, "new {new_peak}, old {old_peak}");
    eprintln!(
        "hash memory: serialized={} old_peak={old_peak} new_peak={new_peak}",
        old.len()
    );
}

fn queue_host_input() -> SimInput {
    let mut input = input();
    let part = input.board.parts[0].clone();
    input.board.parts = (0..500)
        .map(|i| {
            let mut part = part.clone();
            part.id = format!("node-{i:03}");
            part.part_type = if i == 0 { "client.web" } else { "queue.rabbit" }.into();
            part.props.clear();
            part
        })
        .collect();
    let link = input.board.connections[0].clone();
    input.board.connections.clear();
    for offset in 1..=4 {
        for from in 0..500 - offset {
            if input.board.connections.len() == 1500 {
                break;
            }
            let mut link = link.clone();
            link.id = format!("link-{from}-{}", from + offset);
            link.from.node = format!("node-{from:03}");
            link.from.port = "out".into();
            link.to.node = format!("node-{:03}", from + offset);
            link.to.port = "in".into();
            link.protocol = cogore_content::Protocol::Http2;
            input.board.connections.push(link);
        }
    }
    input.board.zones.clear();
    input.level.given = input.board.clone();
    input.board = cogore_content::board::canonicalize(
        &input.board,
        &cogore_sim::resources::Resources::builtin().catalog,
    )
    .unwrap();
    let class = input.level.traffic.classes[0].clone();
    input.level.traffic.classes = (0..4)
        .map(|i| {
            let mut class = class.clone();
            class.id = format!("traffic-{i}");
            class.from = "node-000".into();
            class
        })
        .collect();
    input
}

#[test]
fn full_queue_host_hash_scratch_keeps_the_real_catalog_defaults() {
    let input = queue_host_input();
    let report = TestReport::default();
    let (old, old_peak) = measured(|| oracle(&input, &input.board, &[], &report));
    let (new, new_peak) = measured(|| canonical_hash::hash(&input, &input.board, &[], &report));
    let (dynamic, dynamic_peak) =
        measured(|| dynamic_writer::hash(&input, &input.board, &[], &report));
    assert_eq!(new, *blake3::hash(&old).as_bytes());
    assert_eq!(new, dynamic);
    assert_eq!(new_peak, dynamic_peak);
    assert!(new_peak * 4 < old_peak, "new {new_peak}, old {old_peak}");
    assert!(new_peak < 3 * 1024 * 1024);
    eprintln!(
        "queue-host hash memory: serialized={} old_peak={old_peak} new_peak={new_peak}",
        old.len()
    );
}

#[test]
#[ignore = "local release timing; use --release --ignored --nocapture --test-threads=1"]
fn private_writer_hash_and_export_timing() {
    use std::{hint::black_box, time::Instant};
    let input = queue_host_input();
    let report = TestReport::default();
    let expected = oracle(&input, &input.board, &[], &report);
    let digest = *blake3::hash(&expected).as_bytes();
    let mut old_hash = Vec::with_capacity(9);
    let mut new_hash = Vec::with_capacity(9);
    let mut old_export = Vec::with_capacity(9);
    let mut new_export = Vec::with_capacity(9);
    for round in 0..9 {
        for dynamic in if round % 2 == 0 {
            [false, true]
        } else {
            [true, false]
        } {
            let start = Instant::now();
            let value = if dynamic {
                dynamic_writer::hash(&input, &input.board, &[], &report)
            } else {
                canonical_hash::hash(&input, &input.board, &[], &report)
            };
            let hash_ms = start.elapsed().as_secs_f64() * 1000.0;
            assert_eq!(black_box(value), digest);
            let mut output = Vec::new();
            let start = Instant::now();
            if dynamic {
                dynamic_writer::write(&mut output, &input, &input.board, &[], &report).unwrap();
            } else {
                canonical_hash::write(&mut output, &input, &input.board, &[], &report).unwrap();
            }
            let export_ms = start.elapsed().as_secs_f64() * 1000.0;
            assert_eq!(black_box(output), expected);
            if dynamic {
                new_hash.push(hash_ms);
                new_export.push(export_ms);
            } else {
                old_hash.push(hash_ms);
                old_export.push(export_ms);
            }
        }
    }
    for values in [
        &mut old_hash,
        &mut new_hash,
        &mut old_export,
        &mut new_export,
    ] {
        values.sort_by(f64::total_cmp);
    }
    println!(
        "private canonical writer: 500 parts, 1500 links, 4 classes, {} bytes; generic/dynamic median hash {:.6}/{:.6} ms, export {:.6}/{:.6} ms; hash samples {:?}/{:?}; export samples {:?}/{:?}",
        expected.len(),
        old_hash[4],
        new_hash[4],
        old_export[4],
        new_export[4],
        old_hash,
        new_hash,
        old_export,
        new_export
    );
}

#[test]
#[ignore = "uses the generated native fixture corpus; set COGORE_HASH_FIXTURES"]
fn all_259_frozen_inputs_keep_exact_old_bytes() {
    let path = std::env::var_os("COGORE_HASH_FIXTURES").expect("set COGORE_HASH_FIXTURES");
    let fixtures: serde_json::Value =
        serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    let fixtures = fixtures.as_array().unwrap();
    assert!(fixtures.len() >= 259);
    for fixture in fixtures {
        let mut input: SimInput = serde_json::from_value(fixture["input"].clone()).unwrap();
        let report: TestReport =
            serde_json::from_value(fixture["output"]["report"].clone()).unwrap();
        for visual in [false, true] {
            input.options.visual = visual;
            input.options.visual_budget.global_per_second = if visual { 800 } else { 400 };
            assert_bytes(&input, &input.board, &[], &report);
        }
    }
}
