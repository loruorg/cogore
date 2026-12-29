// Exact active histogram bins. This child module is not linked yet.
use super::Histogram;
use crate::replay_codec::{CodecError, Reader, Result, Writer};
use crate::replay_fields::State;

impl State for Histogram {
    fn save(&self, out: &mut Writer<'_>) -> Result<()> {
        out.f64(self.count)?;
        out.u32(self.first as u32)?;
        out.u32(self.last as u32)?;
        if self.count > 0.0 {
            for bin in &self.bins[self.first..=self.last] {
                out.f64(*bin)?;
            }
        }
        Ok(())
    }
    fn validate(&self, input: &mut Reader<'_>) -> Result<()> {
        let count = input.f64()?;
        let first = input.u32()? as usize;
        let last = input.u32()? as usize;
        if !count.is_finite() || count < 0.0 {
            return Err(CodecError::InvalidValue);
        }
        if count == 0.0 {
            if first != self.bins.len() || last != 0 {
                return Err(CodecError::InvalidValue);
            }
        } else {
            if first > last || last >= self.bins.len() {
                return Err(CodecError::InvalidValue);
            }
            for index in first..=last {
                let bin = input.f64()?;
                if !bin.is_finite() || bin < 0.0 || (index == first || index == last) && bin == 0.0
                {
                    return Err(CodecError::InvalidValue);
                }
            }
        }
        Ok(())
    }
    fn apply(&mut self, input: &mut Reader<'_>) -> Result<()> {
        self.clear();
        self.count = input.f64()?;
        self.first = input.u32()? as usize;
        self.last = input.u32()? as usize;
        if self.count > 0.0 {
            for bin in &mut self.bins[self.first..=self.last] {
                *bin = input.f64()?;
            }
        }
        Ok(())
    }
}
