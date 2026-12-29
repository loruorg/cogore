use cogore_content::Metric;
use cogore_sim::{LabKind, LabMetrics, LabResult, LabStep, labs};
use std::collections::BTreeMap;

#[test]
fn lab_target_seconds_do_not_change_replay_milliseconds() {
    let result = LabResult {
        kind: LabKind::Raft,
        steps: vec![LabStep {
            step: 0,
            time_ms: 12_500.0,
            actor: "n0".into(),
            action: "settled".into(),
            text_key: "lab.raft.settled".into(),
            state: BTreeMap::new(),
        }],
        metrics: LabMetrics {
            election_time_ms: Some(250.0),
            ..Default::default()
        },
        anomalies: vec![],
        complete: true,
        pass: true,
    };
    assert_eq!(labs::metric(&result, Metric::Rto), Some(0.25));
    assert_eq!(labs::metric(&result, Metric::CompletionTime), Some(12.5));
    let wire = serde_json::to_value(&result).unwrap();
    assert_eq!(wire["steps"][0]["timeMs"], 12_500.0);
    assert_eq!(wire["metrics"]["electionTimeMs"], 250.0);
}

#[test]
fn empty_lab_keeps_unknown_recovery_time_and_zero_completion() {
    let result = LabResult {
        kind: LabKind::Tx,
        steps: vec![],
        metrics: LabMetrics::default(),
        anomalies: vec![],
        complete: false,
        pass: false,
    };
    assert_eq!(labs::metric(&result, Metric::Rto), None);
    assert_eq!(labs::metric(&result, Metric::CompletionTime), Some(0.0));
}

#[test]
fn no_election_reports_the_observed_recovery_lower_bound() {
    use cogore_content::{LabSpec, RaftNode};
    let spec = LabSpec::Raft {
        nodes: (0..3)
            .map(|i| RaftNode {
                id: format!("n{i}"),
                alive: true,
            })
            .collect(),
        heartbeat_ms: 50.0,
        election_min_ms: 150.0,
        election_max_ms: 150.001,
        fencing: true,
        entries: vec!["first-change".into()],
    };
    let result = labs::run(&spec, 5, &[]).unwrap();
    assert!(!result.complete && !result.pass);
    assert_eq!(result.metrics.election_time_ms, None);
    assert!(result.metrics.split_votes > 0);
    let observed = result.steps.last().unwrap().time_ms / 1000.0;
    assert!(observed > 0.5);
    assert_eq!(labs::metric(&result, Metric::Rto), Some(observed));
}

fn quorum_lab() -> cogore_content::LabSpec {
    let level: cogore_content::LevelSpec = serde_json::from_str(include_str!(
        "../../../packages/content/levels/quorum/quorum-03.json"
    ))
    .unwrap();
    level.lab.unwrap()
}

#[test]
fn healing_to_the_same_leader_records_the_whole_majority_outage() {
    use cogore_content::{Event, PropertyValue};
    let mut events: Vec<_> = ["n0", "n1", "n2"]
        .into_iter()
        .map(|part| Event::ConfigChange {
            at: 0.7,
            part: part.into(),
            props: [
                ("electionMinMs".into(), PropertyValue::Number(2_000.0)),
                ("electionMaxMs".into(), PropertyValue::Number(3_000.0)),
            ]
            .into_iter()
            .collect(),
            rollout: None,
        })
        .collect();
    events.extend(["n0", "n2"].into_iter().map(|peer| Event::Partition {
        at: 0.8,
        a: "n1".into(),
        b: peer.into(),
        duration: 1.0,
    }));
    let result = labs::run(&quorum_lab(), 17, &events).unwrap();
    let leaders: Vec<_> = result
        .steps
        .iter()
        .filter(|step| step.action == "leader")
        .collect();
    assert_eq!(leaders.len(), 1);
    assert_eq!(leaders[0].actor, "n1");
    assert!(result.complete && result.pass);
    assert_eq!(result.metrics.election_time_ms, Some(1_000.0));
    assert_eq!(labs::metric(&result, Metric::Rto), Some(1.0));
}

#[test]
fn an_unresolved_majority_outage_extends_the_previous_election_time() {
    use cogore_content::Event;
    let events: Vec<_> = ["n0", "n2"]
        .into_iter()
        .map(|part| Event::Fail {
            at: 0.8,
            part: Some(part.into()),
            zone: None,
            duration: None,
        })
        .collect();
    let result = labs::run(&quorum_lab(), 17, &events).unwrap();
    assert!(!result.complete && !result.pass);
    assert_eq!(
        result
            .steps
            .iter()
            .filter(|step| step.action == "leader")
            .count(),
        1
    );
    let observed_ms = result.steps.last().unwrap().time_ms - 800.0;
    assert!(observed_ms > 1_000.0);
    assert_eq!(result.metrics.election_time_ms, Some(observed_ms));
    assert_eq!(
        labs::metric(&result, Metric::Rto),
        Some(observed_ms / 1_000.0)
    );
}
