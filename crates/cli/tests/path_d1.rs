//! Round D1 engine checks on authored assets. Level tests (fabric-05, fabric-06,
//! fabric-08, metal-04, metal-05, light-10) and the training-cluster challenge
//! cover the laws in full; these tests cover rules that no level shows.
// Both supports load the shared catalog-hash helper.
#![allow(clippy::duplicate_mod)]
mod support {
    pub mod light05;
    pub mod path_bench;
}
use serde_json::{Value, json};
use support::path_bench::Bench;

#[test]
fn a_choose_option_can_fail_on_availability_alone() {
    // light-05: the towers option without its fiber backup loses the orders
    // sent into each rain fade. Round D1 accepts availability as its cause.
    let mut f = support::light05::Fixture::load();
    let mut policies: Value = serde_json::from_slice(&f.policies).unwrap();
    let scenario = &mut policies["light-05"]["choiceSources"]["towers"]["source"]["scenario"];
    scenario.as_object_mut().unwrap().remove("failover");
    f.policies = serde_json::to_vec(&policies).unwrap();
    let checked = f.check().unwrap_or_else(|e| panic!("{e}"));
    let towers = &checked.evidence()["light-05"].choices()["towers"];
    assert!(!towers.report().pass);
    assert!(
        towers
            .report()
            .targets
            .iter()
            .any(|row| { row.metric == cogore_content::Metric::Availability && !row.pass })
    );
}

#[test]
fn a_training_source_binds_extra_slots_only_for_its_collectives() {
    let mut bench = Bench::load("fabric-10");
    assert!(bench.draft().is_ok());
    // A bound slot that no workload and no layout collective uses is an error.
    let set = &mut bench.source()["pathSets"][0]["bindings"];
    let route = set[0]["routeId"].clone();
    set.as_array_mut()
        .unwrap()
        .push(json!({"slot": "unusedSlot", "routeId": route}));
    let error = bench.draft().err().unwrap();
    assert!(error.contains("exact workload slot set"), "{error}");
}

#[test]
fn the_raised_size_limits_still_hold() {
    // 1,024 segments are the new bound; one more is an input error.
    let mut bench = Bench::load("fabric-10");
    let segments = bench.source()["segments"].as_array().unwrap().clone();
    let grown = |count: usize| {
        let mut rows = Vec::with_capacity(count);
        for at in 0..count {
            let mut row = segments[at % segments.len()].clone();
            row["id"] = json!(format!("seg{at}"));
            rows.push(row);
        }
        Value::Array(rows)
    };
    let parse = |source: &Value| {
        cogore_content::path::PathSpec::parse_json(&serde_json::to_vec(source).unwrap())
    };
    bench.source()["segments"] = grown(1024);
    assert!(parse(bench.source()).is_ok());
    bench.source()["segments"] = grown(1025);
    assert!(parse(bench.source()).is_err());
}
