use super::{BackupDirection, BackupState, Transfer};
use crate::replay_codec::{CodecError, Reader, Result, Writer};
use crate::replay_fields::{State, Value, record_fields, state_fields};

impl Value for BackupDirection {
    fn write(self, out: &mut Writer<'_>) -> Result<()> {
        out.u8(match self {
            Self::None => 0,
            Self::UploadSnapshot => 1,
            Self::UploadWal => 2,
            Self::Restore => 3,
        })
    }
    fn read(input: &mut Reader<'_>) -> Result<Self> {
        match input.u8()? {
            0 => Ok(Self::None),
            1 => Ok(Self::UploadSnapshot),
            2 => Ok(Self::UploadWal),
            3 => Ok(Self::Restore),
            _ => Err(CodecError::InvalidValue),
        }
    }
}
impl State for BackupDirection {
    fn save(&self, out: &mut Writer<'_>) -> Result<()> {
        self.write(out)
    }
    fn validate(&self, input: &mut Reader<'_>) -> Result<()> {
        Self::read(input).map(|_| ())
    }
    fn apply(&mut self, input: &mut Reader<'_>) -> Result<()> {
        *self = Self::read(input)?;
        Ok(())
    }
}
record_fields!(Transfer {
    direction,
    remaining_mb,
    total_mb,
    captured_writes_mb,
    captured_at,
});
state_fields!(BackupState {
    state: [
        writes_mb,
        saved_writes_mb,
        saved_at,
        archive_mb,
        has_snapshot,
        next_copy_at,
        active,
        failed_at,
        complete_at,
        rpo_s,
        peak_rto_s,
        lost_bytes,
        last_time
    ],
    fixed: [dataset_mb, interval_s, wal, restore_mb_s],
});
