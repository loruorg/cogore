use cogore_content::{Event, LevelSpec};
use cogore_sim::{SimInput, SimOptions};
use serde_json::json;
use std::{fs, path::Path};

pub fn input(dual: bool) -> SimInput {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../packages/content/levels/signal/signal-01.json");
    let mut level: LevelSpec = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
    level.time.ticks = 120;
    level.time.tick_seconds = 0.1;
    let mut board = level.given.clone();
    board.zones[0].parent = Some("rack".into());
    board.zones.extend(
        serde_json::from_value::<Vec<_>>(json!([
            {"id":"rack","type":"zone.rack","w":1000,"h":1000},
            {"id":"feed-a","type":"zone.power","w":1000,"h":1000,"props":{"feeds":["rack"]}}
        ]))
        .unwrap(),
    );
    if dual {
        board.zones.push(
            serde_json::from_value(json!({
                "id":"feed-b","type":"zone.power","w":1000,"h":1000,"props":{"feeds":["rack"]}
            }))
            .unwrap(),
        );
    }
    level.given = board.clone();
    SimInput {
        seed: level.seed,
        level,
        board,
        options: SimOptions {
            visual: true,
            timeline: true,
            stop_on_fail: false,
            ..Default::default()
        },
        answer: None,
        checkpoints: vec![],
        lab: None,
        par: None,
    }
}

pub fn fail(zone: &str, at: f64, duration: f64) -> Event {
    Event::Fail {
        at,
        part: None,
        zone: Some(zone.into()),
        duration: Some(duration),
    }
}

pub fn recover(zone: &str, at: f64) -> Event {
    Event::Recover {
        at,
        part: None,
        zone: Some(zone.into()),
    }
}

pub fn replay_input() -> SimInput {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/content/levels/store");
    let mut level: LevelSpec =
        serde_json::from_slice(&fs::read(root.join("store-23.json")).unwrap()).unwrap();
    let mut board: cogore_content::BoardSnapshot =
        serde_json::from_slice(&fs::read(root.join("store-23.ref.json")).unwrap()).unwrap();
    board
        .parts
        .iter_mut()
        .find(|p| p.id == "accounts")
        .unwrap()
        .parent = Some("rack".into());
    board.zones = serde_json::from_value(json!([
        {"id":"rack","type":"zone.rack","w":1000,"h":1000},
        {"id":"feed-a","type":"zone.power","w":1000,"h":1000,"props":{"feeds":["rack"]}},
        {"id":"feed-b","type":"zone.power","w":1000,"h":1000,"props":{"feeds":["rack"]}}
    ]))
    .unwrap();
    level.time.ticks = 40;
    level.given = board.clone();
    SimInput {
        seed: level.seed,
        level,
        board,
        options: SimOptions {
            visual: true,
            timeline: true,
            stop_on_fail: false,
            ..Default::default()
        },
        answer: None,
        checkpoints: vec![],
        lab: None,
        par: None,
    }
}
