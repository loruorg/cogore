// Exact random stream state. This child module is not linked yet.
use super::Stream;
use crate::replay_codec::{CodecError, Reader, Result, Writer};
use crate::replay_fields::State;
use rand_core::SeedableRng;
use rand_xoshiro::Xoshiro256PlusPlus;

impl State for Stream {
    fn save(&self, out: &mut Writer<'_>) -> Result<()> {
        out.raw(&self.0.state())
    }
    fn validate(&self, input: &mut Reader<'_>) -> Result<()> {
        // Xoshiro maps a zero seed to a different state. Reject it instead of
        // silently changing the stored stream when the state is restored.
        if input.raw(32)?.iter().all(|byte| *byte == 0) {
            return Err(CodecError::InvalidValue);
        }
        Ok(())
    }
    fn apply(&mut self, input: &mut Reader<'_>) -> Result<()> {
        let bytes = input.raw(32)?.try_into().unwrap();
        self.0 = Xoshiro256PlusPlus::from_seed(bytes);
        Ok(())
    }
}
