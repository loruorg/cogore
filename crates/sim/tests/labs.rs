use cogore_content::{
    ClockMode, ClockNode, ClockWrite, Event, Isolation, LabSpec, RaftNode, ScheduledOperation,
    Transaction, TransactionOperation as Op,
};
use cogore_sim::{LabAnomalyKind as Anomaly, LabValue, labs};
use std::collections::BTreeMap;

fn tx(
    isolation: Isolation,
    rows: &[(&str, i64)],
    operations: Vec<Vec<Op>>,
    schedule: &[(usize, u32)],
) -> LabSpec {
    LabSpec::Tx {
        isolation,
        invariants: vec![],
        rows: rows
            .iter()
            .map(|(key, value)| (key.to_string(), *value))
            .collect(),
        transactions: operations
            .into_iter()
            .enumerate()
            .map(|(index, operations)| Transaction {
                id: format!("t{index}"),
                operations,
            })
            .collect(),
        schedule: schedule
            .iter()
            .map(|(index, operation)| ScheduledOperation {
                transaction: format!("t{index}"),
                operation: *operation,
            })
            .collect(),
    }
}
fn read(row: &str) -> Op {
    Op::Read { row: row.into() }
}
fn write(row: &str, value: i64) -> Op {
    Op::Write {
        row: row.into(),
        value,
    }
}
fn has(result: &cogore_sim::LabResult, kind: Anomaly) -> bool {
    result.anomalies.iter().any(|item| item.kind == kind)
}
fn state(result: &cogore_sim::LabResult) -> &BTreeMap<String, LabValue> {
    &result.steps.last().unwrap().state
}

#[test]
fn uncommitted_reads_expose_values_that_can_roll_back() {
    let operations = vec![vec![write("x", 2), Op::Abort], vec![read("x"), Op::Commit]];
    for isolation in [Isolation::ReadUncommitted, Isolation::ReadCommitted] {
        let result = labs::run(
            &tx(
                isolation,
                &[("x", 1)],
                operations.clone(),
                &[(0, 0), (1, 0), (0, 1), (1, 1)],
            ),
            7,
            &[],
        )
        .unwrap();
        assert_eq!(
            has(&result, Anomaly::DirtyRead),
            isolation == Isolation::ReadUncommitted
        );
        assert_eq!(state(&result)["row:x"], LabValue::Number(1.0));
        assert_eq!(
            state(&result)["tx:t1:read:x"],
            LabValue::Number(if isolation == Isolation::ReadUncommitted {
                2.0
            } else {
                1.0
            })
        );
    }
}
#[test]
fn statement_snapshots_and_transaction_snapshots_have_different_reads() {
    let operations = vec![
        vec![read("x"), read("x"), Op::Commit],
        vec![write("x", 2), Op::Commit],
    ];
    for isolation in [Isolation::ReadCommitted, Isolation::Snapshot] {
        let result = labs::run(
            &tx(
                isolation,
                &[("x", 1)],
                operations.clone(),
                &[(0, 0), (1, 0), (1, 1), (0, 1), (0, 2)],
            ),
            1,
            &[],
        )
        .unwrap();
        assert_eq!(
            has(&result, Anomaly::NonRepeatableRead),
            isolation == Isolation::ReadCommitted
        );
        assert_eq!(
            state(&result)["tx:t0:read:x"],
            LabValue::Number(if isolation == Isolation::ReadCommitted {
                2.0
            } else {
                1.0
            })
        );
    }
}
#[test]
fn lost_update_is_real_and_snapshot_conflicts_abort_one_writer() {
    let operations = vec![
        vec![read("x"), write("x", 2), Op::Commit],
        vec![read("x"), write("x", 2), Op::Commit],
    ];
    for isolation in [
        Isolation::ReadCommitted,
        Isolation::Snapshot,
        Isolation::Serializable,
    ] {
        let result = labs::run(
            &tx(
                isolation,
                &[("x", 1)],
                operations.clone(),
                &[(0, 0), (1, 0), (0, 1), (0, 2), (1, 1), (1, 2)],
            ),
            1,
            &[],
        )
        .unwrap();
        assert_eq!(
            has(&result, Anomaly::LostUpdate),
            isolation == Isolation::ReadCommitted
        );
        assert_eq!(
            result.metrics.aborted_transactions,
            u32::from(isolation != Isolation::ReadCommitted)
        );
        assert_eq!(state(&result)["row:x"], LabValue::Number(2.0));
    }
}
#[test]
fn snapshot_allows_write_skew_and_ssi_prevents_it() {
    let operations = vec![
        vec![read("a"), read("b"), write("a", 0), Op::Commit],
        vec![read("a"), read("b"), write("b", 0), Op::Commit],
    ];
    let schedule = [
        (0, 0),
        (0, 1),
        (1, 0),
        (1, 1),
        (0, 2),
        (1, 2),
        (0, 3),
        (1, 3),
    ];
    for isolation in [Isolation::Snapshot, Isolation::Serializable] {
        let result = labs::run(
            &tx(
                isolation,
                &[("a", 1), ("b", 1)],
                operations.clone(),
                &schedule,
            ),
            1,
            &[],
        )
        .unwrap();
        assert_eq!(
            has(&result, Anomaly::WriteSkew),
            isolation == Isolation::Snapshot
        );
        assert_eq!(
            result.metrics.aborted_transactions,
            u32::from(isolation == Isolation::Serializable)
        );
        if isolation == Isolation::Serializable {
            assert!(result.pass);
        }
    }
}
#[test]
fn scans_find_phantoms_and_snapshot_reads_keep_the_original_set() {
    let operations = vec![
        vec![
            Op::Scan {
                prefix: "p:".into(),
            },
            Op::Scan {
                prefix: "p:".into(),
            },
            Op::Commit,
        ],
        vec![write("p:b", 2), Op::Commit],
    ];
    for isolation in [Isolation::ReadCommitted, Isolation::Snapshot] {
        let result = labs::run(
            &tx(
                isolation,
                &[("p:a", 1)],
                operations.clone(),
                &[(0, 0), (1, 0), (1, 1), (0, 1), (0, 2)],
            ),
            1,
            &[],
        )
        .unwrap();
        assert_eq!(
            has(&result, Anomaly::Phantom),
            isolation == Isolation::ReadCommitted
        );
    }
    let operations = vec![
        vec![
            Op::Scan {
                prefix: "p:".into(),
            },
            write("p:b", 2),
            Op::Scan {
                prefix: "p:".into(),
            },
            Op::Commit,
        ],
        vec![read("p:a"), Op::Commit],
    ];
    let result = labs::run(
        &tx(
            Isolation::Snapshot,
            &[("p:a", 1)],
            operations,
            &[(0, 0), (0, 1), (0, 2), (0, 3), (1, 0), (1, 1)],
        ),
        1,
        &[],
    )
    .unwrap();
    assert!(!has(&result, Anomaly::Phantom));
    assert!(result.pass);
}
#[test]
fn row_locks_atomic_add_and_compare_and_set_protect_shared_rows() {
    let operations = vec![
        vec![
            Op::Add {
                row: "x".into(),
                value: 1
            },
            Op::Commit
        ];
        2
    ];
    let result = labs::run(
        &tx(
            Isolation::ReadCommitted,
            &[("x", 1)],
            operations,
            &[(0, 0), (1, 0), (0, 1), (1, 1)],
        ),
        1,
        &[],
    )
    .unwrap();
    assert!(result.pass);
    assert_eq!(state(&result)["row:x"], LabValue::Number(3.0));
    let operations = vec![
        vec![
            Op::CompareAndSet {
                row: "x".into(),
                expected: 1,
                value: 0
            },
            Op::Commit
        ];
        2
    ];
    let result = labs::run(
        &tx(
            Isolation::ReadCommitted,
            &[("x", 1)],
            operations,
            &[(0, 0), (1, 0), (0, 1), (1, 1)],
        ),
        1,
        &[],
    )
    .unwrap();
    assert!(result.pass);
    assert_eq!(
        result
            .steps
            .iter()
            .filter(|step| step.action == "compareRejected")
            .count(),
        1
    );
    let operations = vec![
        vec![
            Op::Lock { row: "x".into() },
            read("x"),
            Op::Add {
                row: "x".into(),
                value: 1
            },
            Op::Commit
        ];
        2
    ];
    let result = labs::run(
        &tx(
            Isolation::ReadCommitted,
            &[("x", 1)],
            operations,
            &[
                (0, 0),
                (1, 0),
                (0, 1),
                (1, 1),
                (0, 2),
                (0, 3),
                (1, 2),
                (1, 3),
            ],
        ),
        1,
        &[],
    )
    .unwrap();
    assert!(result.pass);
    assert_eq!(state(&result)["tx:t1:read:x"], LabValue::Number(2.0));
    assert_eq!(state(&result)["row:x"], LabValue::Number(3.0));
}
#[test]
fn invalid_program_order_fails_and_seeded_replay_is_stable() {
    let operations = vec![vec![read("x"), Op::Commit]; 2];
    let invalid = tx(
        Isolation::ReadCommitted,
        &[("x", 1)],
        operations.clone(),
        &[(0, 1)],
    );
    assert!(labs::run(&invalid, 2, &[]).is_err());
    let spec = tx(Isolation::Serializable, &[("x", 1)], operations, &[]);
    let first = labs::run(&spec, 42, &[]).unwrap();
    assert_eq!(first, labs::run(&spec, 42, &[]).unwrap());
    let mut replay = labs::Replay::new(&spec, 42, &[]).unwrap();
    assert!(!replay.complete());
    for expected in &first.steps {
        assert_eq!(replay.step(), Some(expected));
    }
    assert_eq!(replay.result(), Some(&first));
    replay.reset();
    assert_eq!(replay.position(), 0);
}

#[test]
fn three_transaction_cycles_need_ssi_and_partial_waits_are_not_deadlocks() {
    let operations = vec![
        vec![read("b"), write("a", 0), Op::Commit],
        vec![read("c"), write("b", 0), Op::Commit],
        vec![read("a"), write("c", 0), Op::Commit],
    ];
    let schedule = [
        (0, 0),
        (1, 0),
        (2, 0),
        (0, 1),
        (1, 1),
        (2, 1),
        (0, 2),
        (1, 2),
        (2, 2),
    ];
    for isolation in [Isolation::Snapshot, Isolation::Serializable] {
        let result = labs::run(
            &tx(
                isolation,
                &[("a", 1), ("b", 1), ("c", 1)],
                operations.clone(),
                &schedule,
            ),
            4,
            &[],
        )
        .unwrap();
        assert_eq!(
            has(&result, Anomaly::WriteSkew),
            isolation == Isolation::Snapshot
        );
        if isolation == Isolation::Serializable {
            assert!(result.metrics.aborted_transactions > 0);
            assert!(result.pass);
        }
    }
    let operations = vec![
        vec![Op::Lock { row: "x".into() }, Op::Commit],
        vec![write("x", 2), Op::Commit],
    ];
    let result = labs::run(
        &tx(
            Isolation::ReadCommitted,
            &[("x", 1)],
            operations,
            &[(0, 0), (1, 0)],
        ),
        1,
        &[],
    )
    .unwrap();
    assert!(!result.complete);
    assert_eq!(result.metrics.aborted_transactions, 0);
    assert!(result.steps.iter().any(|step| step.action == "waitForLock"));
    let operations = vec![
        vec![
            Op::Lock { row: "a".into() },
            Op::Lock { row: "b".into() },
            Op::Commit,
        ],
        vec![
            Op::Lock { row: "b".into() },
            Op::Lock { row: "a".into() },
            Op::Commit,
        ],
    ];
    let result = labs::run(
        &tx(
            Isolation::ReadCommitted,
            &[("a", 1), ("b", 1)],
            operations,
            &[(0, 0), (1, 0), (0, 1), (1, 1), (0, 2), (1, 2)],
        ),
        1,
        &[],
    )
    .unwrap();
    assert!(result.complete);
    assert_eq!(result.metrics.aborted_transactions, 1);
    assert_eq!(result.metrics.committed_transactions, 1);
}

proptest::proptest! {
    #![proptest_config(proptest::test_runner::Config::with_cases(32))]
    #[test]
    fn raft_keeps_one_leader_per_term_and_never_changes_a_committed_prefix(seed in 0u64..10_000) {
        let spec=raft(true,6);
        let baseline=labs::run(&spec,seed,&[]).unwrap();
        let leader=baseline.steps.iter().find(|step|step.action=="leader").unwrap().actor.clone();
        let peers:Vec<_>=(0..3).map(|index|format!("n{index}")).filter(|id|id!=&leader).collect();
        let events=vec![Event::Cut {at:0.8,connection:labs::connection_id(&leader,&peers[0]),duration:Some(0.7)},Event::Cut {at:0.8,connection:labs::connection_id(&leader,&peers[1]),duration:None},Event::Heal {at:1.5,connection:labs::connection_id(&leader,&peers[1])}];
        let result=labs::run(&spec,seed,&events).unwrap();
        proptest::prop_assert!(result.pass);
        let mut leaders=BTreeMap::new();let mut committed=BTreeMap::new();let mut votes=BTreeMap::new();
        for step in &result.steps {
            if step.action=="leader" {
                let LabValue::Number(term)=step.state[&format!("{}:term",step.actor)] else {panic!("term")};
                let previous=leaders.insert(term as u64,step.actor.clone());proptest::prop_assert!(previous.is_none_or(|prior|prior==step.actor));
            }
            for actor in ["n0","n1","n2"] {
                let LabValue::Number(term)=step.state[&format!("{actor}:term")] else {panic!("term")};
                if let LabValue::Text(vote)=&step.state[&format!("{actor}:votedFor")] {
                    let previous=votes.insert((actor,term as u64),vote.clone());proptest::prop_assert!(previous.is_none_or(|prior|prior==*vote));
                }
                let LabValue::Number(index)=step.state[&format!("{actor}:commitIndex")] else {panic!("commit index")};
                for index in 1..=index as usize {
                    let key=format!("{actor}:log:{index}:value");let value=step.state[&key].clone();
                    let previous=committed.insert(key,value.clone());proptest::prop_assert!(previous.is_none_or(|prior|prior==value));
                }
            }
        }
    }
}
fn raft(fencing: bool, count: usize) -> LabSpec {
    LabSpec::Raft {
        nodes: (0..3)
            .map(|index| RaftNode {
                id: format!("n{index}"),
                alive: true,
            })
            .collect(),
        heartbeat_ms: 50.0,
        election_min_ms: 150.0,
        election_max_ms: 300.0,
        fencing,
        entries: (0..count).map(|index| format!("entry-{index}")).collect(),
    }
}
#[test]
fn majority_commits_and_a_single_node_cannot_elect_itself() {
    let spec = raft(true, 5);
    let result = labs::run(&spec, 17, &[]).unwrap();
    assert!(result.pass, "{:#?}", result.metrics);
    assert_eq!(result.metrics.committed_entries, 5);
    assert_eq!(result.metrics.lost_entries, 0);
    let final_state = state(&result);
    for index in 1..=6 {
        assert_eq!(
            final_state[&format!("n0:log:{index}:value")],
            final_state[&format!("n1:log:{index}:value")]
        );
        assert_eq!(
            final_state[&format!("n0:log:{index}:value")],
            final_state[&format!("n2:log:{index}:value")]
        );
    }
    let mut minority = raft(true, 1);
    if let LabSpec::Raft { nodes, .. } = &mut minority {
        nodes[1].alive = false;
        nodes[2].alive = false;
    }
    let result = labs::run(&minority, 17, &[]).unwrap();
    assert!(!result.complete);
    assert_eq!(result.metrics.committed_entries, 0);
    assert!(!result.steps.iter().any(|step| step.action == "leader"));
}
#[test]
fn leader_failure_preserves_committed_entries_and_elects_again() {
    let spec = raft(true, 8);
    let baseline = labs::run(&spec, 17, &[]).unwrap();
    let leader = baseline
        .steps
        .iter()
        .find(|step| step.action == "leader")
        .unwrap()
        .actor
        .clone();
    let result = labs::run(
        &spec,
        17,
        &[Event::Fail {
            at: 0.8,
            part: Some(leader),
            zone: None,
            duration: Some(0.5),
        }],
    )
    .unwrap();
    assert!(result.pass, "{:#?}", result.metrics);
    assert_eq!(result.metrics.committed_entries, 8);
    assert!(
        result
            .steps
            .iter()
            .filter(|step| step.action == "leader")
            .count()
            >= 2
    );
}
#[test]
fn partitions_expose_stale_leaders_and_fencing_rejects_their_writes() {
    let baseline = labs::run(&raft(true, 12), 17, &[]).unwrap();
    let leader = baseline
        .steps
        .iter()
        .find(|step| step.action == "leader")
        .unwrap()
        .actor
        .clone();
    let events: Vec<_> = (0..3)
        .map(|index| format!("n{index}"))
        .filter(|id| id != &leader)
        .map(|other| Event::Partition {
            at: 0.8,
            a: leader.clone(),
            b: other,
            duration: 1.0,
        })
        .collect();
    for fencing in [true, false] {
        let result = labs::run(&raft(fencing, 12), 17, &events).unwrap();
        assert_eq!(result.metrics.committed_entries, 12);
        assert_eq!(result.metrics.stale_leader_writes == 0, fencing);
        assert_eq!(result.pass, fencing);
    }
}
#[test]
fn tight_timeout_ranges_produce_split_votes() {
    let mut spec = raft(true, 1);
    if let LabSpec::Raft {
        election_max_ms, ..
    } = &mut spec
    {
        *election_max_ms = 150.001;
    }
    let result = labs::run(&spec, 5, &[]).unwrap();
    assert!(result.metrics.split_votes > 0);
}
fn clock(mode: ClockMode) -> LabSpec {
    LabSpec::Clock {
        mode,
        nodes: vec![
            ClockNode {
                id: "a".into(),
                skew_ms: 1000.0,
            },
            ClockNode {
                id: "b".into(),
                skew_ms: 0.0,
            },
        ],
        writes: vec![
            ClockWrite {
                at: 0.0,
                node: "a".into(),
                key: "x".into(),
                value: "first".into(),
            },
            ClockWrite {
                at: 0.1,
                node: "b".into(),
                key: "x".into(),
                value: "second".into(),
            },
        ],
    }
}
#[test]
fn hybrid_clocks_preserve_causal_order_under_physical_skew() {
    for mode in [
        ClockMode::LastWriteWins,
        ClockMode::VersionVector,
        ClockMode::HybridLogical,
    ] {
        let result = labs::run(&clock(mode), 4, &[]).unwrap();
        let lost = mode == ClockMode::LastWriteWins;
        assert_eq!(result.metrics.lost_writes, u32::from(lost));
        assert_eq!(
            state(&result)["a:value:x:0"],
            LabValue::Text(if lost { "first" } else { "second" }.into())
        );
    }
}
#[test]
fn vectors_keep_concurrent_siblings_and_hlc_does_not_claim_to_detect_causality() {
    let events = [Event::Partition {
        at: 0.0,
        a: "a".into(),
        b: "b".into(),
        duration: 0.3,
    }];
    let vector = labs::run(&clock(ClockMode::VersionVector), 4, &events).unwrap();
    assert!(vector.pass);
    assert_eq!(vector.metrics.lost_writes, 0);
    assert_eq!(state(&vector)["a:siblings:x"], LabValue::Number(2.0));
    assert!(has(&vector, Anomaly::ClockConflict));
    let hlc = labs::run(&clock(ClockMode::HybridLogical), 4, &events).unwrap();
    assert_eq!(hlc.metrics.lost_writes, 1);
    assert!(!hlc.pass);
}
