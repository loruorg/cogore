use cogore_sim::scheduler::{self, SchedulerState};

fn near(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-7, "{a} != {b}");
}

#[test]
fn each_issuer_keeps_its_own_fencing_rule_and_lease_duration() {
    use scheduler::NodeSettings;
    for old_fences in [false, true] {
        let settings = [
            NodeSettings {
                lease_s: 2.0,
                fencing: old_fences,
            },
            NodeSettings {
                lease_s: 5.0,
                fencing: !old_fences,
            },
        ];
        let mut state = SchedulerState::with_nodes(&settings, false).unwrap();
        state.admit(10.0, 0.0).unwrap();
        let old = state.claim(0, 0.0, 10.0).unwrap().unwrap();
        near(state.lease_until(), 2.0);
        state.set_connected(0, false).unwrap();
        let new = state.claim(1, 2.0, 10.0).unwrap().unwrap();
        near(state.lease_until(), 7.0);
        state
            .configure(
                &[
                    NodeSettings {
                        lease_s: 3.0,
                        fencing: !old_fences,
                    },
                    settings[1],
                ],
                false,
            )
            .unwrap();
        let effect = state.complete(old, 3.0).unwrap();
        near(effect.rejected_stale, if old_fences { 10.0 } else { 0.0 });
        near(effect.stale_effects, if old_fences { 0.0 } else { 10.0 });
        let current = state.complete(new, 4.0).unwrap();
        near(current.duplicates, if old_fences { 0.0 } else { 10.0 });
        near(state.pending(), 0.0);
    }
}

#[test]
fn partial_physical_success_leaves_the_exact_remainder_due() {
    let mut state = SchedulerState::new(1, 2.0, true, true).unwrap();
    state.admit(100.0, 0.0).unwrap();
    let claim = state.claim(0, 0.0, 100.0).unwrap().unwrap();
    near(
        state.complete_some(claim, 0.1, 25.0).unwrap().completed,
        25.0,
    );
    near(state.pending(), 75.0);
    near(state.admitted(), 100.0);
    let retry = state.claim(0, 0.1, 100.0).unwrap().unwrap();
    near(retry.from(), 25.0);
    near(retry.count(), 75.0);
    near(state.complete_some(retry, 0.2, 0.0).unwrap().completed, 0.0);
    near(state.pending(), 75.0);
    let retry = state.claim(0, 0.2, 100.0).unwrap().unwrap();
    state.complete(retry, 0.3).unwrap();
    near(state.pending(), 0.0);
}

#[test]
fn due_time_and_physical_batch_capacity_bound_completion() {
    let mut state = SchedulerState::new(3, 10.0, true, true).unwrap();
    state.admit(100.0, 5.0).unwrap();
    assert!(state.claim(0, 0.0, 100.0).unwrap().is_none());
    assert!(state.claim(1, 5.0, 100.0).unwrap().is_none());
    let first = state.claim(0, 5.0, 30.0).unwrap().unwrap();
    assert_eq!(first.node(), 0);
    assert_eq!(first.from(), 0.0);
    assert_eq!(first.to(), 30.0);
    assert_eq!(first.due_at(), 5.0);
    assert!(state.claim(0, 5.0, 100.0).unwrap().is_none());
    near(state.pending(), 100.0);
    let effects = state.complete(first, 6.0).unwrap();
    near(effects.completed, 30.0);
    near(effects.early, 0.0);
    near(state.pending(), 70.0);
    assert_eq!(
        state.complete(first, 6.0).unwrap(),
        scheduler::Effects::default()
    );
    let next = state.claim(0, 6.0, 100.0).unwrap().unwrap();
    near(next.count(), 70.0);
    state.complete(next, 8.0).unwrap();
    near(state.pending(), 0.0);
    near(state.completion_time(), 8.0);
}

#[test]
fn a_failed_leader_keeps_the_lease_until_expiry_and_retains_work() {
    let mut state = SchedulerState::new(3, 2.0, true, true).unwrap();
    state.admit(100.0, 0.0).unwrap();
    let old = state.claim(0, 0.0, 100.0).unwrap().unwrap();
    state.set_live(0, false).unwrap();
    assert!(state.claim(1, 1.9, 100.0).unwrap().is_none());
    near(state.lease_until(), 2.0);
    near(state.pending(), 100.0);
    let new = state.claim(1, 2.0, 100.0).unwrap().unwrap();
    assert!(new.token() > old.token());
    assert_eq!(state.leader(), Some(1));
    state.complete(new, 3.0).unwrap();
    state.set_live(0, true).unwrap();
    let stale = state.complete(old, 3.1).unwrap();
    near(stale.rejected_stale, 100.0);
    near(stale.completed, 0.0);
    near(state.pending(), 0.0);
    near(state.completion_time(), 3.0);
}

#[test]
fn fencing_and_idempotency_protect_different_boundaries() {
    for (fencing, idempotency, rejected, duplicates) in [
        (true, false, 100.0, 0.0),
        (false, true, 0.0, 0.0),
        (false, false, 0.0, 100.0),
    ] {
        let mut state = SchedulerState::new(3, 2.0, fencing, idempotency).unwrap();
        state.admit(100.0, 0.0).unwrap();
        let old = state.claim(0, 0.0, 100.0).unwrap().unwrap();
        state.set_connected(0, false).unwrap();
        let new = state.claim(1, 2.0, 100.0).unwrap().unwrap();
        state.complete(new, 2.5).unwrap();
        let effects = state.complete(old, 3.0).unwrap();
        near(effects.rejected_stale, rejected);
        near(effects.duplicates, duplicates);
        near(effects.completed, 0.0);
        near(state.completion_time(), 2.5);
    }
}

#[test]
fn an_old_leader_can_apply_first_but_cannot_bypass_a_new_fence() {
    for fencing in [false, true] {
        let mut state = SchedulerState::new(2, 1.0, fencing, false).unwrap();
        state.admit(100.0, 0.0).unwrap();
        let old = state.claim(0, 0.0, 100.0).unwrap().unwrap();
        state.set_connected(0, false).unwrap();
        let new = state.claim(1, 1.0, 40.0).unwrap().unwrap();
        let old_effect = state.complete(old, 1.1).unwrap();
        let new_effect = state.complete(new, 1.2).unwrap();
        if fencing {
            near(old_effect.rejected_stale, 100.0);
            near(old_effect.stale_effects, 0.0);
            near(new_effect.completed, 40.0);
            near(new_effect.duplicates, 0.0);
            near(state.pending(), 60.0);
        } else {
            near(old_effect.completed, 100.0);
            near(old_effect.stale_effects, 100.0);
            near(new_effect.duplicates, 40.0);
            near(state.pending(), 0.0);
        }
    }
}

#[test]
fn idempotency_does_not_authorize_a_first_effect_from_an_old_leader() {
    let mut state = SchedulerState::new(2, 1.0, false, true).unwrap();
    state.admit(100.0, 0.0).unwrap();
    let old = state.claim(0, 0.0, 100.0).unwrap().unwrap();
    state.set_connected(0, false).unwrap();
    let new = state.claim(1, 1.0, 100.0).unwrap().unwrap();
    let stale = state.complete(old, 1.1).unwrap();
    near(stale.stale_effects, 100.0);
    near(stale.duplicates, 0.0);
    let repeated = state.complete(new, 1.2).unwrap();
    near(repeated.completed, 0.0);
    near(repeated.duplicates, 0.0);
}

#[test]
fn abandoned_work_retries_and_peak_completion_keeps_outage_delay() {
    let mut state = SchedulerState::new(3, 2.0, true, true).unwrap();
    state.admit(100.0, 0.0).unwrap();
    let failed = state.claim(0, 0.0, 50.0).unwrap().unwrap();
    state.abandon(failed).unwrap();
    near(state.pending(), 100.0);
    for node in 0..3 {
        state.set_live(node, false).unwrap();
    }
    state.advance(10.0).unwrap();
    assert_eq!(state.leader(), None);
    state.set_live(2, true).unwrap();
    let recovered = state.claim(2, 10.0, 100.0).unwrap().unwrap();
    state.complete(recovered, 11.0).unwrap();
    near(state.pending(), 0.0);
    near(state.completion_time(), 11.0);
    state.set_live(0, true).unwrap();
    assert_eq!(
        state.complete(failed, 11.5).unwrap(),
        scheduler::Effects::default()
    );
}

#[test]
fn bounded_due_history_never_moves_a_job_early_or_loses_a_count() {
    let mut state = SchedulerState::new(1, 10.0, true, true).unwrap();
    for at in 0..64 {
        state.admit(10.0, at as f64).unwrap();
    }
    assert!(state.admit(10.0, 64.0).is_err());
    near(state.pending(), 640.0);
    // Equal due times merge exactly, including at the storage bound.
    state.admit(5.0, 63.0).unwrap();
    let mut completed = 0.0;
    for at in 0..64 {
        let claim = state.claim(0, at as f64, 1000.0).unwrap().unwrap();
        near(claim.due_at(), at as f64);
        let effects = state.complete(claim, at as f64).unwrap();
        completed += effects.completed;
        near(effects.early, 0.0);
    }
    near(completed, 645.0);
    near(state.pending(), 0.0);
    state.admit(10.0, 64.0).unwrap();
    near(state.pending(), 10.0);
}

#[test]
fn invalid_values_do_not_accept_jobs_or_change_tokens() {
    for nodes in [0, 501] {
        assert!(SchedulerState::new(nodes, 1.0, true, true).is_err());
    }
    for lease in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        assert!(SchedulerState::new(1, lease, true, true).is_err());
    }
    let mut state = SchedulerState::new(3, 2.0, true, true).unwrap();
    state.admit(10.0, 2.0).unwrap();
    for (count, due) in [
        (-1.0, 3.0),
        (f64::NAN, 3.0),
        (1.0, f64::INFINITY),
        (1.0, 1.0),
        (9_007_199_254_740_991.0, 3.0),
    ] {
        assert!(state.admit(count, due).is_err());
        near(state.pending(), 10.0);
    }
    state.advance(1.0).unwrap();
    let token = state.token();
    for now in [0.0, f64::NAN, f64::INFINITY] {
        assert!(state.advance(now).is_err());
    }
    assert!(state.claim(3, 2.0, 10.0).is_err());
    assert!(state.claim(0, 2.0, f64::NAN).is_err());
    assert!(state.set_live(3, false).is_err());
    assert!(state.set_connected(3, false).is_err());
    assert_eq!(state.token(), token);
    near(state.pending(), 10.0);
}

proptest::proptest! {
    #![proptest_config(proptest::test_runner::Config::with_cases(32))]
    #[test]
    fn batched_physical_completion_conserves_accepted_work(total in 1u32..10_000, capacity in 1u32..500) {
        let mut state = SchedulerState::new(3, 2.0, true, true).unwrap();
        state.admit(total as f64, 1.0).unwrap();
        let mut completed = 0.0;
        let mut now = 1.0;
        while state.pending() > 0.0 {
            let claim = state.claim(0, now, capacity as f64).unwrap().unwrap();
            let effect = state.complete(claim, now + 0.1).unwrap();
            completed += effect.completed;
            near(completed + state.pending(), total as f64);
            now += 0.2;
        }
        near(completed, total as f64);
    }
}
