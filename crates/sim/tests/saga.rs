use cogore_sim::saga::{ActionKind, Claim, Policy, SagaState};

fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-7, "{a} != {b}");
}
fn state(steps: usize, durable: bool, idempotency: bool) -> SagaState {
    SagaState::new(
        &vec![true; steps],
        Policy {
            durable,
            compensate: true,
            idempotency,
        },
    )
    .unwrap()
}
fn start(state: &mut SagaState, step: usize, kind: ActionKind, now: f64) -> Claim {
    let action = state
        .ready()
        .find(|action| action.step == step && action.kind == kind)
        .unwrap();
    state
        .start(action.batch, action.count, now)
        .unwrap()
        .unwrap()
}
fn success(state: &mut SagaState, step: usize, kind: ActionKind, now: f64) {
    let claim = start(state, step, kind, now);
    state.finish(claim, now, 1.0, 1.0, false).unwrap();
}

#[test]
fn physical_capacity_and_partial_success_preserve_task_counts() {
    let mut s = state(2, true, true);
    s.admit(10.0, 0.0).unwrap();
    let batch = s.ready().next().unwrap();
    let claim = s.start(batch.batch, 4.0, 0.0).unwrap().unwrap();
    near(claim.action().count, 4.0);
    near(s.pending(), 10.0);
    near(s.completed(), 0.0);
    let effect = s.finish(claim, 1.0, 0.5, 1.0, false).unwrap();
    near(effect.forward_effects, 2.0);
    near(s.pending(), 10.0);
    near(
        s.finish(claim, 1.0, 1.0, 1.0, false)
            .unwrap()
            .forward_effects,
        0.0,
    );
    success(&mut s, 1, ActionKind::Forward, 2.0);
    near(s.completed(), 2.0);
    near(s.pending(), 8.0);
    near(s.admitted(), 10.0);
    near(s.completion_time(), 2.0);
}

#[test]
fn lost_ack_and_crash_need_effect_idempotency_even_with_a_durable_journal() {
    for idempotency in [false, true] {
        let mut s = state(2, true, idempotency);
        s.admit(10.0, 0.0).unwrap();
        let claim = start(&mut s, 0, ActionKind::Forward, 0.0);
        s.finish(claim, 1.0, 1.0, 0.0, false).unwrap();
        near(s.pending(), 10.0);
        s.controller_failure(2.0).unwrap();
        success(&mut s, 0, ActionKind::Forward, 3.0);
        success(&mut s, 1, ActionKind::Forward, 4.0);
        near(s.completed(), 10.0);
        near(s.duplicates(), if idempotency { 0.0 } else { 10.0 });
        near(
            s.totals().forward_effects,
            if idempotency { 20.0 } else { 30.0 },
        );
    }
}

#[test]
fn acknowledged_progress_survives_only_a_durable_controller_restart() {
    for durable in [false, true] {
        let mut s = state(2, durable, false);
        s.admit(3.0, 0.0).unwrap();
        success(&mut s, 0, ActionKind::Forward, 1.0);
        s.controller_failure(2.0).unwrap();
        assert_eq!(s.ready().next().unwrap().step, usize::from(durable));
        if !durable {
            success(&mut s, 0, ActionKind::Forward, 3.0);
        }
        success(&mut s, 1, ActionKind::Forward, 4.0);
        near(s.completed(), 3.0);
        near(s.duplicates(), if durable { 0.0 } else { 3.0 });
    }
}

#[test]
fn compensation_runs_in_reverse_order_and_needs_real_result_work() {
    let mut s = state(3, true, true);
    s.admit(7.0, 0.0).unwrap();
    success(&mut s, 0, ActionKind::Forward, 1.0);
    success(&mut s, 1, ActionKind::Forward, 2.0);
    let fail = start(&mut s, 2, ActionKind::Forward, 3.0);
    s.finish(fail, 3.0, 0.0, 0.0, true).unwrap();
    let refund = start(&mut s, 1, ActionKind::Compensate, 4.0);
    assert!(s.ready().next().is_none());
    near(s.compensated(), 0.0);
    s.finish(refund, 6.0, 1.0, 1.0, false).unwrap();
    success(&mut s, 0, ActionKind::Compensate, 8.0);
    near(s.compensated(), 7.0);
    near(s.completed(), 0.0);
    near(s.uncompensated(), 0.0);
    near(s.pending(), 0.0);
    near(s.totals().compensation_effects, 14.0);
    near(s.completion_time(), 8.0);
}

#[test]
fn failed_compensation_stays_pending_or_visibly_uncompensated() {
    let mut s = state(2, true, true);
    s.admit(5.0, 0.0).unwrap();
    success(&mut s, 0, ActionKind::Forward, 1.0);
    let fail = start(&mut s, 1, ActionKind::Forward, 2.0);
    s.finish(fail, 2.0, 0.0, 0.0, true).unwrap();
    let retry = start(&mut s, 0, ActionKind::Compensate, 3.0);
    s.finish(retry, 3.0, 0.0, 0.0, false).unwrap();
    near(s.pending(), 5.0);
    near(s.compensated(), 0.0);
    s.controller_failure(4.0).unwrap();
    let terminal = start(&mut s, 0, ActionKind::Compensate, 5.0);
    s.finish(terminal, 5.0, 0.0, 0.0, true).unwrap();
    near(s.uncompensated(), 5.0);
    near(s.pending(), 0.0);
    near(s.compensated(), 0.0);
}

#[test]
fn absent_or_disabled_compensation_cannot_erase_prior_effects() {
    for policy in [
        Policy {
            durable: true,
            compensate: false,
            idempotency: true,
        },
        Policy {
            durable: true,
            compensate: true,
            idempotency: true,
        },
    ] {
        let mut s = SagaState::new(&[false, true], policy).unwrap();
        s.admit(4.0, 0.0).unwrap();
        success(&mut s, 0, ActionKind::Forward, 1.0);
        let fail = start(&mut s, 1, ActionKind::Forward, 2.0);
        s.finish(fail, 2.0, 0.0, 0.0, true).unwrap();
        near(s.uncompensated(), 4.0);
        near(s.compensated(), 0.0);
    }
}

#[test]
fn mixed_success_and_lost_ack_counts_conserve_each_original_task() {
    for count in 1..=32 {
        let mut s = state(1, true, true);
        let count = count as f64 * 10.0;
        s.admit(count, 0.0).unwrap();
        let claim = start(&mut s, 0, ActionKind::Forward, 1.0);
        s.finish(claim, 2.0, 0.6, 0.5, true).unwrap();
        near(s.completed(), count * 0.3);
        near(s.uncompensated(), count * 0.3);
        near(s.compensated(), count * 0.4);
        near(
            s.completed() + s.uncompensated() + s.compensated() + s.pending(),
            count,
        );
    }
}

#[test]
fn exact_cohort_bound_rejects_admission_and_split_without_losing_work() {
    let mut s = state(1, true, true);
    for i in 0..64 {
        s.admit(2.0, i as f64).unwrap();
    }
    assert!(s.admit(2.0, 64.0).is_err());
    near(s.admitted(), 128.0);
    let first = s.ready().next().unwrap();
    assert!(s.start(first.batch, 1.0, 64.0).is_err());
    near(s.pending(), 128.0);
    let claim = s.start(first.batch, 2.0, 64.0).unwrap().unwrap();
    assert!(s.finish(claim, 65.0, 0.5, 1.0, false).is_err());
    near(s.pending(), 128.0);
    s.finish(claim, 65.0, 1.0, 1.0, false).unwrap();
    near(s.completed(), 2.0);
    near(s.pending(), 126.0);
}

#[test]
fn time_uses_ulp_tolerance_and_rejects_invalid_counts_and_results() {
    assert!(SagaState::new(&[], Policy::default()).is_err());
    assert!(SagaState::new(&[true; 17], Policy::default()).is_err());
    let mut s = state(1, true, true);
    let later = 12.0_f64 * 0.1 + 0.1;
    let rounded = 13.0_f64 * 0.1;
    s.admit(1.0, later).unwrap();
    let claim = start(&mut s, 0, ActionKind::Forward, rounded);
    assert!(s.finish(claim, rounded - 1e-9, 1.0, 1.0, false).is_err());
    assert!(s.finish(claim, rounded, f64::NAN, 1.0, false).is_err());
    assert!(s.finish(claim, rounded, 1.0, 1.01, false).is_err());
    s.finish(claim, rounded, 1.0, 1.0, false).unwrap();
    assert_eq!(s.completion_time(), later);
    for value in [-1.0, f64::NAN, f64::INFINITY, 9_007_199_254_740_992.0] {
        assert!(s.admit(value, 2.0).is_err());
    }
    assert!(s.controller_failure(f64::INFINITY).is_err());
}
