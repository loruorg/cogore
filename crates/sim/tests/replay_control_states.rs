#![cfg(feature = "replay-state")]
use cogore_sim::replay_codec;
use cogore_sim::{
    replay_codec::{CodecError, Identity, StateBuffer, StateView},
    replay_fields::{self, State},
    saga::{self, ActionKind, Policy, SagaState},
    scheduler::{self, NodeSettings, SchedulerState},
};
use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
};
#[path = "support/replay_edit.rs"]
mod replay_edit;
use replay_edit::Edit;
struct Measured;
thread_local! { static COUNTING: Cell<bool> = const { Cell::new(false) }; static ALLOCATIONS: Cell<usize> = const { Cell::new(0) }; }
unsafe impl GlobalAlloc for Measured {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if COUNTING.try_with(Cell::get).unwrap_or(false) {
            ALLOCATIONS.with(|value| value.set(value.get() + 1));
        }
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) };
    }
}
#[global_allocator]
static ALLOCATOR: Measured = Measured;
const LIMIT: usize = 1 << 18;
fn identity() -> Identity {
    Identity {
        run: [41; 32],
        board_state: 3,
        tick: 150,
    }
}
fn buffer() -> StateBuffer {
    StateBuffer::new(LIMIT).unwrap()
}
fn save(state: &impl State, out: &mut StateBuffer) {
    out.encode(identity(), |out| state.save(out)).unwrap();
}
fn restore(state: &mut impl State, from: &StateBuffer) -> Result<(), CodecError> {
    replay_fields::restore(
        state,
        StateView::open(from.bytes(), &[41; 32], LIMIT)?.reader(),
    )
}
fn same(a: &impl State, b: &impl State) {
    let mut x = buffer();
    let mut y = buffer();
    save(a, &mut x);
    save(b, &mut y);
    assert_eq!(x.bytes(), y.bytes());
}
fn saga(policy: Policy) -> SagaState {
    SagaState::new(&[true, true, false], policy).unwrap()
}
fn start(state: &mut SagaState, now: f64) -> Option<saga::Claim> {
    let action = state.ready().next()?;
    state.start(action.batch, action.count, now).unwrap()
}

#[test]
fn saga_restore_keeps_policy_partial_effects_claims_and_reverse_compensation() {
    for durable in [false, true] {
        for idempotency in [false, true] {
            let policy = Policy {
                durable,
                compensate: true,
                idempotency,
            };
            let mut source = saga(policy);
            source.admit(10.0, 0.0).unwrap();
            let first = source.ready().next().unwrap();
            let claim = source.start(first.batch, 4.0, 0.0).unwrap().unwrap();
            source.finish(claim, 1.0, 0.5, 0.5, false).unwrap();
            let inflight = start(&mut source, 2.0).unwrap();
            let mut state_bytes = buffer();
            let mut claim_bytes = buffer();
            save(&source, &mut state_bytes);
            save(&inflight, &mut claim_bytes);
            let mut target = saga(Policy::default());
            restore(&mut target, &state_bytes).unwrap();
            let mut restored_claim = claim;
            restore(&mut restored_claim, &claim_bytes).unwrap();
            same(&inflight, &restored_claim);
            same(&source, &target);
            source.finish(inflight, 3.0, 1.0, 0.0, false).unwrap();
            target.finish(restored_claim, 3.0, 1.0, 0.0, false).unwrap();
            source.controller_failure(4.0).unwrap();
            target.controller_failure(4.0).unwrap();
            same(&source, &target);
            let mut compensated = false;
            for tick in 5..50 {
                let now = f64::from(tick);
                match (start(&mut source, now), start(&mut target, now)) {
                    (Some(a), Some(b)) => {
                        same(&a, &b);
                        let terminal =
                            a.action().kind == ActionKind::Forward && a.action().step == 2;
                        compensated |= a.action().kind == ActionKind::Compensate;
                        let success = if terminal { 0.0 } else { 1.0 };
                        let a_effect = source.finish(a, now, success, success, terminal).unwrap();
                        let b_effect = target.finish(b, now, success, success, terminal).unwrap();
                        same(&a_effect, &b_effect);
                        // Repeated callbacks must remain no-ops after restore.
                        same(
                            &source.finish(a, now, 1.0, 1.0, false).unwrap(),
                            &target.finish(b, now, 1.0, 1.0, false).unwrap(),
                        );
                    }
                    (None, None) => break,
                    _ => panic!("restored saga has different ready work"),
                }
                same(&source, &target);
            }
            assert!(compensated);
            assert_eq!(source.pending(), 0.0);
            assert!(source.compensated() > 0.0);
            same(&source, &target);
        }
    }
}

fn scheduled(fenced: bool) -> (SchedulerState, scheduler::Claim, scheduler::Claim) {
    let settings = [
        NodeSettings {
            lease_s: 2.0,
            fencing: fenced,
        },
        NodeSettings {
            lease_s: 3.0,
            fencing: !fenced,
        },
        NodeSettings {
            lease_s: 4.0,
            fencing: true,
        },
    ];
    let mut state = SchedulerState::with_nodes(&settings, false).unwrap();
    for tick in 0..64 {
        state.admit(2.5, f64::from(tick)).unwrap();
    }
    let old = state.claim(0, 0.0, 2.5).unwrap().unwrap();
    state.set_connected(0, false).unwrap();
    let new = state.claim(1, 2.0, 2.5).unwrap().unwrap();
    let mut changed = settings;
    changed[0].fencing = !fenced;
    state.configure(&changed, true).unwrap();
    (state, old, new)
}

#[test]
fn scheduler_restore_keeps_issued_fencing_tokens_settings_and_all_due_ranges() {
    for fenced in [false, true] {
        let (mut source, old, new) = scheduled(fenced);
        let mut stored = buffer();
        save(&source, &mut stored);
        let mut target = SchedulerState::new(3, 90.0, false, false).unwrap();
        restore(&mut target, &stored).unwrap();
        same(&source, &target);
        let mut claim_bytes = buffer();
        save(&old, &mut claim_bytes);
        let mut restored_old = new;
        restore(&mut restored_old, &claim_bytes).unwrap();
        assert_eq!(old, restored_old);
        let a = source.complete(old, 3.0).unwrap();
        let b = target.complete(restored_old, 3.0).unwrap();
        same(&a, &b);
        assert_eq!(a.rejected_stale, if fenced { 2.5 } else { 0.0 });
        assert_eq!(a.stale_effects, if fenced { 0.0 } else { 2.5 });
        same(
            &source.complete(new, 4.0).unwrap(),
            &target.complete(new, 4.0).unwrap(),
        );
        for tick in 5..400 {
            let now = f64::from(tick);
            if tick == 10 {
                source.set_live(1, false).unwrap();
                target.set_live(1, false).unwrap();
            }
            if tick == 20 {
                source.set_live(1, true).unwrap();
                target.set_live(1, true).unwrap();
            }
            source.advance(now).unwrap();
            target.advance(now).unwrap();
            assert_eq!(source.leader(), target.leader());
            if let Some(leader) = source.leader() {
                let a = source.claim(leader, now, 1.25).unwrap();
                let b = target.claim(leader, now, 1.25).unwrap();
                assert_eq!(a, b);
                if let (Some(a), Some(b)) = (a, b) {
                    let delivered = if tick % 7 == 0 { 0.625 } else { a.count() };
                    same(
                        &source.complete_some(a, now, delivered).unwrap(),
                        &target.complete_some(b, now, delivered).unwrap(),
                    );
                }
            }
            same(&source, &target);
        }
        assert_eq!(source.pending(), 0.0);
        assert_eq!(source.admitted(), 160.0);
    }
}

fn rejected(target: &mut impl State, payload: &[u8]) {
    let mut before = buffer();
    save(target, &mut before);
    let mut bad = buffer();
    bad.encode(identity(), |out| out.raw(payload)).unwrap();
    assert!(restore(target, &bad).is_err());
    let mut after = buffer();
    save(target, &mut after);
    assert_eq!(before.bytes(), after.bytes());
}
#[test]
fn invalid_saga_enum_step_serial_length_and_late_time_reject_atomically() {
    let mut state = saga(Policy::default());
    state.admit(10.0, 0.0).unwrap();
    start(&mut state, 0.0).unwrap();
    let mut bytes = buffer();
    save(&state, &mut bytes);
    let original = bytes.bytes()[88..].to_vec();
    for length in [0, 3, 15, original.len() - 1] {
        rejected(&mut state, &original[..length]);
    }
    let mut edit = Edit::new(bytes.bytes());
    for _ in 0..3 {
        edit.value::<bool>();
    }
    let cohorts = edit.value::<u32>().1;
    edit.value::<u64>(); // cohort ID
    edit.floats(2); // count, born
    let step = edit.value::<u32>().1;
    let kind = edit.value::<u8>().1;
    for payload in [
        edit.replace(cohorts, 65u32),
        edit.replace(step, 16u32),
        edit.replace(kind, 3u8),
        edit.replace_tail(state.completion_time(), f64::NAN),
    ] {
        rejected(&mut state, &payload);
    }
}
#[test]
fn invalid_scheduler_owner_lease_lengths_and_late_time_reject_atomically() {
    let (mut state, _, _) = scheduled(true);
    let mut bytes = buffer();
    save(&state, &mut bytes);
    let original = bytes.bytes()[88..].to_vec();
    for length in [0, 4, 40, original.len() - 1] {
        rejected(&mut state, &original[..length]);
    }
    let mut edit = Edit::new(bytes.bytes());
    let nodes = edit.value::<u32>().1;
    edit.value::<bool>(); // live
    edit.value::<bool>(); // connected
    assert!(edit.value::<bool>().0); // claim present
    let owner = edit.value::<u32>().1;
    edit.value::<u64>(); // token
    edit.value::<u64>(); // serial
    edit.floats(3); // from, to, due_at
    edit.value::<bool>(); // issued fencing bit
    let lease = edit.value::<f64>().1;
    for payload in [
        edit.replace(nodes, 4u32),
        edit.replace(owner, 1u32),
        edit.replace(lease, 0.0f64),
        edit.replace_tail(state.completion_time(), f64::INFINITY),
    ] {
        rejected(&mut state, &payload);
    }
}

#[test]
fn policy_claim_restore_and_next_results_allocate_no_memory() {
    let mut source_saga = saga(Policy {
        durable: true,
        compensate: true,
        idempotency: true,
    });
    source_saga.admit(10.0, 0.0).unwrap();
    let claim = start(&mut source_saga, 0.0).unwrap();
    let (source_scheduler, old, _) = scheduled(true);
    let mut target_saga = saga(Policy::default());
    let mut target_scheduler = SchedulerState::new(3, 1.0, false, false).unwrap();
    let mut a = buffer();
    let mut b = buffer();
    ALLOCATIONS.with(|value| value.set(0));
    COUNTING.with(|value| value.set(true));
    save(&source_saga, &mut a);
    save(&source_scheduler, &mut b);
    restore(&mut target_saga, &a).unwrap();
    restore(&mut target_scheduler, &b).unwrap();
    target_saga.finish(claim, 1.0, 0.5, 0.5, false).unwrap();
    target_scheduler.complete(old, 3.0).unwrap();
    COUNTING.with(|value| value.set(false));
    assert_eq!(ALLOCATIONS.with(Cell::get), 0);
}
