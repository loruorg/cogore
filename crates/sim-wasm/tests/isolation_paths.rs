use cogore_sim_wasm::WasmSimulator;
use serde_json::{Value, json};

#[test]
fn imported_boards_run_step_scrub_and_reset_keep_the_fixed_work_rule() {
    // Worker isolation rules need the extended module. A core-only build
    // rejects this level; the WASM test checks that rejection.
    if !cogore_sim_wasm::extended() {
        return;
    }
    let mut level: Value = serde_json::from_str(include_str!(
        "../../../packages/content/levels/scale/scale-20.json"
    ))
    .unwrap();
    let mut board: Value = serde_json::from_str(include_str!(
        "../../../packages/content/levels/scale/scale-20.ref.json"
    ))
    .unwrap();
    for board in [&mut board, &mut level["given"]] {
        let part = board["parts"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|part| part["id"] == "shared")
            .unwrap();
        part["props"]["vcpu"] = json!(32);
        part["props"]["ramGb"] = json!(8);
        part["props"]["workerPool"] = json!(256);
    }
    level["limits"]
        .as_object_mut()
        .unwrap()
        .remove("budgetUsdPerMonth");
    let separate = board.clone();
    board["connections"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|link| link["id"] == "batch-shared")
        .unwrap()["to"]["node"] = json!("shared");
    let mut host = WasmSimulator::new();
    host.load(
        &level.to_string(),
        include_str!("../../../packages/content/prices/2026-10.json"),
        "1",
    )
    .unwrap();
    host.set_board(&board.to_string()).unwrap();
    let expected: Value = serde_json::from_str(&host.run_summary("{}").unwrap()).unwrap();
    assert!(failed(&expected));
    host.start("{}").unwrap();
    host.step_binary(600, false).unwrap();
    let actual: Value = serde_json::from_str(&host.summary().unwrap()).unwrap();
    assert_eq!(actual["report"], expected["report"]);
    assert_eq!(actual["hash"], expected["hash"]);
    host.scrub_binary(0).unwrap();
    let after: Value = serde_json::from_str(&host.summary().unwrap()).unwrap();
    assert_eq!(after, actual);
    host.set_board(&separate.to_string()).unwrap();
    let clean: Value = serde_json::from_str(&host.run_summary("{}").unwrap()).unwrap();
    assert!(!failed(&clean));
}

fn failed(summary: &Value) -> bool {
    summary["report"]["limits"]
        .as_array()
        .unwrap()
        .iter()
        .any(|limit| {
            limit["textKey"] == "sim.limit.workerIsolation"
                && limit["pass"] == false
                && limit["partIds"] == json!(["shared"])
        })
}
