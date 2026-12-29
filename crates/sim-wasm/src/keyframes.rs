//! One reusable state byte area. Storage and current-state backup belong to
//! the worker. This module never owns a second live model graph.
use cogore_sim_core::{
    Engine, ReplayPlan, SimError,
    replay_codec::{CodecError, StateBuffer, StateView},
};

#[derive(Default)]
pub(super) struct Keyframes {
    run: Option<[u8; 32]>,
    maximum: usize,
    buffer: Option<StateBuffer>,
    // A failed cross-layout restore retains this plan for exact recovery.
    plan: Option<ReplayPlan>,
}

fn invalid(error: impl std::fmt::Display) -> SimError {
    SimError::Invalid(error.to_string())
}

impl Keyframes {
    pub fn begin(&mut self, run: &[u8], maximum: usize) -> Result<(), SimError> {
        if self.run.is_some() {
            return Err(invalid("Keyframes are already enabled for this run."));
        }
        let run = run
            .try_into()
            .map_err(|_| invalid("Invalid keyframe run ID."))?;
        if !(88..=64_000_000).contains(&maximum) {
            return Err(invalid("Invalid keyframe byte limit."));
        }
        self.run = Some(run);
        self.maximum = maximum;
        Ok(())
    }

    fn reserve(&mut self, length: usize) -> Result<&mut StateBuffer, SimError> {
        if self.run.is_none() || !(88..=self.maximum).contains(&length) {
            return Err(invalid(CodecError::Capacity));
        }
        if self
            .buffer
            .as_ref()
            .is_none_or(|buffer| buffer.capacity() < length)
        {
            // Release before growth. Vec reallocation can retain two large
            // areas during a copy, which is outside the host memory bound.
            self.buffer = None;
            self.buffer = Some(StateBuffer::new(length).map_err(invalid)?);
        }
        Ok(self.buffer.as_mut().expect("reserved state buffer"))
    }

    pub fn save(&mut self, engine: &Engine) -> Result<(), SimError> {
        let run = self.run.ok_or_else(|| invalid("Enable keyframes first."))?;
        let length = engine.replay_state_bytes().map_err(invalid)?;
        engine
            .save_replay_state(run, self.reserve(length)?)
            .map_err(invalid)
    }

    pub fn prepare(&mut self, length: usize) -> Result<*mut u8, SimError> {
        Ok(self
            .reserve(length)?
            .input(length)
            .map_err(invalid)?
            .as_mut_ptr())
    }

    pub fn bytes(&self) -> &[u8] {
        self.buffer.as_ref().map_or(&[], StateBuffer::bytes)
    }

    pub fn restore(&mut self, engine: &mut Option<Engine>) -> Result<(), SimError> {
        let run = self.run.ok_or_else(|| invalid("Enable keyframes first."))?;
        let bytes = self
            .buffer
            .as_ref()
            .ok_or_else(|| invalid("Load state bytes first."))?
            .bytes();
        let view = StateView::open(bytes, &run, self.maximum).map_err(invalid)?;
        if let Some(current) = engine
            && current.board_state_index() == view.identity.board_state as usize
        {
            // The complete graph validates before it releases any state.
            return current
                .restore_replay_state(run, bytes, self.maximum)
                .map_err(invalid);
        }
        if let Some(current) = engine.take() {
            self.plan = Some(current.into_replay_plan());
        }
        let plan = self
            .plan
            .as_ref()
            .ok_or_else(|| invalid("Start a run first."))?;
        *engine = Some(plan.restore_state(run, bytes, self.maximum)?);
        self.plan = None;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cogore_content::{BoardCheckpoint, Event, LevelSpec};
    use cogore_sim_core::{SimInput, SimOptions, Simulator};

    fn input(id: &str) -> SimInput {
        let world = id.split('-').next().unwrap();
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../packages/content/levels")
            .join(world);
        let level: LevelSpec =
            serde_json::from_slice(&std::fs::read(root.join(format!("{id}.json"))).unwrap())
                .unwrap();
        let board =
            serde_json::from_slice(&std::fs::read(root.join(format!("{id}.ref.json"))).unwrap())
                .unwrap();
        let sidecar = root.join(format!("{id}.ref.run.json"));
        let checkpoints: Vec<BoardCheckpoint> = if sidecar.exists() {
            let value: serde_json::Value =
                serde_json::from_slice(&std::fs::read(sidecar).unwrap()).unwrap();
            serde_json::from_value(value["checkpoints"].clone()).unwrap_or_default()
        } else {
            vec![]
        };
        SimInput {
            seed: level.seed,
            level,
            board,
            checkpoints,
            options: SimOptions {
                timeline: true,
                visual: true,
                stop_on_fail: false,
                ..Default::default()
            },
            answer: None,
            lab: None,
            par: None,
        }
    }
    fn write(host: &mut Keyframes, bytes: &[u8]) {
        let pointer = host.prepare(bytes.len()).unwrap();
        // The host owns the initialized range until its next mutable call.
        unsafe { std::slice::from_raw_parts_mut(pointer, bytes.len()) }.copy_from_slice(bytes);
    }
    fn advance(engine: &mut Engine, count: u32) {
        for _ in 0..count {
            engine.step(1).unwrap();
        }
    }

    #[test]
    fn summary_storage_keeps_native_full_output_and_exact_restored_future() {
        let input = input("signal-01");
        let sim = Simulator::default();
        let mut expected = sim.engine(&input).unwrap();
        let mut current = Some(sim.summary_engine(&input).unwrap());
        let mut host = Keyframes::default();
        host.begin(&[5; 32], 4_000_000).unwrap();
        advance(current.as_mut().unwrap(), 51);
        advance(&mut expected, 51);
        host.save(current.as_ref().unwrap()).unwrap();
        let saved = host.bytes().to_vec();
        advance(current.as_mut().unwrap(), 37);
        write(&mut host, &saved);
        host.restore(&mut current).unwrap();
        assert_eq!(current.as_ref().unwrap().summary(), expected.summary());
        assert_eq!(current.as_ref().unwrap().output(), expected.output());
        for _ in 0..49 {
            advance(current.as_mut().unwrap(), 1);
            advance(&mut expected, 1);
            assert_eq!(current.as_ref().unwrap().frame(), expected.frame());
        }
    }

    #[test]
    fn wrong_run_and_truncated_state_preserve_current_state_and_next_tick() {
        let input = input("queue-08");
        let sim = Simulator::default();
        let mut current = Some(sim.summary_engine(&input).unwrap());
        let mut expected = sim.summary_engine(&input).unwrap();
        advance(current.as_mut().unwrap(), 51);
        advance(&mut expected, 51);
        let mut host = Keyframes::default();
        host.begin(&[8; 32], 4_000_000).unwrap();
        host.save(current.as_ref().unwrap()).unwrap();
        let original = host.bytes().to_vec();
        let mut wrong = original.clone();
        wrong[8] ^= 1;
        for bytes in [&wrong[..], &original[..original.len() - 1]] {
            write(&mut host, bytes);
            assert!(host.restore(&mut current).is_err());
            assert_eq!(current.as_ref().unwrap().summary(), expected.summary());
        }
        advance(current.as_mut().unwrap(), 1);
        advance(&mut expected, 1);
        assert_eq!(current.as_ref().unwrap().frame(), expected.frame());
    }

    #[test]
    fn checkpoint_restore_retains_injected_events_and_current_input_hash() {
        let input = input("cache-20");
        assert!(!input.checkpoints.is_empty());
        let sim = Simulator::default();
        let mut current = Some(sim.summary_engine(&input).unwrap());
        let mut expected = sim.summary_engine(&input).unwrap();
        let mut host = Keyframes::default();
        host.begin(&[9; 32], 4_000_000).unwrap();
        advance(current.as_mut().unwrap(), 51);
        host.save(current.as_ref().unwrap()).unwrap();
        let old = host.bytes().to_vec();
        advance(current.as_mut().unwrap(), 200);
        advance(&mut expected, 251);
        let event = Event::Fail {
            at: 26.0,
            part: Some("origin".into()),
            zone: None,
            duration: Some(1.0),
        };
        // This fixture has an origin part. Admission is after the old keyframe.
        current.as_mut().unwrap().inject(event.clone()).unwrap();
        expected.inject(event).unwrap();
        host.save(current.as_ref().unwrap()).unwrap();
        let now = host.bytes().to_vec();
        let mut invalid = StateBuffer::new(old.len() + 1).unwrap();
        invalid
            .encode(
                cogore_sim_core::replay_codec::Identity {
                    run: [9; 32],
                    board_state: 0,
                    tick: 51,
                },
                |out| {
                    out.raw(&old[88..])?;
                    out.u8(0)
                },
            )
            .unwrap();
        write(&mut host, invalid.bytes());
        assert!(host.restore(&mut current).is_err());
        assert!(current.is_none(), "a failed rebuilt graph is not exposed");
        write(&mut host, &now);
        host.restore(&mut current).unwrap();
        assert_eq!(current.as_ref().unwrap().summary(), expected.summary());
        write(&mut host, &old);
        host.restore(&mut current).unwrap();
        assert_eq!(current.as_ref().unwrap().tick(), 51);
        write(&mut host, &now);
        host.restore(&mut current).unwrap();
        assert_eq!(current.as_ref().unwrap().summary(), expected.summary());
        advance(current.as_mut().unwrap(), 49);
        advance(&mut expected, 49);
        assert_eq!(current.as_ref().unwrap().summary(), expected.summary());
    }
}
