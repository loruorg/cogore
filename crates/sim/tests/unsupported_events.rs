use cogore_content::{Event, LevelSpec};
use cogore_sim::{SimError, SimInput, SimOptions, Simulator};

fn input() -> SimInput {
    let level: LevelSpec = serde_json::from_str(include_str!(
        "../../../packages/content/levels/signal/signal-01.json"
    ))
    .unwrap();
    SimInput {
        board: level.given.clone(),
        seed: level.seed,
        level,
        options: SimOptions::default(),
        answer: None,
        checkpoints: vec![],
        lab: None,
        par: None,
    }
}

#[test]
fn unsupported_event_errors_keep_the_original_json_tag_bytes() {
    {
        let value =
            serde_json::json!({"kind":"price_change","at":0,"item":"host.ded.2-8","factor":1.25});
        let event: Event = serde_json::from_value(value).unwrap();
        // This is the old production error path. Its quoted Value string must
        // stay exact when the whole-event serializer is absent from WASM.
        let expected = format!("event {}", serde_json::to_value(&event).unwrap()["kind"]);
        let mut input = input();
        input.level.events = vec![event.clone()];
        let mut engine = Simulator::default().engine(&input).unwrap();
        let error = engine.step(1).unwrap_err();
        match error {
            SimError::Unsupported(actual) => assert_eq!(actual.as_bytes(), expected.as_bytes()),
            other => panic!("changed unsupported-event result: {other}"),
        }
        let mut clean = input.clone();
        clean.level.events.clear();
        let mut injected = Simulator::default().engine(&clean).unwrap();
        injected.inject(event).unwrap();
        match injected.step(1).unwrap_err() {
            SimError::Unsupported(actual) => assert_eq!(actual, expected),
            other => panic!("changed injected-event result: {other}"),
        }
    }
}

/// Engine round B runs deploy and config_change. A config change with props
/// that are not in the part catalog stops the run with an input error.
#[test]
fn deploy_runs_and_a_config_change_checks_its_props() {
    let mut input = input();
    input.level.events = vec![
        serde_json::from_value(serde_json::json!(
            {"kind":"deploy","at":0,"part":"users","mode":"canary","error_rate":0.25}
        ))
        .unwrap(),
    ];
    assert!(Simulator::default().run(&input).is_ok());
    input.level.events = vec![
        serde_json::from_value(serde_json::json!(
            {"kind":"config_change","at":0,"part":"users","props":{"cpuMs":0.125,"index":true}}
        ))
        .unwrap(),
    ];
    let mut engine = Simulator::default().engine(&input).unwrap();
    assert!(matches!(engine.step(1), Err(SimError::Invalid(_))));
}
