use super::LinkModel;
use crate::replay_codec::CodecError;
use crate::replay_fields::{nonnegative, nonnegative_fixed, state_fields};

state_fields!(
    LinkModel {
        state: [
            latency_ms,
            class_latency_ms,
            bandwidth_mbps,
            physical_bandwidth_mbps,
            bytes,
            new_connection_ratio,
            handshake_rtt,
            clients,
            connections,
            idle_seconds,
            cut,
            loss
        ],
        fixed: [from, to, protocol]
    },
    |this, input| {
        nonnegative(input)?;
        nonnegative_fixed(input, this.class_latency_ms.len())?;
        nonnegative(input)?;
        nonnegative(input)?;
        nonnegative_fixed(input, this.bytes.len())?;
        if nonnegative(input)? > 1.0 {
            return Err(CodecError::InvalidValue);
        }
        for _ in 0..4 {
            nonnegative(input)?;
        }
        input.boolean()?;
        if nonnegative(input)? > 1.0 {
            return Err(CodecError::InvalidValue);
        }
        Ok(())
    }
);
