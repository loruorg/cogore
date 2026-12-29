//! Exact named delivery state. Paths and destination IDs belong to the compiled graph.
use super::{Adapter, Flow, Subscription};
use crate::replay_fields::{option_state, state_fields};

option_state!(Adapter);

state_fields!(Subscription {
    state: [queue],
    fixed: [destination, path]
});
state_fields!(Flow {
    state: [required, subscriptions],
    fixed: [class, broker, broadcast]
});
state_fields!(Adapter {
    state: [flows, dispatch],
    fixed: [classes, part_shares]
});

#[cfg(test)]
mod tests {
    use super::*;
    use crate::queue_state::{Policy, Queue, RangePool, Workload};
    use crate::replay_codec::{CodecError, Identity, StateBuffer, StateView};
    use crate::replay_fields::{self, State};

    struct Root {
        part_queues: Vec<Queue>,
        named: Adapter,
    }
    state_fields!(Root {
        state: [part_queues, named],
        fixed: []
    });

    fn root() -> Root {
        let pool = RangePool::new(3);
        let make = |id: &str| {
            Queue::new_shared(
                Policy {
                    capacity: 10000.,
                    durable: true,
                    delayed: true,
                    max_deliveries: 4,
                    visibility_s: 0.3,
                    heartbeats: false,
                    backoff_s: 0.2,
                    max_backoff_s: 2.,
                    jitter: 0.5,
                    dead_letters: true,
                    idempotency: false,
                },
                Workload {
                    duration_s: 0.7,
                    delay_s: 0.1,
                    poison_ratio: 0.2,
                },
                81,
                id,
                pool.clone(),
            )
            .unwrap()
        };
        Root {
            part_queues: vec![make("broker")],
            named: Adapter {
                flows: vec![Flow {
                    class: 0,
                    broker: 0,
                    broadcast: true,
                    required: 0.,
                    subscriptions: vec![
                        Subscription {
                            destination: "a".into(),
                            path: vec![0],
                            queue: make("a"),
                        },
                        Subscription {
                            destination: "b".into(),
                            path: vec![1],
                            queue: make("b"),
                        },
                    ],
                }],
                dispatch: vec![0.; 2],
                classes: 1,
                part_shares: vec![2., 1., 1.],
            },
        }
    }
    fn save(value: &impl State) -> StateBuffer {
        let mut bytes = StateBuffer::new(1 << 20).unwrap();
        bytes
            .encode(
                Identity {
                    run: [27; 32],
                    board_state: 0,
                    tick: 50,
                },
                |out| value.save(out),
            )
            .unwrap();
        bytes
    }
    fn restore(value: &mut impl State, bytes: &StateBuffer) -> crate::replay_codec::Result<()> {
        replay_fields::restore(
            value,
            StateView::open(bytes.bytes(), &[27; 32], 1 << 20)?.reader(),
        )
    }
    fn advance(value: &mut Root, tick: u32) {
        let now = f64::from(tick) / 10.;
        // Keep this exact-state fixture within the existing delayed-cohort limit.
        // Queue-capacity rejection has its own full-pool tests.
        if tick.is_multiple_of(10) {
            value.part_queues[0].admit(now, 1.25).unwrap();
            Adapter::admit(&mut value.named.flows[0], now, 2.75).unwrap();
        }
        value.part_queues[0]
            .tick(now, 0.1, 9., 4., 0.1, 0.8, 0.2, true)
            .unwrap();
        for (index, subscription) in value.named.flows[0].subscriptions.iter_mut().enumerate() {
            let effects = subscription
                .queue
                .tick(now, 0.1, 12., 8., 0.2, 0.7, 0.3, tick % 9 != 4)
                .unwrap();
            value.named.dispatch[index] = effects.attempts;
        }
    }
    #[test]
    fn named_root_restores_subscriptions_dispatch_and_exact_future_queue_work() {
        let mut source = root();
        let mut target = root();
        for tick in 0..40 {
            advance(&mut source, tick);
        }
        for tick in 0..11 {
            advance(&mut target, tick);
        }
        let bytes = save(&source);
        restore(&mut target, &bytes).unwrap();
        assert_eq!(bytes.bytes(), save(&target).bytes());
        assert_eq!(target.named.flows[0].subscriptions[1].destination, "b");
        assert_eq!(target.named.flows[0].subscriptions[1].path, vec![1]);
        assert_eq!(target.named.part_shares, vec![2., 1., 1.]);
        for tick in 40..120 {
            advance(&mut source, tick);
            advance(&mut target, tick);
            assert_eq!(save(&source).bytes(), save(&target).bytes());
        }
    }
    #[test]
    fn named_partial_root_and_changed_shape_reject_without_mutation() {
        let mut source = root();
        let mut target = root();
        for tick in 0..20 {
            advance(&mut source, tick);
            advance(&mut target, tick);
        }
        let before = save(&target);
        let partial = save(&source.named);
        assert_eq!(
            restore(&mut target.named, &partial),
            Err(CodecError::InvalidValue)
        );
        assert_eq!(before.bytes(), save(&target).bytes());
        source.named.dispatch.push(3.);
        let invalid = save(&source);
        assert!(restore(&mut target, &invalid).is_err());
        assert_eq!(before.bytes(), save(&target).bytes());
    }
}
