//! Exact derived-store queues and counters. Compiled dataset paths stay fixed.
use super::{Adapter, ChangeQueue, Dataset};
use crate::replay_codec::{Reader, Result, Writer};
use crate::replay_fields::{State, option_state, state_fields};

option_state!(Adapter);

impl State for (ChangeQueue, ChangeQueue) {
    fn save(&self, out: &mut Writer<'_>) -> Result<()> {
        self.0.save(out)?;
        self.1.save(out)
    }
    fn validate(&self, input: &mut Reader<'_>) -> Result<()> {
        self.0.validate(input)?;
        self.1.validate(input)
    }
    fn prepare(&mut self) {
        self.0.prepare();
        self.1.prepare();
    }
    fn apply(&mut self, input: &mut Reader<'_>) -> Result<()> {
        self.0.apply(input)?;
        self.1.apply(input)
    }
}
option_state!(ChangeQueue);
option_state!((ChangeQueue, ChangeQueue));
state_fields!(Dataset {
    state: [state, inbox, visible, links],
    fixed: [id, source, classes, sinks, durable, ancestors],
});
state_fields!(Adapter {
    state: [datasets],
    fixed: []
});

#[cfg(test)]
mod tests {
    use super::*;
    use crate::derived::DerivedState;
    use crate::replay_codec::{Identity, StateBuffer, StateView};
    use crate::replay_fields;

    fn adapter() -> Adapter {
        Adapter {
            datasets: vec![Dataset {
                id: "orders".into(),
                source: 0,
                classes: vec![0, 1],
                state: DerivedState::new(1000., 2).unwrap(),
                sinks: vec![false, true],
                inbox: vec![None, Some(ChangeQueue::new())],
                visible: vec![None, Some(ChangeQueue::new())],
                links: vec![Some((ChangeQueue::new(), ChangeQueue::new()))],
                durable: true,
                ancestors: vec![vec![], vec![true, true]],
            }],
        }
    }
    fn save(value: &impl State) -> StateBuffer {
        let mut bytes = StateBuffer::new(1 << 20).unwrap();
        bytes
            .encode(
                Identity {
                    run: [28; 32],
                    board_state: 0,
                    tick: 50,
                },
                |out| value.save(out),
            )
            .unwrap();
        bytes
    }
    fn restore(value: &mut impl State, bytes: &StateBuffer) -> Result<()> {
        replay_fields::restore(
            value,
            StateView::open(bytes.bytes(), &[28; 32], 1 << 20)?.reader(),
        )
    }
    fn advance(value: &mut Adapter, tick: u32) {
        let dataset = &mut value.datasets[0];
        let now = f64::from(tick) / 10.;
        let batch = if tick.is_multiple_of(13) {
            dataset.state.commit_delete(now, 0.001).unwrap()
        } else {
            dataset.state.commit_writes(now, 1.75).unwrap()
        };
        let (send, receive) = dataset.links[0].as_mut().unwrap();
        send.push(batch, now + 0.2).unwrap();
        if let Some(batch) = send.take(now, 1.5) {
            receive.push(batch, now + 0.3).unwrap();
        }
        if let Some(batch) = receive.take(now, 1.25) {
            dataset.inbox[1]
                .as_mut()
                .unwrap()
                .push(batch, now + 0.1)
                .unwrap();
        }
        if let Some(batch) = dataset.inbox[1].as_mut().unwrap().take(now, 1.) {
            dataset.visible[1]
                .as_mut()
                .unwrap()
                .push(batch, now + 0.4)
                .unwrap();
        }
        if let Some(batch) = dataset.visible[1].as_mut().unwrap().take(now, 0.75) {
            dataset.state.apply(1, &batch, batch.to_sequence).unwrap();
        }
    }
    #[test]
    fn derived_adapter_keeps_all_delayed_queues_and_exact_future_positions() {
        let mut source = adapter();
        let mut target = adapter();
        for tick in 0..40 {
            advance(&mut source, tick);
        }
        for tick in 0..9 {
            advance(&mut target, tick);
        }
        let bytes = save(&source);
        restore(&mut target, &bytes).unwrap();
        assert_eq!(bytes.bytes(), save(&target).bytes());
        assert_eq!(target.datasets[0].id, "orders");
        assert_eq!(target.datasets[0].classes, vec![0, 1]);
        assert_eq!(target.datasets[0].ancestors[1], vec![true, true]);
        for tick in 40..120 {
            advance(&mut source, tick);
            advance(&mut target, tick);
            assert_eq!(save(&source).bytes(), save(&target).bytes());
            let now = f64::from(tick) / 10.;
            let a = source.datasets[0].state.effects(1, now, None).unwrap();
            let b = target.datasets[0].state.effects(1, now, None).unwrap();
            assert_eq!(a.applied_sequence.to_bits(), b.applied_sequence.to_bits());
            assert_eq!(
                a.wrong_read_fraction.to_bits(),
                b.wrong_read_fraction.to_bits()
            );
        }
    }
    #[test]
    fn derived_changed_optional_path_rejects_before_any_state_changes() {
        let mut source = adapter();
        let mut target = adapter();
        for tick in 0..20 {
            advance(&mut source, tick);
        }
        let before = save(&target);
        source.datasets[0].visible[0] = Some(ChangeQueue::new());
        assert!(restore(&mut target, &save(&source)).is_err());
        assert_eq!(before.bytes(), save(&target).bytes());
    }
}
