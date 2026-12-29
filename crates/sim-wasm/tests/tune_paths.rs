use cogore_sim_wasm::WasmSimulator;
use serde_json::{Value, json};

fn host() -> (WasmSimulator, Value) {
    let mut level: Value = serde_json::from_str(include_str!(
        "../../../packages/content/levels/quorum/quorum-08.json"
    ))
    .unwrap();
    level["time"]["ticks"] = json!(20);
    let board = serde_json::from_str(include_str!(
        "../../../packages/content/levels/quorum/quorum-08.ref.json"
    ))
    .unwrap();
    let mut host = WasmSimulator::new();
    host.load(
        &level.to_string(),
        include_str!("../../../packages/content/prices/2026-10.json"),
        "1",
    )
    .unwrap();
    (host, board)
}

fn failed_policy(value: &Value) -> bool {
    value["limits"].as_array().unwrap().iter().any(|limit| {
        limit["textKey"] == "sim.limit.tuneControls"
            && limit["pass"] == false
            && limit["partIds"] == json!(["db"])
    })
}

#[test]
fn set_board_run_and_binary_scrub_keep_the_same_authored_policy() {
    // Authored replica timing needs the extended module.
    if !cogore_sim_wasm::extended() {
        return;
    }
    let (mut host, mut board) = host();
    board["parts"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|part| part["id"] == "db")
        .unwrap()["props"]["readYourWrites"] = json!(true);
    let check: Value = serde_json::from_str(&host.set_board(&board.to_string()).unwrap()).unwrap();
    assert!(failed_policy(&check));
    let run: Value =
        serde_json::from_str(&host.run_summary(r#"{"timeline":false}"#).unwrap()).unwrap();
    assert!(failed_policy(&run["report"]));
    assert_eq!(run["report"]["pass"], false);
    for tick in [0, 7, 19] {
        host.scrub_binary(tick).unwrap();
        let after: Value = serde_json::from_str(&host.summary().unwrap()).unwrap();
        assert_eq!(after["report"], run["report"]);
        assert_eq!(after["hash"], run["hash"]);
    }
}

#[test]
fn a_new_valid_board_clears_old_failure_but_does_not_change_the_policy() {
    // Authored replica timing needs the extended module.
    if !cogore_sim_wasm::extended() {
        return;
    }
    let (mut host, board) = host();
    let mut changed = board.clone();
    changed["parts"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|part| part["id"] == "db")
        .unwrap()["props"]["replicas"] = json!(4);
    let check: Value =
        serde_json::from_str(&host.set_board(&changed.to_string()).unwrap()).unwrap();
    assert!(failed_policy(&check));
    host.run_summary("{}").unwrap();
    let check: Value = serde_json::from_str(&host.set_board(&board.to_string()).unwrap()).unwrap();
    assert!(!failed_policy(&check));
    let expected: Value =
        serde_json::from_str(&host.run_summary(r#"{"timeline":true}"#).unwrap()).unwrap();
    assert_eq!(expected["report"]["pass"], true);
    host.start("{}").unwrap();
    host.step_binary(8, false).unwrap();
    host.scrub_binary(0).unwrap();
    host.step_binary(12, false).unwrap();
    let actual: Value = serde_json::from_str(&host.summary().unwrap()).unwrap();
    assert_eq!(actual["report"], expected["report"]);
    assert_eq!(actual["hash"], expected["hash"]);
}
