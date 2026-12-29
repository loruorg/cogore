#![cfg(feature = "labs")]
#[path = "support/work_queue_v2.rs"]
mod fixture;

use cogore_content::{PropertyValue, work_queue_v2::*};
use cogore_sim::labs::work_queue_v2::*;
use fixture::*;

fn race(delay: u32) -> WorkQueueSpecV2 {
    source(
        &["job"],
        vec![
            enqueue("submit", 0, "job"),
            reserve("first", 1, W0, 0),
            reserve("later", 1, W1, delay),
            complete("complete-first", 10, W0, "first"),
        ],
        &["job"],
        &[],
        100,
    )
}
fn run(source: &WorkQueueSpecV2, board: &cogore_content::BoardSnapshot) -> WorkQueueResultV2 {
    let mut machine = machine(source, board);
    machine.finish();
    machine.view()
}
fn node<'a>(result: &'a WorkQueueResultV2, id: &str) -> &'a WorkQueueNodeViewV2 {
    result
        .nodes
        .iter()
        .find(|node| node.actor_id == id)
        .unwrap()
}

#[test]
fn one_dispatcher_serializes_real_claims_without_a_store_and_releases_capacity() {
    let result = run(&race(0), &local());
    assert!(result.passed, "{result:#?}");
    assert_eq!(result.processing_attempts, 1);
    assert!(
        result
            .trace
            .iter()
            .any(|row| row.outcome == WorkQueueOutcomeV2::Busy)
    );
    let release = result
        .trace
        .iter()
        .find(|row| row.actor_id == INBOX && row.command == "release")
        .unwrap();
    assert!(release.edge_id.is_some());
    assert!(node(&result, INBOX).capacity_jobs.is_empty());
    let row = &node(&result, D0).rows[0];
    assert_eq!(row.state, WorkQueueRowStateV2::Ready);
    assert_eq!(row.attempts, 1);
    assert_eq!(result.completed, ["job"]);
}

#[test]
fn cached_claim_reopens_volatile_completion_but_the_record_store_rejects_it() {
    let source = race(20);
    let bad = run(&source, &local());
    assert!(!bad.passed);
    assert!(
        bad.witnesses
            .contains(&WorkQueueWitnessV2::TerminalReopened)
    );
    let reopened = bad
        .trace
        .iter()
        .find(|row| {
            row.witnesses
                .contains(&WorkQueueWitnessV2::TerminalReopened)
        })
        .unwrap();
    assert_eq!(reopened.time_ms, 21);
    assert_eq!(reopened.after.as_ref().unwrap().attempts, 2);
    let mut board = local();
    store(&mut board, D0, S0);
    let good = run(&source, &board);
    assert!(good.passed, "{good:#?}");
    assert_eq!(good.processing_attempts, 1);
    assert!(good.trace.iter().any(|row| row.actor_id == S0
        && row.command == "prepare"
        && row.outcome == WorkQueueOutcomeV2::Empty));
    assert_eq!(
        node(&good, S0).rows[0].state,
        WorkQueueRowStateV2::Completed
    );
}

#[test]
fn direct_inbox_issues_two_exact_inbox_receipts_from_two_cached_reads() {
    let mut machine = machine(&race(0), &direct());
    machine.finish();
    let result = machine.view();
    assert!(!result.passed);
    assert!(result.witnesses.contains(&WorkQueueWitnessV2::Overlap));
    assert_eq!(result.processing_attempts, 2);
    let last_issued = result
        .trace
        .iter()
        .rposition(|row| row.command == "reserved")
        .unwrap();
    let view = machine.scrub(last_issued as u32 + 1).unwrap();
    let inbox = node(&view, INBOX);
    assert_eq!(inbox.capacity_jobs, ["job"]);
    assert_eq!(inbox.direct_receipts.len(), 2);
    for receipt in &inbox.direct_receipts {
        assert_eq!(receipt.issuer_id.as_str(), INBOX);
        assert_eq!(receipt.authority_id.as_str(), INBOX);
        assert_eq!(receipt.deadline_ms, 61);
    }
    assert_ne!(
        inbox.direct_receipts[0].generation,
        inbox.direct_receipts[1].generation
    );
}

#[test]
fn direct_store_write_uses_its_declared_release_edge_and_cannot_hide_a_missing_edge() {
    let source = source(
        &["job"],
        vec![
            enqueue("submit", 0, "job"),
            reserve("claim", 1, W0, 0),
            complete("done", 10, W0, "claim"),
        ],
        &["job"],
        &[],
        100,
    );
    let mut board = local();
    store(&mut board, D0, S0);
    let complete = board
        .connections
        .iter_mut()
        .find(|edge| edge.from.node == W0 && edge.from.port == "complete")
        .unwrap();
    complete.to.node = S0.into();
    complete.to.port = "write".into();
    let result = run(&source, &board);
    assert!(result.passed, "{result:#?}");
    let write = result
        .trace
        .iter()
        .position(|row| row.actor_id == S0 && row.command == "callbackComplete")
        .unwrap();
    let release = result
        .trace
        .iter()
        .position(|row| row.actor_id == INBOX && row.command == "release")
        .unwrap();
    assert!(write < release);
    assert!(result.trace[release].edge_id.is_some());
    board
        .connections
        .iter_mut()
        .find(|edge| edge.from.node == S0 && edge.from.port == "released")
        .unwrap()
        .cut = true;
    let missing = run(&source, &board);
    assert!(!missing.passed);
    assert!(missing.witnesses.contains(&WorkQueueWitnessV2::Unrouted));
    assert!(
        missing
            .witnesses
            .contains(&WorkQueueWitnessV2::CapacityLeak)
    );
    assert_eq!(missing.completed, ["job"]);
    assert_eq!(node(&missing, INBOX).capacity_jobs, ["job"]);
}

#[test]
fn independent_stores_execute_two_claims_but_a_shared_store_has_one_owner() {
    let source = source(
        &["job"],
        vec![
            enqueue("submit", 0, "job"),
            reserve("first", 1, W0, 0),
            reserve("second", 1, W1, 0),
            complete("done-first", 10, W0, "first"),
            complete("done-second", 11, W1, "second"),
        ],
        &["job"],
        &[],
        100,
    );
    let bad = run(&source, &pair(false));
    assert!(!bad.passed);
    assert!(bad.witnesses.contains(&WorkQueueWitnessV2::Overlap));
    assert_eq!(bad.processing_attempts, 2);
    assert!(bad.trace.iter().any(|row| row.actor_id == INBOX
        && row.command == "take"
        && row.outcome == WorkQueueOutcomeV2::AlreadyRemoved));
    for store_id in [S0, S1] {
        let row = &node(&bad, store_id).rows[0];
        assert_eq!(row.attempts, 1);
        assert_eq!(
            row.receipt.as_ref().unwrap().authority_id.as_str(),
            store_id
        );
    }
    let good = run(&source, &pair(true));
    assert!(good.passed, "{good:#?}");
    assert_eq!(good.processing_attempts, 1);
    assert!(good.trace.iter().any(|row| row.actor_id == S0
        && row.command == "prepare"
        && row.outcome == WorkQueueOutcomeV2::Busy));
}

#[test]
fn capacity_rejection_cancels_provisional_claim_without_attempt_or_generation_reuse() {
    let source = source(
        &["job", "other"],
        vec![
            enqueue("submit-job", 0, "job"),
            reserve("first", 1, W0, 0),
            reserve("full", 1, W1, 19),
            reserve("after-full", 1, W1, 39),
            complete("finish-job", 10, W0, "first"),
            enqueue("submit-other", 11, "other"),
            reserve("other-call", 12, W0, 0),
            complete("finish-other", 30, W0, "other-call"),
            complete("finish-late", 50, W1, "after-full"),
        ],
        &["job", "other"],
        &[],
        120,
    );
    for (mut board, authority, cancel_generation, next_generation, attempt) in [
        (local(), D0, 2u32, 3u32, 2u16),
        (pair(false), S1, 1u32, 2u32, 1u16),
    ] {
        set(&mut board, INBOX, "capacityJobs", 1.);
        let result = run(&source, &board);
        assert_eq!(result.processing_attempts, 3);
        let rejection = result
            .trace
            .iter()
            .find(|row| row.command == "take" && row.reservation_id.as_deref() == Some("full"))
            .unwrap();
        assert_eq!(rejection.outcome, WorkQueueOutcomeV2::QueueFull);
        let cancelled = result
            .trace
            .iter()
            .find(|row| row.actor_id == authority && row.outcome == WorkQueueOutcomeV2::Cancelled)
            .unwrap();
        assert_eq!(
            cancelled.after.as_ref().unwrap().generation,
            cancel_generation
        );
        assert_eq!(cancelled.after.as_ref().unwrap().attempts, attempt - 1);
        let next = result
            .trace
            .iter()
            .find(|row| {
                row.actor_id == authority
                    && row.outcome == WorkQueueOutcomeV2::Reserved
                    && row.reservation_id.as_deref() == Some("after-full")
            })
            .unwrap();
        let receipt = next.after.as_ref().unwrap().receipt.as_ref().unwrap();
        assert_eq!(receipt.generation, u64::from(next_generation));
        assert_eq!(receipt.attempt, u64::from(attempt));
        assert!(
            result
                .witnesses
                .contains(&WorkQueueWitnessV2::TerminalReopened)
        );
    }
}

#[test]
fn expiry_is_a_real_store_transaction_before_same_time_callback_and_then_returns_work() {
    let source = source(
        &["job"],
        vec![
            enqueue("submit", 0, "job"),
            reserve("old", 1, W0, 0),
            complete("at-deadline", 61, W0, "old"),
            reserve("new", 72, W1, 0),
            complete("finish", 80, W1, "new"),
        ],
        &["job"],
        &[],
        160,
    );
    let result = run(&source, &good());
    assert!(result.passed, "{result:#?}");
    assert_eq!(result.processing_attempts, 2);
    let intent = result
        .trace
        .iter()
        .position(|row| row.time_ms == 61 && row.command == "expiryIntent")
        .unwrap();
    let close = result
        .trace
        .iter()
        .position(|row| row.time_ms == 61 && row.actor_id == S0 && row.command == "close")
        .unwrap();
    let callback = result
        .trace
        .iter()
        .position(|row| {
            row.time_ms == 61 && row.actor_id == D0 && row.command == "callbackComplete"
        })
        .unwrap();
    assert_eq!(result.trace[intent].phase, 0);
    assert!(intent < close && close < callback);
    assert!(result.trace[close].edge_id.is_some());
    assert_eq!(
        result.trace[callback].outcome,
        WorkQueueOutcomeV2::InvalidReceipt
    );
    assert!(
        result
            .trace
            .iter()
            .any(|row| row.actor_id == TIMER && row.command == "schedule")
    );
    assert!(
        result
            .trace
            .iter()
            .any(|row| row.actor_id == INBOX && row.command == "ready" && row.time_ms == 71)
    );
}

#[test]
fn stale_ordinary_write_executes_but_the_dispatcher_rejects_it_without_changing_the_row() {
    let source = source(
        &["job"],
        vec![
            enqueue("submit", 0, "job"),
            reserve("old", 1, W0, 0),
            reserve("new", 72, W1, 0),
            fail("old-fail", 75, W0, "old"),
            complete("old-done", 76, W0, "old"),
            complete("new-done", 80, W1, "new"),
        ],
        &["job"],
        &[],
        160,
    );
    let checked = run(&source, &good());
    assert!(checked.passed, "{checked:#?}");
    assert!(checked.trace.iter().any(|row| row.time_ms == 76
        && row.actor_id == D0
        && row.outcome == WorkQueueOutcomeV2::InvalidReceipt));
    let mut board = good();
    let edge = board
        .connections
        .iter_mut()
        .find(|edge| edge.from.node == W0 && edge.from.port == "complete")
        .unwrap();
    edge.to.node = S0.into();
    edge.to.port = "write".into();
    let ordinary = run(&source, &board);
    assert!(!ordinary.passed);
    let write = ordinary
        .trace
        .iter()
        .find(|row| row.time_ms == 76 && row.actor_id == S0 && row.command == "callbackComplete")
        .unwrap();
    assert!(write.witnesses.contains(&WorkQueueWitnessV2::StaleWrite));
    assert_eq!(
        write.before.as_ref().unwrap().state,
        WorkQueueRowStateV2::Leased
    );
    assert_eq!(
        write.after.as_ref().unwrap().state,
        WorkQueueRowStateV2::Completed
    );
    assert_ne!(
        write.before.as_ref().unwrap().receipt,
        write.after.as_ref().unwrap().receipt
    );
}

#[test]
fn transient_failures_keep_identity_and_poison_retention_has_one_bounded_entry() {
    let source = source(
        &["job", "poison"],
        vec![
            enqueue("submit-job", 0, "job"),
            reserve("job-first", 1, W0, 0),
            fail("job-fail", 5, W0, "job-first"),
            fail("job-fail-repeat", 6, W0, "job-first"),
            reserve("job-second", 16, W1, 0),
            complete("job-done", 20, W1, "job-second"),
            complete("job-done-repeat", 21, W1, "job-second"),
            enqueue("submit-poison", 22, "poison"),
            reserve("poison-1", 23, W0, 0),
            fail("poison-fail-1", 25, W0, "poison-1"),
            reserve("poison-2", 36, W0, 0),
            fail("poison-fail-2", 38, W0, "poison-2"),
            reserve("poison-3", 49, W0, 0),
            fail("poison-fail-3", 51, W0, "poison-3"),
            fail("poison-repeat", 52, W0, "poison-3"),
            reserve("after-dlq", 80, W1, 0),
        ],
        &["job"],
        &["poison"],
        160,
    );
    for mut board in [good(), pair(true)] {
        if !board.parts.iter().any(|part| part.id == TIMER) {
            add(&mut board, S1, WorkQueueActorRoleV2::Store);
            retry(&mut board, &[D0, D1], S1);
        }
        set(&mut board, INBOX, "capacityJobs", 1.);
        let result = run(&source, &board);
        assert!(result.passed, "{result:#?}");
        assert_eq!(result.processing_attempts, 5);
        assert_eq!(result.completed, ["job"]);
        assert_eq!(result.dead_letters, ["poison"]);
        assert_eq!(
            result
                .nodes
                .iter()
                .map(|node| node.retained.len())
                .sum::<usize>(),
            1
        );
        assert_eq!(node(&result, TIMER).timers.len(), 2);
        assert!(
            result
                .trace
                .iter()
                .any(|row| row.outcome == WorkQueueOutcomeV2::AlreadyCompleted)
        );
        assert!(
            result
                .trace
                .iter()
                .any(|row| row.outcome == WorkQueueOutcomeV2::AlreadyClosed)
        );
        assert!(node(&result, INBOX).capacity_jobs.is_empty());
    }
}

#[test]
fn checked_graph_rejects_overrides_and_ambiguous_routes_but_accepts_missing_and_cut_routes() {
    let source = race(0);
    let catalog = catalog();
    let board = good();
    for value in [-0.0, 0.5, f64::NAN, f64::INFINITY, 257.] {
        let mut bad = board.clone();
        set(&mut bad, INBOX, "capacityJobs", value);
        assert!(check_work_queue_v2(&source, &bad, &catalog).is_err());
    }
    let mut bad = board.clone();
    bad.parts
        .iter_mut()
        .find(|part| part.id == INBOX)
        .unwrap()
        .props
        .insert("deadLetters".into(), PropertyValue::Bool(true));
    assert!(check_work_queue_v2(&source, &bad, &catalog).is_err());
    let mut bad = board.clone();
    edge(&mut bad, W0, "reserve", INBOX, "reserve");
    assert!(check_work_queue_v2(&source, &bad, &catalog).is_err());
    let mut bad = board.clone();
    bad.parts
        .iter_mut()
        .find(|part| part.id == W0)
        .unwrap()
        .part_type = "queue.dispatcher".into();
    assert!(check_work_queue_v2(&source, &bad, &catalog).is_err());
    let mut incomplete = board;
    incomplete
        .connections
        .iter_mut()
        .find(|edge| edge.from.node == W0 && edge.from.port == "reserve")
        .unwrap()
        .cut = true;
    let checked = check_work_queue_v2(&source, &incomplete, &catalog).unwrap();
    assert_eq!(
        checked.selection().routes.len() + 1,
        checked.board().connections.len()
    );
    let mut machine = WorkQueueMachineV2::new(checked);
    machine.finish();
    assert!(
        machine
            .view()
            .witnesses
            .contains(&WorkQueueWitnessV2::Unrouted)
    );
}

#[test]
fn every_event_cursor_scrubs_to_the_same_state_and_canonical_board_order_changes_nothing() {
    let source = race(20);
    let board = good();
    let mut live = machine(&source, &board);
    let mut prefix = Vec::new();
    while live.step(1) == 1 {
        prefix.push(live.view());
    }
    let result = live.view();
    assert!(result.passed, "{result:#?}");
    for (index, view) in prefix.iter().enumerate() {
        let mut scrubbed = live.scrub(index as u32 + 1).unwrap();
        if index + 1 == prefix.len() {
            scrubbed.stop = view.stop;
            scrubbed.passed = view.passed;
        }
        assert_eq!(&scrubbed, view);
    }
    assert_eq!(live.scrub(result.cursor).unwrap(), result);
    assert!(live.scrub(result.cursor + 1).is_none());
    let mut reordered = board;
    reordered.parts.reverse();
    reordered.connections.reverse();
    assert_eq!(run(&source, &reordered), result);
    let json = result.encode_json().unwrap();
    assert!(json.len() < 32 * 1024 * 1024);
}

#[test]
fn catalog_input_connection_limits_include_all_connected_edges() {
    let source = race(0);
    let board = good();
    let mut catalog = catalog();
    let reserve = catalog
        .parts
        .get_mut("queue.dispatcher")
        .unwrap()
        .ports
        .iter_mut()
        .find(|port| port.id == "reserve")
        .unwrap();
    reserve.max_links = 1;
    let error = check_work_queue_v2(&source, &board, &catalog).unwrap_err();
    assert_eq!(error.message, "port link limit exceeded");
    let mut cut = board.clone();
    cut.connections
        .iter_mut()
        .find(|edge| edge.from.node == W1 && edge.from.port == "reserve")
        .unwrap()
        .cut = true;
    assert_eq!(
        check_work_queue_v2(&source, &cut, &catalog)
            .unwrap_err()
            .message,
        "port link limit exceeded"
    );
    cut.connections
        .retain(|edge| !(edge.from.node == W1 && edge.from.port == "reserve"));
    assert!(check_work_queue_v2(&source, &cut, &catalog).is_ok());
    catalog
        .parts
        .get_mut("queue.dispatcher")
        .unwrap()
        .ports
        .iter_mut()
        .find(|port| port.id == "reserve")
        .unwrap()
        .max_links = 2;
    assert!(check_work_queue_v2(&source, &board, &catalog).is_ok());
}

#[test]
fn distinct_authorities_do_not_merge_retry_or_dead_letter_closures() {
    for max_attempts in [1., 3.] {
        let source = source(
            &["job"],
            vec![
                enqueue("submit", 0, "job"),
                reserve("a", 1, W0, 0),
                reserve("b", 1, W1, 0),
                fail("a-fail", 5, W0, "a"),
                fail("b-fail", 5, W1, "b"),
            ],
            &[],
            &["job"],
            100,
        );
        let mut board = pair(false);
        retry(&mut board, &[D0, D1], S0);
        set(&mut board, INBOX, "maxAttempts", max_attempts);
        let result = run(&source, &board);
        assert!(!result.passed);
        assert!(result.witnesses.contains(&WorkQueueWitnessV2::Overlap));
        assert!(result.witnesses.contains(&WorkQueueWitnessV2::Conflict));
        let (actor, command) = if max_attempts == 1. {
            (S0, "append")
        } else {
            (TIMER, "schedule")
        };
        let deliveries: Vec<_> = result
            .trace
            .iter()
            .filter(|row| row.actor_id == actor && row.command == command)
            .collect();
        assert_eq!(deliveries.len(), 2);
        assert_eq!(deliveries[1].outcome, WorkQueueOutcomeV2::Conflict);
        if max_attempts == 1. {
            let retained = &node(&result, S0).retained;
            assert_eq!(retained.len(), 1);
            assert_eq!(retained[0].authority_id.as_str(), S0);
            assert_eq!(
                node(&result, S1).rows[0].state,
                WorkQueueRowStateV2::ExhaustedPendingRetention
            );
        } else {
            let timers = &node(&result, TIMER).timers;
            assert_eq!(timers.len(), 1);
            assert_eq!(timers[0].receipt.authority_id.as_str(), S0);
            assert_eq!(node(&result, INBOX).ready_jobs, ["job"]);
        }
    }
}

#[test]
fn horizon_keeps_live_or_delayed_work_open_but_settles_terminal_delivery_at_the_limit() {
    let incomplete = source(
        &["job"],
        vec![enqueue("submit", 0, "job"), reserve("claim", 1, W0, 0)],
        &["job"],
        &[],
        20,
    );
    let pending = run(&incomplete, &good());
    assert!(!pending.passed);
    assert_eq!(pending.stop, WorkQueueStopV2::Horizon);
    assert_eq!(pending.time_ms, 20);
    assert_eq!(
        node(&pending, S0).rows[0].state,
        WorkQueueRowStateV2::Leased
    );
    assert_eq!(node(&pending, INBOX).capacity_jobs, ["job"]);
    let terminal = source(
        &["job"],
        vec![
            enqueue("submit", 0, "job"),
            reserve("claim", 1, W0, 0),
            complete("done", 20, W0, "claim"),
        ],
        &["job"],
        &[],
        20,
    );
    let mut m = machine(&terminal, &good());
    m.finish();
    let done = m.view();
    assert!(done.passed, "{done:#?}");
    assert_eq!(done.stop, WorkQueueStopV2::Horizon);
    assert_eq!(done.time_ms, 20);
    assert!(
        done.trace
            .iter()
            .any(|row| row.time_ms == 20 && row.actor_id == INBOX && row.command == "release")
    );
    assert_eq!(m.scrub(done.cursor).unwrap(), done);
    let delayed = source(
        &["job"],
        vec![
            enqueue("submit", 0, "job"),
            reserve("claim", 1, W0, 0),
            fail("fail", 15, W0, "claim"),
        ],
        &["job"],
        &[],
        20,
    );
    let waiting = run(&delayed, &good());
    assert!(!waiting.passed);
    assert_eq!(node(&waiting, TIMER).timers.len(), 1);
    assert!(!node(&waiting, TIMER).timers[0].emitted);
    assert_eq!(
        node(&waiting, S0).rows[0].state,
        WorkQueueRowStateV2::RetryWait
    );
}

#[test]
fn exhausted_jobs_keep_capacity_until_an_actual_append_and_release() {
    let source = source(
        &["job"],
        vec![
            enqueue("submit", 0, "job"),
            reserve("claim", 1, W0, 0),
            fail("fail", 5, W0, "claim"),
            reserve("after", 20, W1, 0),
        ],
        &[],
        &["job"],
        100,
    );
    let mut board = good();
    set(&mut board, INBOX, "maxAttempts", 1.);
    let complete = run(&source, &board);
    assert!(complete.passed, "{complete:#?}");
    assert_eq!(complete.processing_attempts, 1);
    board
        .connections
        .iter_mut()
        .find(|edge| edge.from.node == D0 && edge.from.port == "exhausted")
        .unwrap()
        .cut = true;
    let missing = run(&source, &board);
    assert!(!missing.passed);
    assert!(missing.dead_letters.is_empty());
    assert_eq!(node(&missing, INBOX).capacity_jobs, ["job"]);
    assert_eq!(
        node(&missing, S0).rows[0].state,
        WorkQueueRowStateV2::ExhaustedPendingRetention
    );
    assert!(missing.witnesses.contains(&WorkQueueWitnessV2::Unrouted));
    assert_eq!(missing.processing_attempts, 1);
}

#[test]
fn wrong_worker_and_pause_do_not_close_another_workers_receipt() {
    let source = source(
        &["job"],
        vec![
            enqueue("submit", 0, "job"),
            reserve("claim", 1, W0, 0),
            complete("wrong-worker", 5, W1, "claim"),
            serde_json::json!({"id":"pause","atMs":6,"action":{"kind":"pauseWorker","workerId":W0,"durationMs":4}}),
            fail("paused-fail", 7, W0, "claim"),
            complete("done", 10, W0, "claim"),
            complete("repeat", 11, W0, "claim"),
            fail("wrong-repeat", 12, W0, "claim"),
        ],
        &["job"],
        &[],
        100,
    );
    let result = run(&source, &good());
    assert!(result.passed, "{result:#?}");
    assert_eq!(result.processing_attempts, 1);
    assert!(
        result
            .trace
            .iter()
            .any(|row| row.time_ms == 5 && row.outcome == WorkQueueOutcomeV2::InvalidReceipt)
    );
    assert!(result.trace.iter().any(|row| row.time_ms == 7
        && row.command == "sourceCallback"
        && row.outcome == WorkQueueOutcomeV2::Paused));
    assert!(
        result
            .trace
            .iter()
            .any(|row| row.time_ms == 11 && row.outcome == WorkQueueOutcomeV2::AlreadyCompleted)
    );
    assert!(
        result
            .trace
            .iter()
            .any(|row| row.time_ms == 12 && row.outcome == WorkQueueOutcomeV2::InvalidReceipt)
    );
}

#[test]
fn accepted_source_bounds_cannot_create_an_unbounded_event_graph() {
    let mut operations = vec![enqueue("submit", 0, "job")];
    for index in 1..MAX_WORK_QUEUE_V2_OPERATIONS {
        operations.push(reserve(
            &format!("call-{index}"),
            1,
            if index % 2 == 0 { W0 } else { W1 },
            0,
        ));
    }
    let source = source(&["job"], operations, &["job"], &[], 100);
    let result = run(&source, &good());
    assert_eq!(result.stop, WorkQueueStopV2::EventLimit);
    assert!(!result.passed);
    assert!(result.trace.len() <= MAX_WORK_QUEUE_V2_EVENTS);
    assert!(
        result
            .nodes
            .iter()
            .all(|node| node.rows.len() <= 1 && node.timers.len() <= 1 && node.retained.len() <= 1)
    );
    assert!(result.encode_json().unwrap().len() < 32 * 1024 * 1024);
}

#[test]
fn concurrency_and_terminal_lessons_do_not_allow_retry_limits_to_hide_their_witness() {
    let mut first = race(0);
    let mut second = race(20);
    first.policy.max_attempts.min = 2;
    second.policy.max_attempts.min = 2;
    for (source, mut board, witness) in [
        (&first, direct(), WorkQueueWitnessV2::Overlap),
        (&second, local(), WorkQueueWitnessV2::TerminalReopened),
    ] {
        set(&mut board, INBOX, "maxAttempts", 1.);
        assert!(check_work_queue_v2(source, &board, &catalog()).is_err());
        for maximum in 2..=16 {
            set(&mut board, INBOX, "maxAttempts", f64::from(maximum));
            let result = run(source, &board);
            assert!(!result.passed, "maxAttempts={maximum}");
            assert!(
                result.witnesses.contains(&witness),
                "maxAttempts={maximum}: {result:#?}"
            );
        }
    }
    assert!(run(&first, &good()).passed);
    assert!(run(&second, &good()).passed);
}

#[test]
fn simultaneous_duplicate_fail_closes_once_before_the_dispatcher_receives_its_reply() {
    for maximum in [1., 3.] {
        let mut operations = vec![
            enqueue("submit", 0, "job"),
            reserve("first", 1, W0, 0),
            fail("fail-first", 5, W0, "first"),
            fail("fail-same-time", 5, W0, "first"),
        ];
        if maximum > 1. {
            operations.extend([
                reserve("retry", 16, W1, 0),
                complete("done", 22, W1, "retry"),
            ]);
        }
        let (completed, dead_letters) = if maximum == 1. {
            (&[][..], &["job"][..])
        } else {
            (&["job"][..], &[][..])
        };
        let source = source(&["job"], operations, completed, dead_letters, 100);
        let mut board = good();
        set(&mut board, INBOX, "maxAttempts", maximum);
        let result = run(&source, &board);
        assert!(result.passed, "{result:#?}");
        let closes: Vec<_> = result
            .trace
            .iter()
            .enumerate()
            .filter(|(_, row)| row.time_ms == 5 && row.actor_id == S0 && row.command == "close")
            .collect();
        assert_eq!(closes.len(), 2);
        assert_eq!(
            closes[0].1.outcome,
            if maximum == 1. {
                WorkQueueOutcomeV2::Exhausted
            } else {
                WorkQueueOutcomeV2::Failed
            }
        );
        assert_eq!(closes[1].1.outcome, WorkQueueOutcomeV2::AlreadyClosed);
        assert_eq!(closes[1].1.before, closes[1].1.after);
        let first_reply = result
            .trace
            .iter()
            .position(|row| row.time_ms == 5 && row.actor_id == D0 && row.command == "closed")
            .unwrap();
        assert!(
            closes[1].0 < first_reply,
            "Both Store calls must precede its first reply."
        );
        assert_eq!(
            result
                .trace
                .iter()
                .filter(|row| row.command == "schedule" && row.actor_id == TIMER)
                .count(),
            usize::from(maximum > 1.)
        );
        assert_eq!(
            result
                .trace
                .iter()
                .filter(|row| row.command == "append" && row.actor_id == S0)
                .count(),
            usize::from(maximum == 1.)
        );
        assert_eq!(
            result.processing_attempts,
            if maximum == 1. { 1 } else { 2 }
        );
        assert_eq!(node(&result, S0).retained.len(), usize::from(maximum == 1.));
        assert!(node(&result, INBOX).capacity_jobs.is_empty());
    }
}
