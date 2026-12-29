use super::Usage;
use crate::replay_fields::{nonnegative, state_fields};

state_fields!(
    Usage {
        state: [
            requests,
            reads,
            response_bytes,
            one_off_requests,
            one_off_reads,
            one_off_response_bytes
        ],
        fixed: []
    },
    |_this, input| {
        for _ in 0..6 {
            nonnegative(input)?;
        }
        Ok(())
    }
);
