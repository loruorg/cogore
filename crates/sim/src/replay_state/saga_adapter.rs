use super::{Adapter, Flight, Flow};
use crate::replay_codec::{CodecError, Reader, Result, Writer};
use crate::replay_fields::{Value, nonnegative, option_state, state_fields};
impl Value for Flight {
    fn write(self, out: &mut Writer<'_>) -> Result<()> {
        let Self {
            claim,
            finish,
            success,
        } = self;
        claim.write(out)?;
        out.f64(finish)?;
        out.f64(success)
    }
    fn read(input: &mut Reader<'_>) -> Result<Self> {
        let value = Self {
            claim: crate::saga::Claim::read(input)?,
            finish: nonnegative(input)?,
            success: nonnegative(input)?,
        };
        if value.success > 1.0 {
            return Err(CodecError::InvalidValue);
        }
        Ok(value)
    }
}
state_fields!(Flow {
    state: [state, down, policy],
    bounded: [flights],
    fixed: [class, coordinator, paths],
});
state_fields!(Adapter {
    state: [flows],
    fixed: []
});
option_state!(Adapter);
