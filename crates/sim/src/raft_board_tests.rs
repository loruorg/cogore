use super::*;
use crate::{Simulator, labs};
use cogore_content::{BoardCheckpoint, LevelSpec, LevelType, PropertyValue, SurviveSpec, Wave};

fn input() -> SimInput {
    let mut level: LevelSpec = serde_json::from_str(include_str!(
        "../../../packages/content/levels/quorum/quorum-03.json"
    ))
    .unwrap();
    level.events.clear();
    level.level_type = LevelType::Build;
    let mut lab = level.lab.clone().unwrap();
    if let LabSpec::Raft { fencing, .. } = &mut lab {
        *fencing = true;
    }
    SimInput {
        board: level.given.clone(),
        seed: 17,
        level,
        lab: Some(lab),
        options: Default::default(),
        answer: None,
        checkpoints: vec![],
        par: None,
    }
}
fn result(input: &SimInput) -> (LabResult, Option<f64>) {
    run(input, input.lab.as_ref().unwrap()).unwrap()
}
fn wave(start: f64, duration: f64, events: Vec<Event>) -> Wave {
    Wave {
        at: start,
        duration,
        rate_factor: 1.0,
        budget_grant: 0.0,
        build_seconds: 0.0,
        events,
    }
}
fn survive(input: &mut SimInput, waves: Vec<Wave>) {
    input.level.level_type = LevelType::Survive;
    input.level.survive = Some(SurviveSpec {
        waves,
        required_slo_fraction: 0.95,
    });
}
fn outage(input: &mut SimInput) {
    input.level.events = ["n0", "n1", "n2"]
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
    input
        .level
        .events
        .extend(["n0", "n2"].into_iter().map(|peer| Event::Partition {
            at: 0.8,
            a: "n1".into(),
            b: peer.into(),
            duration: 1.0,
        }));
}

#[test]
fn full_mesh_preserves_every_old_raft_step_and_metric() {
    let input = input();
    let expected = labs::run_scored(
        input.level.lab.as_ref().unwrap(),
        input.lab.as_ref().unwrap(),
        input.seed,
        &input.level.events,
    )
    .unwrap();
    let (actual, fraction) = result(&input);
    assert_eq!(
        serde_json::to_vec(&actual).unwrap(),
        serde_json::to_vec(&expected).unwrap()
    );
    assert!(fraction.is_none());
    assert!(actual.pass);
    assert!(Simulator::default().run(&input).unwrap().report.pass);
}

#[test]
fn empty_and_cut_boards_cannot_elect_a_leader() {
    for cut in [false, true] {
        let mut input = input();
        if cut {
            for link in &mut input.board.connections {
                link.cut = true;
            }
        } else {
            input.board.connections.clear();
        }
        let (actual, _) = result(&input);
        assert!(!actual.complete && !actual.pass);
        assert_eq!(actual.metrics.committed_entries, 0);
        assert!(!actual.steps.iter().any(|step| step.action == "leader"));
        assert!(!Simulator::default().run(&input).unwrap().report.pass);
    }
    let mut absent = input();
    absent.board.parts.clear();
    absent.board.connections.clear();
    assert!(Simulator::default().run(&absent).is_err());
}

#[test]
fn one_isolated_node_leaves_a_real_majority_but_two_do_not() {
    let mut input = input();
    input
        .board
        .connections
        .retain(|link| link.from.node != "n2" && link.to.node != "n2");
    let actual = result(&input).0;
    assert!(actual.pass);
    assert!(
        !actual
            .steps
            .iter()
            .any(|step| step.actor == "n2" && step.action == "leader")
    );
    input
        .board
        .connections
        .retain(|link| link.from.node != "n1" && link.to.node != "n1");
    assert!(!result(&input).0.pass);
}

#[test]
fn default_two_way_links_work_and_asymmetric_or_parallel_links_reject() {
    let mut input = input();
    assert!(result(&input).0.pass);
    input.board.connections[1].dir = Direction::One;
    assert!(Simulator::default().run(&input).is_err());
    input.board.connections[1].dir = Direction::Both;
    let mut duplicate = input.board.connections[1].clone();
    duplicate.id = "other-link".into();
    input.board.connections.push(duplicate);
    assert!(Simulator::default().run(&input).is_err());
}

#[test]
fn named_cut_and_heal_use_the_board_pair_and_cannot_create_missing_links() {
    let mut input = input();
    input.level.events = ["n0-n1", "n1-n2"]
        .into_iter()
        .map(|id| Event::Cut {
            at: 0.8,
            connection: id.into(),
            duration: None,
        })
        .collect();
    input
        .level
        .events
        .extend(["n0-n1", "n1-n2"].into_iter().map(|id| Event::Heal {
            at: 1.8,
            connection: id.into(),
        }));
    let actual = result(&input).0;
    assert!(actual.pass);
    input.board.connections.clear();
    assert!(!result(&input).0.pass);
}

#[test]
fn wave_event_offsets_match_the_same_flat_event_bytes() {
    let mut flat = input();
    outage(&mut flat);
    let mut wrapped = flat.clone();
    let relative = wrapped
        .level
        .events
        .split_off(3)
        .into_iter()
        .map(|mut event| {
            if let Event::Partition { at, .. } = &mut event {
                *at = 0.3;
            }
            event
        })
        .collect();
    survive(&mut wrapped, vec![wave(0.5, 2.0, relative)]);
    let (actual, fraction) = result(&wrapped);
    assert_eq!(
        serde_json::to_vec(&actual).unwrap(),
        serde_json::to_vec(&result(&flat).0).unwrap()
    );
    assert_eq!(fraction, Some(0.5));
    let report = Simulator::default().run(&wrapped).unwrap().report;
    let slo = report
        .limits
        .iter()
        .find(|limit| limit.text_key == "sim.limit.surviveSlo")
        .unwrap();
    assert_eq!(slo.measured, Some(0.5));
    assert!(!slo.pass && !report.pass);
}

#[test]
fn exact_wave_start_end_and_gap_exclude_time_outside_each_interval() {
    let mut input = input();
    outage(&mut input);
    for (start, duration, expected) in [
        (0.8, 1.0, 0.0),
        (0.8, 0.5, 0.0),
        (1.8, 0.5, 1.0),
        (0.5, 2.0, 0.5),
    ] {
        survive(&mut input, vec![wave(start, duration, vec![])]);
        assert_eq!(
            result(&input).1,
            Some(expected),
            "{start}..{}",
            start + duration
        );
    }
    survive(
        &mut input,
        vec![wave(0.5, 0.3, vec![]), wave(1.8, 0.5, vec![])],
    );
    assert_eq!(result(&input).1, Some(1.0));
}

#[test]
fn unsupported_wave_work_budget_build_and_checkpoints_reject() {
    for field in 0..3 {
        let mut input = input();
        let mut value = wave(0.5, 2.0, vec![]);
        match field {
            0 => value.rate_factor = 2.0,
            1 => value.budget_grant = 10.0,
            _ => value.build_seconds = 0.1,
        }
        survive(&mut input, vec![value]);
        assert!(Simulator::default().run(&input).is_err());
    }
    let mut input = input();
    input.checkpoints.push(BoardCheckpoint {
        tick: 1,
        board: input.board.clone(),
    });
    assert!(Simulator::default().run(&input).is_err());
}

#[test]
fn cut_heal_and_fail_recover_boundaries_use_half_open_wave_intervals() {
    for kind in 0..3 {
        let mut input = input();
        outage(&mut input);
        input.level.events.truncate(3);
        for peer in ["n0", "n2"] {
            if kind == 0 {
                let link = if peer == "n0" { "n0-n1" } else { "n1-n2" };
                input.level.events.push(Event::Cut {
                    at: 0.8,
                    connection: link.into(),
                    duration: None,
                });
                input.level.events.push(Event::Heal {
                    at: 1.8,
                    connection: link.into(),
                });
            } else {
                input.level.events.push(Event::Fail {
                    at: 0.8,
                    part: Some(peer.into()),
                    zone: None,
                    duration: (kind == 1).then_some(1.0),
                });
                if kind == 2 {
                    input.level.events.push(Event::Recover {
                        at: 1.8,
                        part: Some(peer.into()),
                        zone: None,
                    });
                }
            }
        }
        for (start, expected) in [(0.8, 0.0), (1.8, 1.0)] {
            survive(&mut input, vec![wave(start, 0.5, vec![])]);
            assert_eq!(
                result(&input).1,
                Some(expected),
                "kind {kind}, start {start}"
            );
        }
    }
}

#[test]
fn unsupported_or_unknown_wave_events_reject_at_the_scored_boundary() {
    for event in [
        Event::Partition {
            at: 0.3,
            a: "n0".into(),
            b: "absent".into(),
            duration: 1.0,
        },
        Event::Cut {
            at: 0.3,
            connection: "absent".into(),
            duration: Some(1.0),
        },
        Event::ClockSkew {
            at: 0.3,
            part: "n0".into(),
            ms: 1.0,
        },
    ] {
        let mut input = input();
        survive(&mut input, vec![wave(0.5, 2.0, vec![event])]);
        assert!(Simulator::default().run(&input).is_err());
    }
}
