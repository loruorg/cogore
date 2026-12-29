use cogore_content::{BoardSnapshot, LevelSpec, PriceTable};
use cogore_sim::{SimInput, SimOptions, Simulator, session::ControlSession};
use serde_json::json;

const PRICES: &str = include_str!("../../../packages/content/prices/2026-10.json");
const LEVEL: &str = include_str!("../../../packages/content/levels/quorum/quorum-17.json");
const BOARD: &str = include_str!("../../../packages/content/levels/quorum/quorum-17.ref.json");
const CHOICE: &str = include_str!("../../../packages/content/levels/quorum/quorum-17.ref.run.json");

#[test]
fn lab_session_keeps_the_exact_native_input_prices_and_fixed_data() {
    let level: LevelSpec = serde_json::from_str(LEVEL).unwrap();
    let board: BoardSnapshot = serde_json::from_str(BOARD).unwrap();
    let selected = serde_json::from_str::<serde_json::Value>(CHOICE).unwrap()["lab"].clone();
    let prices: PriceTable = serde_json::from_str(PRICES).unwrap();
    let mut session = ControlSession::load(LEVEL, PRICES, "1").unwrap();
    session.set_board(BOARD).unwrap();
    let options = json!({
        "seed":u64::MAX.to_string(), "lab":selected, "hintTier":2, "edits":3,
        "par":{"costUsdMonth":19.0,"parts":7,"p99Ms":42.0},
        "answer":{"type":"estimate","value":7.0,"unit":"s"},
        "checkpoints":[{"tick":9,"board":board}], "timeline":false
    });
    let input = session.input(&options.to_string()).unwrap();
    let expected = SimInput {
        level,
        board: board.clone(),
        seed: u64::MAX,
        options: SimOptions {
            hint_tier: 2,
            edits: Some(3),
            timeline: false,
            ..Default::default()
        },
        answer: serde_json::from_value(options["answer"].clone()).unwrap(),
        checkpoints: serde_json::from_value(options["checkpoints"].clone()).unwrap(),
        lab: serde_json::from_value(selected).unwrap(),
        par: serde_json::from_value(options["par"].clone()).unwrap(),
    };
    assert_eq!(
        serde_json::to_value(input).unwrap(),
        serde_json::to_value(&expected).unwrap()
    );
    let native = Simulator::with_prices(prices).run(&expected).unwrap();
    let lazy = session.run_lab(&options.to_string()).unwrap();
    assert_eq!(native.report, lazy.report);
    assert_eq!(native.hash, lazy.hash);
    let mut bad = options.clone();
    bad["lab"]["invariants"] = json!([]);
    assert!(
        session
            .run_lab(&bad.to_string())
            .unwrap_err()
            .to_string()
            .contains("fixed")
    );
    assert_eq!(
        session.run_lab(&options.to_string()).unwrap().hash,
        native.hash
    );
}

#[test]
fn session_uses_typed_decoding_and_board_override_rejection_does_not_corrupt_state() {
    let level = include_str!("../../../packages/content/levels/signal/signal-01.json");
    let mut session = ControlSession::load(level, PRICES, "1").unwrap();
    let before = serde_json::to_value(session.input("{}").unwrap()).unwrap();
    let lab = serde_json::from_str::<serde_json::Value>(CHOICE).unwrap();
    assert!(
        session
            .input(&lab.to_string())
            .unwrap_err()
            .to_string()
            .contains("no lab")
    );
    for options in [
        r#"{"seed":"01"}"#,
        r#"{"seed":"18446744073709551616"}"#,
        r#"{"seed":"7","seed":"8"}"#,
        r#"{"checkpoints":[{"tick":1e0,"board":{}}]}"#,
    ] {
        assert!(session.input(options).is_err(), "{options}");
    }
    assert!(
        session
            .set_board(r#"{"parts":[{"id":"a","id":"b","type":"svc.api.fast"}]}"#)
            .is_err()
    );
    assert_eq!(
        before,
        serde_json::to_value(session.input("{}").unwrap()).unwrap()
    );
    assert!(ControlSession::load(LEVEL, PRICES, "wrong").is_err());
    let mut prices: serde_json::Value = serde_json::from_str(PRICES).unwrap();
    prices["version"] = json!("wrong");
    assert!(ControlSession::load(LEVEL, &prices.to_string(), "1").is_err());
}
