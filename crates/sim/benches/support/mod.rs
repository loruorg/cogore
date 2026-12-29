use cogore_content::{BoardSnapshot, Connection, Endpoint, LevelSpec, LevelType, Part, Protocol};
use cogore_sim::{SimInput, SimOptions};

pub fn input(parts: usize, timeline: bool) -> SimInput {
    let mut level: LevelSpec = serde_json::from_str(include_str!(
        "../../../../packages/content/levels/signal/signal-01.json"
    ))
    .unwrap();
    level.level_type = LevelType::Build;
    level.limits = Default::default();
    level.traffic.classes[0].from = "node-000".into();
    level.traffic.classes[0].rate.base = 500.0;
    let board = BoardSnapshot {
        parts: (0..parts)
            .map(|index| Part {
                id: format!("node-{index:03}"),
                part_type: if index == 0 {
                    "client.web"
                } else {
                    "svc.api.fast"
                }
                .into(),
                ..Default::default()
            })
            .collect(),
        connections: (1..parts)
            .map(|index| Connection {
                id: format!("link-{index:03}"),
                from: Endpoint {
                    node: format!("node-{:03}", (index - 1) / 2),
                    port: "out".into(),
                },
                to: Endpoint {
                    node: format!("node-{index:03}"),
                    port: "in".into(),
                },
                protocol: Protocol::Http2,
                ..Default::default()
            })
            .collect(),
        ..Default::default()
    };
    level.given = board.clone();
    SimInput {
        seed: 42,
        level,
        board,
        options: SimOptions {
            timeline,
            ..Default::default()
        },
        answer: None,
        checkpoints: vec![],
        lab: None,
        par: None,
    }
}
