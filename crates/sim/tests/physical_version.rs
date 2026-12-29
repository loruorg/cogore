use cogore_content::{AutoOrNumber, BoardCheckpoint, GeoMode, Medium};
use cogore_sim::{SimError, Simulator, session::ControlSession};
use serde_json::json;

const LEVEL: &str = include_str!("../../../packages/content/levels/signal/signal-01.json");
const BOARD: &str = include_str!("../../../packages/content/levels/signal/signal-01.ref.json");
const PRICES: &str = include_str!("../../../packages/content/prices/2026-10.json");

fn session() -> ControlSession {
    let mut session = ControlSession::load(LEVEL, PRICES, "1").unwrap();
    session.set_board(BOARD).unwrap();
    session
}

#[test]
fn invalid_regions_and_lengths_reject_set_board_before_mutation() {
    let mut session = session();
    let before = serde_json::to_value(session.input("{}").unwrap()).unwrap();
    for invalid in [json!("moon"), json!(null), json!(false), json!({})] {
        let mut board: serde_json::Value = serde_json::from_str(BOARD).unwrap();
        board["parts"][0]["props"]["region"] = invalid;
        assert!(session.set_board(&board.to_string()).is_err());
        assert_eq!(
            serde_json::to_value(session.input("{}").unwrap()).unwrap(),
            before
        );
    }
    for invalid in [json!(null), json!(-1), json!(0.0000001)] {
        let mut board: serde_json::Value = serde_json::from_str(BOARD).unwrap();
        board["connections"][0]["lengthM"] = invalid;
        assert!(session.set_board(&board.to_string()).is_err());
        assert_eq!(
            serde_json::to_value(session.input("{}").unwrap()).unwrap(),
            before
        );
    }
}

#[test]
fn old_version_never_silently_runs_new_physical_routes() {
    let baseline = session().input("{}").unwrap();
    for route in 0..4 {
        let mut input = baseline.clone();
        match route {
            0 => input.level.geo = Some(GeoMode::Distance),
            1 => {
                input.board.connections[0].latency = AutoOrNumber::default();
                input.board.connections[0].length_m = Some(100.0);
            }
            2 => {
                input.board.connections[0].latency = AutoOrNumber::default();
                input.board.connections[0].medium = Some(Medium::Smf);
            }
            _ => {
                let mut board = input.board.clone();
                board.connections[0].latency = AutoOrNumber::default();
                board.connections[0].length_m = Some(100.0);
                input.checkpoints.push(BoardCheckpoint { tick: 1, board });
            }
        }
        assert!(matches!(
            Simulator::default().run(&input),
            Err(SimError::Unsupported(_))
        ));
    }
}

#[test]
fn explicit_latency_override_and_bucket_mode_keep_existing_results() {
    let mut input = session().input("{}").unwrap();
    input.board.connections[0].latency = AutoOrNumber::Number(10.0);
    let before = Simulator::default().run(&input).unwrap();
    input.level.geo = Some(GeoMode::Buckets);
    input.board.connections[0].medium = Some(Medium::Vacuum);
    input.board.connections[0].length_m = Some(1_000_000.0);
    let after = Simulator::default().run(&input).unwrap();
    assert_eq!(before.report, after.report);
    assert_ne!(before.hash, after.hash);
}
