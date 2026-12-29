// The module stays unlinked until the engine's total-memory proof passes.
#[path = "../src/caller_state.rs"]
mod caller_state;
use caller_state::*;
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

struct CountAlloc;
thread_local! {
    static TRACK: Cell<bool> = const { Cell::new(false) };
    static ALLOCS: Cell<usize> = const { Cell::new(0) };
}
unsafe impl GlobalAlloc for CountAlloc {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        TRACK.with(|track| {
            if track.get() {
                ALLOCS.with(|count| count.set(count.get() + 1));
            }
        });
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) };
    }
    unsafe fn realloc(&self, ptr: *mut u8, old: Layout, size: usize) -> *mut u8 {
        TRACK.with(|track| {
            if track.get() {
                ALLOCS.with(|count| count.set(count.get() + 1));
            }
        });
        unsafe { System.realloc(ptr, old, size) }
    }
}
#[global_allocator]
static ALLOCATOR: CountAlloc = CountAlloc;

fn capacity() -> CallerCapacity {
    CallerCapacity {
        invocations: 16,
        branches: 64,
        response_segments: 128,
        resources: 16,
    }
}
fn state(slots: f64) -> CallerState {
    CallerState::new(capacity(), &[slots, slots]).unwrap()
}
fn span(from: f64, to: f64) -> Span {
    Span { from, to }
}
fn spec(count: f64, deadline: f64) -> InvocationSpec {
    InvocationSpec {
        owner: 0,
        class: 0,
        span: span(0.0, count),
        at: 0.0,
        deadline,
    }
}
fn plan(index: u16) -> BranchPlan {
    BranchPlan {
        target: 1,
        request_resource: index * 3,
        service_resource: index * 3 + 1,
        response_resource: index * 3 + 2,
        cancellable: true,
        durable_handoff: false,
        max_attempts: 3,
    }
}
fn receipt(resource: u16, serial: u64) -> Receipt {
    Receipt { resource, serial }
}
fn ready(s: &mut CallerState, b: BranchHandle, range: Span, at: f64, p: BranchPlan, serial: u64) {
    s.request_delivered(b, range, at, receipt(p.request_resource, serial))
        .unwrap();
    s.service_completed(b, range, at, receipt(p.service_resource, serial))
        .unwrap();
}
fn conserved(status: InvocationStatus) {
    assert_eq!(
        status.accepted,
        status.pending + status.succeeded + status.failed + status.timed_out + status.cancelled
    );
}

#[test]
fn slow_physical_work_holds_slots_and_partial_returns_release_only_their_count() {
    let mut s = state(10.0);
    let h = s.admit(spec(10.0, 10.0), &[plan(0)]).unwrap();
    let b = s.branch(h, 0).unwrap();
    s.request_delivered(b, span(0.0, 10.0), 0.1, receipt(0, 1))
        .unwrap();
    assert_eq!(s.active_slots(0), Some(10.0));
    assert_eq!(
        s.admit(spec(1.0, 10.0), &[plan(0)]),
        Err(CallerError::ClosedTimestamp)
    );
    let mut extra = spec(1.0, 10.0);
    extra.at = 0.1;
    assert_eq!(s.admit(extra, &[plan(0)]), Err(CallerError::CallerFull));
    s.service_completed(b, span(0.0, 4.0), 2.0, receipt(1, 1))
        .unwrap();
    assert_eq!(s.active_slots(0), Some(10.0));
    let result = s
        .response_delivered(b, span(0.0, 4.0), 2.2, Response::Success, receipt(2, 1))
        .unwrap();
    assert_eq!(result.released, 4.0);
    assert_eq!(s.active_slots(0), Some(6.0));
    s.service_completed(b, span(4.0, 10.0), 4.0, receipt(1, 2))
        .unwrap();
    s.response_delivered(b, span(4.0, 10.0), 4.2, Response::Success, receipt(2, 2))
        .unwrap();
    assert_eq!(s.status(h).unwrap().succeeded, 10.0);
    conserved(s.status(h).unwrap());
    assert_eq!(s.active_slots(0), Some(0.0));
}

#[test]
fn required_fanout_joins_the_same_source_range_and_keeps_error_outcomes_exact() {
    let mut s = state(10.0);
    let h = s.admit(spec(10.0, 10.0), &[plan(0), plan(1)]).unwrap();
    let a = s.branch(h, 0).unwrap();
    let b = s.branch(h, 1).unwrap();
    ready(&mut s, a, span(0.0, 10.0), 0.1, plan(0), 1);
    ready(&mut s, b, span(0.0, 10.0), 0.1, plan(1), 1);
    s.response_delivered(a, span(0.0, 4.0), 1.0, Response::Success, receipt(2, 1))
        .unwrap();
    s.response_delivered(a, span(4.0, 10.0), 1.0, Response::Failure, receipt(2, 2))
        .unwrap();
    assert_eq!(s.active_slots(0), Some(10.0));
    assert_eq!(
        s.response_delivered(b, span(4.0, 10.0), 1.1, Response::Success, receipt(5, 1)),
        Err(CallerError::OutOfOrder)
    );
    let first = s
        .response_delivered(b, span(0.0, 6.0), 1.1, Response::Success, receipt(5, 1))
        .unwrap();
    assert_eq!(
        (first.succeeded, first.failed, first.released),
        (4.0, 2.0, 6.0)
    );
    let last = s
        .response_delivered(b, span(6.0, 10.0), 2.0, Response::Success, receipt(5, 2))
        .unwrap();
    assert_eq!((last.succeeded, last.failed), (0.0, 4.0));
    assert_eq!(s.status(h).unwrap().failed, 6.0);
    conserved(s.status(h).unwrap());
}

#[test]
fn response_deadline_ties_are_equal_in_both_orders_and_horizon_closes_all_due_calls() {
    for first in [true, false] {
        let mut s = state(10.0);
        let h = s.admit(spec(10.0, 1.0), &[plan(0)]).unwrap();
        let b = s.branch(h, 0).unwrap();
        ready(&mut s, b, span(0.0, 10.0), 0.0, plan(0), 1);
        if first {
            s.advance_deadlines(1.0, |_| panic!("equal deadline expired early"))
                .unwrap();
        }
        s.response_delivered(b, span(0.0, 10.0), 1.0, Response::Success, receipt(2, 1))
            .unwrap();
        if !first {
            s.advance_deadlines(1.0, |_| panic!("returned work expired"))
                .unwrap();
        }
        s.close_timestamp(1.0, |_| panic!("returned work expired"))
            .unwrap();
        assert_eq!(s.status(h).unwrap().succeeded, 10.0);
        assert_eq!(
            s.response_delivered(b, span(0.0, 10.0), 1.0, Response::Success, receipt(2, 1)),
            Err(CallerError::ClosedTimestamp)
        );
    }
    let mut s = state(10.0);
    let h = s.admit(spec(10.0, 1.0), &[plan(0)]).unwrap();
    let b = s.branch(h, 0).unwrap();
    ready(&mut s, b, span(0.0, 10.0), 0.0, plan(0), 1);
    assert_eq!(
        s.response_delivered(b, span(0.0, 10.0), 1.1, Response::Success, receipt(2, 1)),
        Err(CallerError::DeadlinePending)
    );
    let mut count = 0.0;
    s.close_timestamp(1.0, |event| {
        count += event.span.count();
        assert_eq!(event.at, 1.0);
    })
    .unwrap();
    assert_eq!(count, 10.0);
    assert_eq!(s.active_slots(0), Some(0.0));
    s.response_delivered(b, span(0.0, 10.0), 1.1, Response::Success, receipt(2, 1))
        .unwrap();
    assert_eq!(s.status(h).unwrap().timed_out, 10.0);
    assert_eq!(s.status(h).unwrap().succeeded, 0.0);
    conserved(s.status(h).unwrap());
}

#[test]
fn cancellation_before_during_and_after_effect_preserves_work_and_waits_for_delivery() {
    for done in [0.0, 4.0, 10.0] {
        let mut s = state(10.0);
        let h = s.admit(spec(10.0, 10.0), &[plan(0)]).unwrap();
        let b = s.branch(h, 0).unwrap();
        s.request_delivered(b, span(0.0, 10.0), 0.1, receipt(0, 1))
            .unwrap();
        if done > 0.0 {
            s.service_completed(b, span(0.0, done), 0.2, receipt(1, 1))
                .unwrap();
        }
        assert_eq!(s.request_cancel(h, 0.3).unwrap(), 10.0);
        assert!(
            !s.branch_progress(b).unwrap().cancelled,
            "sending cancellation is not delivery"
        );
        let result = s.cancel_delivered(b, 0.4, receipt(1, 2)).unwrap();
        assert_eq!(result.observed, 10.0 - done);
        assert_eq!(s.branch_progress(b).unwrap().service_prefix, done);
        assert_eq!(
            s.cancel_delivered(b, 0.4, receipt(1, 3)).unwrap().observed,
            0.0
        );
        if done < 10.0 {
            assert_eq!(
                s.service_completed(b, span(done, 10.0), 0.5, receipt(1, 4)),
                Err(CallerError::IncompleteWork)
            );
        }
        if done > 0.0 {
            s.response_delivered(b, span(0.0, done), 0.5, Response::Success, receipt(2, 1))
                .unwrap();
        }
        assert_eq!(s.status(h).unwrap().cancelled, 10.0);
        conserved(s.status(h).unwrap());
        s.retire(h).unwrap();
    }
}

#[test]
fn an_uncancellable_remote_call_finishes_after_the_caller_releases_its_slot() {
    let mut s = state(10.0);
    let mut p = plan(0);
    p.cancellable = false;
    let h = s.admit(spec(10.0, 10.0), &[p]).unwrap();
    let b = s.branch(h, 0).unwrap();
    s.request_delivered(b, span(0.0, 10.0), 0.1, receipt(0, 1))
        .unwrap();
    s.request_cancel(h, 0.2).unwrap();
    assert_eq!(
        s.cancel_delivered(b, 0.3, receipt(1, 1)).unwrap().observed,
        0.0
    );
    assert_eq!(s.retire(h), Err(CallerError::IncompleteWork));
    assert_eq!(
        s.service_completed(b, span(0.0, 10.0), 2.0, receipt(1, 2))
            .unwrap()
            .observed,
        10.0
    );
    s.response_delivered(b, span(0.0, 10.0), 2.1, Response::Success, receipt(2, 1))
        .unwrap();
    assert_eq!(s.status(h).unwrap().cancelled, 10.0);
    s.retire(h).unwrap();
}

#[test]
fn durable_handoff_waits_for_its_real_ack_and_does_not_wait_for_consumer_work() {
    let mut s = state(10.0);
    let mut p = plan(0);
    p.durable_handoff = true;
    let h = s.admit(spec(10.0, 10.0), &[p]).unwrap();
    let b = s.branch(h, 0).unwrap();
    ready(&mut s, b, span(0.0, 10.0), 0.1, p, 1);
    assert_eq!(
        s.response_delivered(b, span(0.0, 10.0), 0.2, Response::Success, receipt(2, 1)),
        Err(CallerError::IncompleteWork)
    );
    s.durable_admission(b, span(0.0, 10.0), 0.3, receipt(1, 2))
        .unwrap();
    assert_eq!(s.active_slots(0), Some(10.0));
    s.response_delivered(b, span(0.0, 10.0), 0.4, Response::Success, receipt(2, 1))
        .unwrap();
    assert_eq!(s.active_slots(0), Some(0.0));
    let consumer = s
        .admit(
            InvocationSpec {
                owner: 1,
                at: 0.5,
                ..spec(10.0, 20.0)
            },
            &[plan(1)],
        )
        .unwrap();
    assert_eq!(s.active_slots(1), Some(10.0));
    assert_eq!(s.active_slots(0), Some(0.0));
    assert_eq!(s.status(consumer).unwrap().pending, 10.0);
}

#[test]
fn service_retries_keep_one_permit_and_each_new_client_invocation_needs_its_own() {
    let mut s = state(20.0);
    let p = plan(0);
    let h = s.admit(spec(10.0, 10.0), &[p]).unwrap();
    let b = s.branch(h, 0).unwrap();
    ready(&mut s, b, span(0.0, 10.0), 0.1, p, 1);
    s.response_delivered(
        b,
        span(0.0, 10.0),
        0.2,
        Response::RetryableFailure,
        receipt(2, 1),
    )
    .unwrap();
    let retried = s.retry(b, 0.3, p).unwrap();
    assert_ne!(retried, b);
    assert_eq!(s.active_slots(0), Some(10.0));
    assert_eq!(
        s.service_completed(b, span(0.0, 10.0), 0.3, receipt(1, 2)),
        Err(CallerError::StaleHandle)
    );
    let client = s
        .admit(
            InvocationSpec {
                at: 0.3,
                ..spec(10.0, 10.0)
            },
            &[plan(1)],
        )
        .unwrap();
    assert_eq!(s.active_slots(0), Some(20.0));
    ready(&mut s, retried, span(0.0, 10.0), 0.4, p, 2);
    s.response_delivered(
        retried,
        span(0.0, 10.0),
        0.5,
        Response::Success,
        receipt(2, 2),
    )
    .unwrap();
    assert_eq!(s.active_slots(0), Some(10.0));
    assert_eq!(s.status(client).unwrap().pending, 10.0);
    assert_eq!(s.branch_progress(retried).unwrap().attempt, 2);
}

#[test]
fn receipt_duplicates_are_noops_and_changed_or_older_reuse_is_rejected() {
    let mut s = state(10.0);
    let h = s.admit(spec(10.0, 10.0), &[plan(0)]).unwrap();
    let b = s.branch(h, 0).unwrap();
    let r = receipt(0, 1);
    assert_eq!(
        s.request_delivered(b, span(0.0, 4.0), 0.1, r)
            .unwrap()
            .observed,
        4.0
    );
    assert!(
        s.request_delivered(b, span(0.0, 4.0), 0.1, r)
            .unwrap()
            .duplicate
    );
    assert_eq!(
        s.request_delivered(b, span(0.0, 5.0), 0.1, r),
        Err(CallerError::ReceiptReuse)
    );
    assert_eq!(
        s.service_completed(b, span(0.0, 4.0), 0.1, r),
        Err(CallerError::WrongResource)
    );
    s.request_delivered(b, span(4.0, 10.0), 0.1, receipt(0, 2))
        .unwrap();
    assert_eq!(
        s.request_delivered(b, span(0.0, 4.0), 0.1, r),
        Err(CallerError::StaleReceipt)
    );
    assert_eq!(s.branch_progress(b).unwrap().request_prefix, 10.0);
}

#[test]
fn exact_split_preserves_outcomes_source_intervals_and_each_physical_prefix() {
    let mut s = state(10.0);
    let h = s.admit(spec(10.0, 10.0), &[plan(0), plan(1)]).unwrap();
    let a = s.branch(h, 0).unwrap();
    let b = s.branch(h, 1).unwrap();
    ready(&mut s, a, span(0.0, 10.0), 0.1, plan(0), 1);
    ready(&mut s, b, span(0.0, 10.0), 0.1, plan(1), 1);
    s.response_delivered(a, span(0.0, 6.0), 0.2, Response::Success, receipt(2, 1))
        .unwrap();
    let split = s.split(h, 4.0).unwrap();
    assert_eq!(split.left_span, span(0.0, 4.0));
    assert_eq!(split.right_span, span(4.0, 10.0));
    let pairs: Vec<_> = s.split_branches(split).unwrap().collect();
    assert_eq!(pairs[0].left_span, span(0.0, 4.0));
    assert_eq!(pairs[0].right_span, span(4.0, 10.0));
    assert_eq!(
        s.branch_progress(pairs[0].left).unwrap().service_prefix,
        4.0
    );
    assert_eq!(
        s.branch_progress(pairs[0].right).unwrap().service_prefix,
        10.0
    );
    assert_eq!(s.active_slots(0), Some(10.0));
    s.response_delivered(
        pairs[1].left,
        span(0.0, 4.0),
        0.3,
        Response::Success,
        receipt(5, 1),
    )
    .unwrap();
    s.response_delivered(
        pairs[1].right,
        span(4.0, 6.0),
        0.4,
        Response::Success,
        receipt(5, 2),
    )
    .unwrap();
    assert_eq!(s.active_slots(0), Some(4.0));
    s.response_delivered(
        pairs[0].right,
        span(6.0, 10.0),
        0.5,
        Response::Failure,
        receipt(2, 2),
    )
    .unwrap();
    s.response_delivered(
        pairs[1].right,
        span(6.0, 10.0),
        0.6,
        Response::Success,
        receipt(5, 3),
    )
    .unwrap();
    assert_eq!(s.status(split.left).unwrap().succeeded, 4.0);
    assert_eq!(
        (
            s.status(split.right).unwrap().succeeded,
            s.status(split.right).unwrap().failed
        ),
        (2.0, 4.0)
    );
    conserved(s.status(split.left).unwrap());
    conserved(s.status(split.right).unwrap());
}

#[test]
fn partial_retry_requires_a_split_and_cannot_delay_or_retry_an_unrelated_suffix() {
    let mut s = state(10.0);
    let p = plan(0);
    let h = s.admit(spec(10.0, 10.0), &[p]).unwrap();
    let b = s.branch(h, 0).unwrap();
    ready(&mut s, b, span(0.0, 10.0), 0.1, p, 1);
    assert_eq!(
        s.response_delivered(
            b,
            span(0.0, 4.0),
            0.2,
            Response::RetryableFailure,
            receipt(2, 1)
        ),
        Err(CallerError::NeedsSplit)
    );
    let split = s.split(h, 4.0).unwrap();
    let left = s.branch(split.left, 0).unwrap();
    let right = s.branch(split.right, 0).unwrap();
    s.response_delivered(
        left,
        span(0.0, 4.0),
        0.2,
        Response::RetryableFailure,
        receipt(2, 1),
    )
    .unwrap();
    let retry = s.retry(left, 0.3, p).unwrap();
    s.response_delivered(
        right,
        span(4.0, 10.0),
        0.3,
        Response::Success,
        receipt(2, 2),
    )
    .unwrap();
    assert_eq!(s.active_slots(0), Some(4.0));
    ready(&mut s, retry, span(0.0, 4.0), 0.4, p, 2);
    s.response_delivered(retry, span(0.0, 4.0), 0.5, Response::Success, receipt(2, 3))
        .unwrap();
    assert_eq!(s.active_slots(0), Some(0.0));
}

#[test]
fn merges_require_identical_unstarted_phases_and_never_average_times() {
    let mut s = state(10.0);
    let a = s.admit(spec(4.0, 10.0), &[plan(0)]).unwrap();
    let b = s
        .admit(
            InvocationSpec {
                span: span(4.0, 10.0),
                ..spec(6.0, 10.0)
            },
            &[plan(0)],
        )
        .unwrap();
    assert_eq!(s.merge_unstarted(a, b).unwrap(), a);
    assert_eq!(s.active_slots(0), Some(10.0));
    assert_eq!(s.status(a).unwrap().accepted, 10.0);
    assert_eq!(s.status(b), Err(CallerError::StaleHandle));
    let split = s.split(a, 4.0).unwrap();
    let branch = s.branch(split.left, 0).unwrap();
    s.request_delivered(branch, span(0.0, 1.0), 0.1, receipt(0, 1))
        .unwrap();
    assert_eq!(
        s.merge_unstarted(split.left, split.right),
        Err(CallerError::NotMergeable)
    );
    assert_eq!(s.active_slots(0), Some(10.0));
}

#[test]
fn pool_refusal_is_atomic_and_reports_use_peak_and_all_owned_storage() {
    let cap = CallerCapacity {
        invocations: 2,
        branches: 2,
        response_segments: 1,
        resources: 6,
    };
    let mut s = CallerState::new(cap, &[10.0]).unwrap();
    let h = s.admit(spec(10.0, 10.0), &[plan(0), plan(1)]).unwrap();
    let a = s.branch(h, 0).unwrap();
    let b = s.branch(h, 1).unwrap();
    let before = s.usage();
    assert_eq!(s.split(h, 4.0), Err(CallerError::Capacity));
    assert_eq!(s.usage(), before);
    ready(&mut s, a, span(0.0, 10.0), 0.1, plan(0), 1);
    ready(&mut s, b, span(0.0, 10.0), 0.1, plan(1), 1);
    s.response_delivered(a, span(0.0, 5.0), 0.2, Response::Success, receipt(2, 1))
        .unwrap();
    assert_eq!(
        s.response_delivered(a, span(5.0, 10.0), 0.3, Response::Success, receipt(2, 2)),
        Err(CallerError::Capacity)
    );
    assert_eq!(s.branch_progress(a).unwrap().response_prefix, 5.0);
    assert_eq!(s.usage().response_segments.peak, 1);
    assert!(
        s.memory_bytes()
            >= s.usage().branches.bytes
                + s.usage().invocations.bytes
                + s.usage().response_segments.bytes
    );
    conserved(s.status(h).unwrap());
}

#[test]
fn checkpoint_keeps_deadlines_receipts_and_slot_debt_when_capacity_is_lowered() {
    let mut s = state(10.0);
    let h = s.admit(spec(10.0, 1.0), &[plan(0)]).unwrap();
    let b = s.branch(h, 0).unwrap();
    ready(&mut s, b, span(0.0, 10.0), 0.1, plan(0), 1);
    let mut copy = s.clone();
    assert_eq!(copy.memory_bytes(), s.memory_bytes());
    copy.set_slot_limit(0, 2.0).unwrap();
    assert_eq!(copy.active_slots(0), Some(10.0));
    assert_eq!(
        copy.admit(
            InvocationSpec {
                at: 0.1,
                ..spec(1.0, 1.0)
            },
            &[plan(0)]
        ),
        Err(CallerError::CallerFull)
    );
    for current in [&mut s, &mut copy] {
        current
            .response_delivered(b, span(0.0, 4.0), 0.5, Response::Success, receipt(2, 1))
            .unwrap();
        current
            .close_timestamp(1.0, |e| assert_eq!(e.span, span(4.0, 10.0)))
            .unwrap();
    }
    assert_eq!(copy.status(h).unwrap(), s.status(h).unwrap());
    conserved(copy.status(h).unwrap());
}

#[test]
fn zero_pool_graphs_allocate_no_pool_and_all_numeric_bounds_are_checked() {
    let s = CallerState::new(CallerCapacity::default(), &[]).unwrap();
    assert_eq!(s.usage().invocations.bytes, 0);
    assert_eq!(s.usage().branches.bytes, 0);
    assert_eq!(s.usage().response_segments.bytes, 0);
    for number in [f64::NAN, f64::INFINITY, -1.0] {
        assert!(CallerState::new(capacity(), &[number]).is_err());
    }
    for bad in [
        InvocationSpec {
            deadline: f64::NAN,
            ..spec(1.0, 1.0)
        },
        InvocationSpec {
            class: 4,
            ..spec(1.0, 1.0)
        },
        InvocationSpec {
            span: span(2.0, 1.0),
            ..spec(1.0, 1.0)
        },
    ] {
        let mut s = state(10.0);
        assert!(s.admit(bad, &[plan(0)]).is_err());
        assert_eq!(s.active_slots(0), Some(0.0));
    }
}

#[test]
fn admission_callbacks_joins_splits_and_reuse_allocate_zero_after_construction() {
    let mut s = state(2.0);
    let p = plan(0);
    let mut serial = 0;
    ALLOCS.with(|count| count.set(0));
    TRACK.with(|track| track.set(true));
    for tick in 0..1000 {
        let at = tick as f64;
        let h = s
            .admit(
                InvocationSpec {
                    at,
                    ..spec(2.0, at + 0.9)
                },
                &[p],
            )
            .unwrap();
        let split = s.split(h, 1.0).unwrap();
        s.merge_unstarted(split.left, split.right).unwrap();
        let b = s.branch(h, 0).unwrap();
        serial += 1;
        ready(&mut s, b, span(0.0, 2.0), at + 0.1, p, serial);
        s.response_delivered(
            b,
            span(0.0, 2.0),
            at + 0.2,
            Response::Success,
            receipt(2, serial),
        )
        .unwrap();
        s.close_timestamp(at + 0.9, |_| panic!("completed call timed out"))
            .unwrap();
        s.retire(h).unwrap();
    }
    TRACK.with(|track| track.set(false));
    assert_eq!(ALLOCS.with(Cell::get), 0);
    assert_eq!(s.active_slots(0), Some(0.0));
    assert_eq!(s.usage().invocations.used, 0);
    assert_eq!(s.usage().branches.used, 0);
    assert_eq!(s.usage().response_segments.used, 0);
}

#[test]
fn heap_removal_recovery_and_stale_generations_preserve_all_due_ranges() {
    let mut s = state(100.0);
    let mut calls = Vec::new();
    for (i, deadline) in [4.0, 1.0, 3.0, 2.0].into_iter().enumerate() {
        let h = s.admit(spec(10.0, deadline), &[plan(i as u16)]).unwrap();
        calls.push(h);
    }
    let b = s.branch(calls[2], 0).unwrap();
    ready(&mut s, b, span(0.0, 10.0), 0.5, plan(2), 1);
    s.response_delivered(b, span(0.0, 10.0), 0.5, Response::Success, receipt(8, 1))
        .unwrap();
    s.retire(calls[2]).unwrap();
    let mut expired = Vec::new();
    s.close_timestamp(4.0, |t| expired.push(t)).unwrap();
    assert_eq!(
        expired.iter().map(|t| t.at).collect::<Vec<_>>(),
        vec![1.0, 2.0, 4.0]
    );
    assert_eq!(expired.iter().map(|t| t.span.count()).sum::<f64>(), 30.0);
    assert_eq!(s.active_slots(0), Some(0.0));
    assert_eq!(s.usage().heap_used, 0);
    let reused = s
        .admit(
            InvocationSpec {
                at: 4.1,
                ..spec(1.0, 5.0)
            },
            &[plan(2)],
        )
        .unwrap();
    assert_ne!(reused, calls[2]);
    assert_eq!(s.branch(calls[2], 0), Err(CallerError::StaleHandle));
    assert_eq!(
        s.service_completed(b, span(0.0, 1.0), 4.1, receipt(7, 2)),
        Err(CallerError::StaleHandle)
    );
}

#[test]
fn a_limited_retry_finishes_as_failure_and_network_errors_need_no_fake_service_work() {
    let mut s = state(10.0);
    let mut p = plan(0);
    p.max_attempts = 2;
    let h = s.admit(spec(10.0, 10.0), &[p]).unwrap();
    let b = s.branch(h, 0).unwrap();
    s.response_delivered(
        b,
        span(0.0, 10.0),
        0.1,
        Response::RetryableFailure,
        receipt(2, 1),
    )
    .unwrap();
    let b = s.retry(b, 0.2, p).unwrap();
    let result = s
        .response_delivered(
            b,
            span(0.0, 10.0),
            0.3,
            Response::RetryableFailure,
            receipt(2, 2),
        )
        .unwrap();
    assert_eq!(result.failed, 10.0);
    assert_eq!(s.branch_progress(b).unwrap().service_prefix, 0.0);
    assert_eq!(s.active_slots(0), Some(0.0));
    conserved(s.status(h).unwrap());
}

#[test]
fn split_capacity_counts_crossing_segments_before_any_mutation() {
    let mut s = CallerState::new(
        CallerCapacity {
            invocations: 2,
            branches: 4,
            response_segments: 1,
            resources: 6,
        },
        &[10.0],
    )
    .unwrap();
    let h = s.admit(spec(10.0, 10.0), &[plan(0), plan(1)]).unwrap();
    let a = s.branch(h, 0).unwrap();
    ready(&mut s, a, span(0.0, 10.0), 0.1, plan(0), 1);
    s.response_delivered(a, span(0.0, 10.0), 0.2, Response::Success, receipt(2, 1))
        .unwrap();
    let usage = s.usage();
    let progress = s.branch_progress(a).unwrap();
    assert_eq!(s.split(h, 5.0), Err(CallerError::Capacity));
    assert_eq!(s.usage(), usage);
    assert_eq!(s.branch_progress(a).unwrap(), progress);
}

#[test]
fn decimal_time_edges_allow_only_ulp_scale_differences_before_the_watermark() {
    let mut s = state(10.0);
    let h = s.admit(spec(10.0, 0.3), &[plan(0)]).unwrap();
    let b = s.branch(h, 0).unwrap();
    s.request_delivered(b, span(0.0, 10.0), 0.1 + 0.2, receipt(0, 1))
        .unwrap();
    s.service_completed(b, span(0.0, 10.0), 0.3, receipt(1, 1))
        .unwrap();
    s.response_delivered(b, span(0.0, 10.0), 0.3, Response::Success, receipt(2, 1))
        .unwrap();
    s.close_timestamp(0.3, |_| panic!("equal decimal timestamp expired"))
        .unwrap();
    assert_eq!(s.status(h).unwrap().succeeded, 10.0);
    assert_eq!(
        s.admit(
            InvocationSpec {
                at: 0.3 - 1e-8,
                ..spec(1.0, 1.0)
            },
            &[plan(0)]
        ),
        Err(CallerError::ClosedTimestamp)
    );
}

#[test]
fn maximum_pool_sizes_and_sparse_graph_allocation_are_reported() {
    let maximum = CallerState::new(
        CallerCapacity {
            invocations: 32768,
            branches: 65536,
            response_segments: 131072,
            resources: 3500,
        },
        &[1.0; 500],
    )
    .unwrap();
    let small = CallerState::new(
        CallerCapacity {
            invocations: 64,
            branches: 128,
            response_segments: 256,
            resources: 6,
        },
        &[32.0],
    )
    .unwrap();
    let async_only = CallerState::new(CallerCapacity::default(), &[]).unwrap();
    println!(
        "maximum bytes={}, small bytes={}, async bytes={}, invocation slot={}, branch slot={}, response slot={}",
        maximum.memory_bytes(),
        small.memory_bytes(),
        async_only.memory_bytes(),
        maximum.usage().invocations.bytes / 32768,
        maximum.usage().branches.bytes / 65536,
        maximum.usage().response_segments.bytes / 131072
    );
    assert!(small.memory_bytes() < 100_000);
    assert!(
        maximum.memory_bytes() < 32 * 1024 * 1024,
        "isolated state bound only; not the engine's 64 MiB gate"
    );
    assert!(async_only.memory_bytes() < 1024);
}

#[test]
fn many_interleaved_fanout_prefixes_match_an_exact_per_request_oracle() {
    for initial_seed in 1..65_u64 {
        let mut s = state(10.0);
        let plans = [plan(0), plan(1), plan(2), plan(3)];
        let h = s.admit(spec(10.0, 100.0), &plans).unwrap();
        let branches = std::array::from_fn::<_, 4, _>(|i| s.branch(h, i).unwrap());
        for i in 0..4 {
            ready(&mut s, branches[i], span(0.0, 10.0), 0.0, plans[i], 1);
        }
        let mut positions = [0_usize; 4];
        let mut outcomes = [[true; 40]; 4];
        let mut serial = [0_u64; 4];
        let mut seed = initial_seed;
        let mut tick = 0;
        while positions.iter().any(|n| *n < 40) {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
            let branch = (seed >> 32) as usize % 4;
            if positions[branch] == 40 {
                continue;
            }
            let from = positions[branch];
            let to = (from + 1 + ((seed >> 16) as usize % 7)).min(40);
            let success = seed & 8 == 0;
            outcomes[branch][from..to].fill(success);
            positions[branch] = to;
            serial[branch] += 1;
            tick += 1;
            s.response_delivered(
                branches[branch],
                span(from as f64 / 4.0, to as f64 / 4.0),
                tick as f64 / 100.0,
                if success {
                    Response::Success
                } else {
                    Response::Failure
                },
                receipt(plans[branch].response_resource, serial[branch]),
            )
            .unwrap();
            let joined = *positions.iter().min().unwrap();
            let ok = (0..joined)
                .filter(|j| outcomes.iter().all(|row| row[*j]))
                .count();
            let status = s.status(h).unwrap();
            assert_eq!(status.succeeded, ok as f64 / 4.0);
            assert_eq!(status.failed, (joined - ok) as f64 / 4.0);
            assert_eq!(status.pending, (40 - joined) as f64 / 4.0);
            assert_eq!(s.active_slots(0), Some(status.pending));
            conserved(status);
        }
        assert_eq!(s.usage().response_segments.used, 0);
    }
}

#[test]
fn maximum_required_fanout_uses_only_its_reserved_records_and_no_tick_allocation() {
    let cap = CallerCapacity {
        invocations: 1,
        branches: 1500,
        response_segments: 1500,
        resources: 3500,
    };
    let mut s = CallerState::new(cap, &[1.0]).unwrap();
    let plans: Vec<_> = (0..1500_u16)
        .map(|i| BranchPlan {
            target: i % 500,
            request_resource: 2 * i,
            response_resource: 2 * i + 1,
            service_resource: 3000 + i % 500,
            ..plan(0)
        })
        .collect();
    let h = s.admit(spec(1.0, 2.0), &plans).unwrap();
    let branches: Vec<_> = (0..1500).map(|i| s.branch(h, i).unwrap()).collect();
    let mut receipts = [0_u64; 3500];
    ALLOCS.with(|count| count.set(0));
    TRACK.with(|track| track.set(true));
    for i in 0..1500 {
        let p = plans[i];
        receipts[p.request_resource as usize] += 1;
        s.request_delivered(
            branches[i],
            span(0.0, 1.0),
            0.1,
            receipt(p.request_resource, receipts[p.request_resource as usize]),
        )
        .unwrap();
        receipts[p.service_resource as usize] += 1;
        s.service_completed(
            branches[i],
            span(0.0, 1.0),
            0.1,
            receipt(p.service_resource, receipts[p.service_resource as usize]),
        )
        .unwrap();
    }
    for i in 0..1500 {
        receipts[plans[i].response_resource as usize] += 1;
        s.response_delivered(
            branches[i],
            span(0.0, 1.0),
            1.0,
            Response::Success,
            receipt(
                plans[i].response_resource,
                receipts[plans[i].response_resource as usize],
            ),
        )
        .unwrap();
    }
    TRACK.with(|track| track.set(false));
    assert_eq!(ALLOCS.with(Cell::get), 0);
    assert_eq!(s.status(h).unwrap().succeeded, 1.0);
    assert_eq!(s.usage().response_segments.used, 0);
    assert_eq!(s.usage().response_segments.peak, 1500);
}

#[test]
fn a_sub_slot_count_cannot_disappear_beside_a_large_active_count() {
    let mut s = state(9_007_199_254_740_991.0);
    s.admit(spec(9_007_199_254_740_989.0, 10.0), &[plan(0)])
        .unwrap();
    let before = s.active_slots(0);
    assert_eq!(
        s.admit(spec(0.25, 10.0), &[plan(0)]),
        Err(CallerError::InvalidInput)
    );
    assert_eq!(s.active_slots(0), before);
    assert_eq!(s.usage().invocations.used, 1);
}
