use cogore_content::{BoardCheckpoint, Event, LevelSpec, LevelType, Metric, PropertyValue};
use cogore_sim::{SimInput, SimOptions, SimOutput, Simulator};

fn input(kind: &str) -> SimInput {
    // queue-18 is retired (A.19); its frozen copy stays with the CLI fixtures.
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../cli/tests/fixtures/retired-levels/levels/queue");
    let level: LevelSpec =
        serde_json::from_slice(&std::fs::read(root.join("queue-18.json")).unwrap()).unwrap();
    let board =
        serde_json::from_slice(&std::fs::read(root.join(format!("queue-18.{kind}.json"))).unwrap())
            .unwrap();
    SimInput {
        seed: level.seed,
        level,
        board,
        options: SimOptions::default(),
        answer: None,
        checkpoints: vec![],
        lab: None,
        par: None,
    }
}
fn set(request: &mut SimInput, id: &str, key: &str, value: PropertyValue) {
    request
        .board
        .parts
        .iter_mut()
        .find(|part| part.id == id)
        .unwrap()
        .props
        .insert(key.into(), value);
}
fn completion(result: &SimOutput) -> f64 {
    result
        .report
        .targets
        .iter()
        .find(|target| target.metric == Metric::CompletionTime)
        .unwrap()
        .measured
}
fn limit(result: &SimOutput, key: &str) -> bool {
    result
        .report
        .limits
        .iter()
        .find(|limit| limit.text_key == key)
        .unwrap()
        .pass
}

#[test]
fn fencing_protects_real_delayed_effects_and_charges_their_path() {
    let sim = Simulator::default();
    let reference = sim.run(&input("ref")).unwrap();
    let naive = sim.run(&input("naive")).unwrap();
    assert!(reference.report.pass, "{:?}", reference.report);
    assert_eq!(reference.report.correctness.duplicates, 0.0);
    assert_eq!(reference.report.correctness.split_brain_writes, 0.0);
    assert!(completion(&reference) > 11.0);
    assert!(completion(&reference) < 20.0);
    assert!(limit(&reference, "sim.limit.noEarlyDelivery"));
    assert!(naive.report.correctness.duplicates > 0.0);
    assert!(!naive.report.pass);
    let effect = reference
        .timeline
        .part_ids
        .iter()
        .position(|id| id == "effect")
        .unwrap();
    assert!(
        reference
            .timeline
            .frames
            .iter()
            .any(|frame| frame.parts[effect].cpu > 0)
    );
    assert!(
        reference
            .timeline
            .frames
            .iter()
            .any(|frame| frame.parts[effect].ram > 0)
    );
    assert!(
        reference
            .timeline
            .frames
            .iter()
            .any(|frame| frame.connections.iter().any(|link| link.util > 0))
    );
    assert!(
        naive
            .postmortem
            .iter()
            .any(|cause| cause.metric == "splitBrainWrites"
                && cause.part_id.as_deref() == Some("clock-a"))
    );
}

#[test]
fn mixed_fencing_uses_the_node_that_issued_the_old_claim() {
    let mut request = input("ref");
    set(
        &mut request,
        "clock-a",
        "fencing",
        PropertyValue::Bool(false),
    );
    let result = Simulator::default().run(&request).unwrap();
    assert_eq!(result.report.correctness.duplicates, 0.0);
    assert_eq!(result.report.correctness.split_brain_writes, 100.0);
    assert!(!result.report.pass);
    set(
        &mut request,
        "clock-a",
        "fencing",
        PropertyValue::Bool(true),
    );
    set(
        &mut request,
        "clock-b",
        "fencing",
        PropertyValue::Bool(false),
    );
    let result = Simulator::default().run(&request).unwrap();
    assert!(result.report.pass, "{:?}", result.report);
}

#[test]
fn removing_renaming_or_bypassing_a_required_member_fails_a_visible_check() {
    for change in ["remove", "rename", "bypass"] {
        let mut request = input("ref");
        // clock-c has no injected event, so this tests the membership rule itself.
        match change {
            "remove" => {
                request.board.parts.retain(|part| part.id != "clock-c");
                request
                    .board
                    .connections
                    .retain(|link| link.from.node != "clock-c" && link.to.node != "clock-c");
            }
            "rename" => {
                request
                    .board
                    .parts
                    .iter_mut()
                    .find(|part| part.id == "clock-c")
                    .unwrap()
                    .id = "new-clock".into();
                for link in &mut request.board.connections {
                    if link.from.node == "clock-c" {
                        link.from.node = "new-clock".into();
                    }
                    if link.to.node == "clock-c" {
                        link.to.node = "new-clock".into();
                    }
                }
            }
            _ => request
                .board
                .connections
                .retain(|link| link.to.node != "clock-c"),
        }
        let result = Simulator::default().run(&request).unwrap();
        assert!(!result.report.pass, "{change}");
        assert!(!limit(&result, "sim.limit.schedulerMembers"), "{change}");
        assert!(!limit(&result, "sim.limit.acceptedJobs"), "{change}");
    }
}

#[test]
fn a_cut_effect_path_keeps_work_pending_until_physical_retry_completes() {
    let mut request = input("ref");
    request.level.events.clear();
    for link in &request.board.connections {
        if link.to.node == "effect" {
            request.level.events.push(Event::Cut {
                at: 5.0,
                connection: link.id.clone(),
                duration: Some(15.0),
            });
        }
    }
    let sim = Simulator::default();
    let recovered = sim.run(&request).unwrap();
    assert!(completion(&recovered) > 30.0);
    assert!(limit(&recovered, "sim.limit.schedulerComplete"));
    assert_eq!(recovered.report.correctness.lost_writes, 0.0);
    request.level.time.ticks = 250;
    let stopped = sim.run(&request).unwrap();
    assert!(!limit(&stopped, "sim.limit.schedulerComplete"));
    assert!(!stopped.report.pass);
}

#[test]
fn worker_slots_bound_completion_and_a_checkpoint_does_not_seed_jobs_again() {
    let sim = Simulator::default();
    let reference = sim.run(&input("ref")).unwrap();
    let mut constrained = input("ref");
    set(
        &mut constrained,
        "effect",
        "workerPool",
        PropertyValue::Number(64.0),
    );
    let slow = sim.run(&constrained).unwrap();
    assert!(completion(&slow) > completion(&reference) + 10.0);
    assert!(!slow.report.pass);
    let mut request = input("ref");
    request.level.level_type = LevelType::Survive;
    request.level.survive = Some(serde_json::from_value(serde_json::json!({
        "requiredSloFraction":0,"waves":[{"at":7,"duration":53,"rateFactor":1,"budgetGrant":100,"buildSeconds":5,"events":[]}]
    })).unwrap());
    let mut board = request.board.clone();
    board
        .parts
        .iter_mut()
        .find(|part| part.id == "effect")
        .unwrap()
        .props
        .insert("vcpu".into(), PropertyValue::Number(3.0));
    request
        .checkpoints
        .push(BoardCheckpoint { tick: 70, board });
    let result = sim.run(&request).unwrap();
    assert!(result.report.pass, "{:?}", result.report);
    assert_eq!(result.report.correctness.duplicates, 0.0);
    assert!(limit(&result, "sim.limit.schedulerComplete"));
    let accepted = result
        .report
        .limits
        .iter()
        .find(|limit| limit.text_key == "sim.limit.acceptedJobs")
        .unwrap();
    assert_eq!(accepted.measured, Some(100.0));
    assert!((completion(&result) - completion(&reference)).abs() < 0.1);
}

#[test]
fn a_failed_leader_retries_on_a_live_member_and_sandbox_uses_current_members() {
    let mut request = input("ref");
    request.level.events = vec![Event::Fail {
        at: 2.0,
        part: Some("clock-a".into()),
        zone: None,
        duration: Some(20.0),
    }];
    let sim = Simulator::default();
    let result = sim.run(&request).unwrap();
    assert!(result.report.pass, "{:?}", result.report);
    assert_eq!(result.report.correctness.duplicates, 0.0);
    assert_eq!(result.report.correctness.lost_writes, 0.0);
    assert!(completion(&result) > 12.0);
    request.options.sandbox = true;
    request.level.given.parts.clear();
    request.level.given.connections.clear();
    request.level.events.clear();
    request.board.parts.retain(|part| part.id != "clock-c");
    request
        .board
        .connections
        .retain(|link| link.from.node != "clock-c" && link.to.node != "clock-c");
    let result = sim.run(&request).unwrap();
    assert!(limit(&result, "sim.limit.schedulerMembers"));
    assert!(limit(&result, "sim.limit.schedulerComplete"));
    assert_eq!(
        result
            .report
            .limits
            .iter()
            .find(|limit| limit.text_key == "sim.limit.schedulerMembers")
            .unwrap()
            .part_ids,
        vec!["clock-a", "clock-b"]
    );
}
