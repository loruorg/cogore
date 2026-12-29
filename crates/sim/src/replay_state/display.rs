//! The current display is exact state; the full display archive stays outside
//! each keyframe. Restoring this state does not transfer a borrowed packet.
use crate::replay_codec::{CodecError, Reader, Result, Writer};
use crate::replay_fields::{State, Value, nonnegative, state_fields};
use crate::{
    ClassGauge, ConnectionGauge, FrameSnapshot, PartGauge, PartState, PulseDirection, PulseKind,
    PulseOutcome, PulseSpawn, StreamDensity, VisualStream,
};

macro_rules! tagged {
    ($name:ty { $($value:path => $tag:literal),* $(,)? }) => {
        impl Value for $name {
            fn write(self, out: &mut Writer<'_>) -> Result<()> { out.u8(self as u8) }
            fn read(input: &mut Reader<'_>) -> Result<Self> {
                match input.u8()? { $($tag => Ok($value),)* _ => Err(CodecError::InvalidValue) }
            }
        }
        impl State for $name {
            fn save(&self, out: &mut Writer<'_>) -> Result<()> { self.write(out) }
            fn validate(&self, input: &mut Reader<'_>) -> Result<()> { Self::read(input).map(|_| ()) }
            fn apply(&mut self, input: &mut Reader<'_>) -> Result<()> { *self = Self::read(input)?; Ok(()) }
        }
    };
}
tagged!(PartState { PartState::Ready=>0, PartState::Busy=>1, PartState::Saturated=>2,
    PartState::Failed=>3, PartState::Starting=>4, PartState::BreakerOpen=>5, PartState::HalfOpen=>6 });
tagged!(PulseOutcome { PulseOutcome::Ok=>0, PulseOutcome::Retry=>1, PulseOutcome::Error=>2, PulseOutcome::Dropped=>3 });
tagged!(PulseKind { PulseKind::Read=>0, PulseKind::Write=>1, PulseKind::Stream=>2, PulseKind::Event=>3, PulseKind::Token=>4 });
tagged!(PulseDirection { PulseDirection::Request=>0, PulseDirection::Response=>1 });
state_fields!(PartGauge {
    state: [cpu, ram, disk, queue, err, state],
    fixed: []
});
state_fields!(ConnectionGauge {
    state: [util, latency_log2, queue, cut],
    fixed: []
});
state_fields!(
    ClassGauge {
        state: [rate, served_rate, error_rate, p50_ms, p99_ms],
        fixed: []
    },
    |_this, input| {
        nonnegative(input)?;
        nonnegative(input)?;
        if nonnegative(input)? > 1.0 {
            return Err(CodecError::InvalidValue);
        }
        nonnegative(input)?;
        nonnegative(input)?;
        Ok(())
    }
);
state_fields!(crate::report::TargetResult {
    state: [measured, pass, first_failed_tick],
    fixed: [metric, class, min, max]
});
state_fields!(
    crate::report::Correctness {
        state: [
            lost_writes,
            stale_reads,
            read_your_writes_violations,
            duplicates,
            double_spends,
            double_bookings,
            out_of_order,
            late_events_dropped,
            split_brain_writes
        ],
        fixed: []
    },
    |_this, input| {
        for _ in 0..9 {
            nonnegative(input)?;
        }
        Ok(())
    }
);
state_fields!(FrameSnapshot {
    state: [
        tick,
        parts,
        connections,
        classes,
        targets,
        correctness,
        cost_usd_month
    ],
    fixed: []
});
state_fields!(crate::BoardCheck {
    state: [valid, cost_usd_month, limits],
    fixed: [issues]
});
state_fields!(crate::report::LimitResult {
    state: [pass, measured, maximum],
    fixed: [kind, part_ids, text_key]
});
state_fields!(PulseSpawn {
    state: [
        connection,
        tick,
        t0,
        speed,
        class,
        size,
        outcome,
        kind,
        turn,
        dir,
        flags,
        relaunch_at,
        replica_lag_ms
    ],
    fixed: []
});
state_fields!(StreamDensity {
    state: [
        tick, connection, class, density, outcome, kind, dir, rate, flags
    ],
    fixed: []
});

fn optional_time(input: &mut Reader<'_>) -> Result<Option<f64>> {
    Ok(if input.boolean()? {
        Some(nonnegative(input)?)
    } else {
        None
    })
}
fn pulse(input: &mut Reader<'_>) -> Result<PulseSpawn> {
    let value = PulseSpawn {
        connection: input.u16()?,
        tick: input.u32()?,
        t0: nonnegative(input)?,
        speed: nonnegative(input)?,
        class: input.u16()?,
        size: input.u8()?,
        outcome: PulseOutcome::read(input)?,
        kind: PulseKind::read(input)?,
        turn: input.u8()?,
        dir: PulseDirection::read(input)?,
        flags: input.u8()?,
        relaunch_at: optional_time(input)?,
        replica_lag_ms: optional_time(input)?,
    };
    if value.flags & !7 != 0 {
        return Err(CodecError::InvalidValue);
    }
    Ok(value)
}
fn density(input: &mut Reader<'_>) -> Result<StreamDensity> {
    let value = StreamDensity {
        tick: input.u32()?,
        connection: input.u16()?,
        class: input.u16()?,
        density: input.u8()?,
        outcome: PulseOutcome::read(input)?,
        kind: PulseKind::read(input)?,
        dir: PulseDirection::read(input)?,
        rate: nonnegative(input)?,
        flags: input.u8()?,
    };
    if value.flags & !7 != 0 {
        return Err(CodecError::InvalidValue);
    }
    Ok(value)
}

pub(super) fn validate_frame(
    frame: &FrameSnapshot,
    input: &mut Reader<'_>,
    next_tick: u32,
    maximum_tick: u32,
) -> Result<()> {
    if input.u32()? != next_tick.saturating_sub(1) {
        return Err(CodecError::InvalidValue);
    }
    frame.parts.validate(input)?;
    frame.connections.validate(input)?;
    frame.classes.validate(input)?;
    if input.length(frame.targets.len())? != frame.targets.len() {
        return Err(CodecError::InvalidValue);
    }
    for _ in &frame.targets {
        nonnegative(input)?;
        input.boolean()?;
        if input.boolean()? && input.u32()? >= maximum_tick {
            return Err(CodecError::InvalidValue);
        }
    }
    frame.correctness.validate(input)?;
    nonnegative(input)?;
    Ok(())
}

pub(super) fn validate_stream(
    stream: &VisualStream,
    input: &mut Reader<'_>,
    tick: u32,
    links: usize,
    classes: usize,
) -> Result<()> {
    for _ in 0..input.length(stream.pulses.capacity())? {
        let item = pulse(input)?;
        if item.tick != tick
            || usize::from(item.connection) >= links
            || usize::from(item.class) >= classes
        {
            return Err(CodecError::InvalidValue);
        }
    }
    for _ in 0..input.length(stream.densities.capacity())? {
        let item = density(input)?;
        if item.tick != tick
            || usize::from(item.connection) >= links
            || usize::from(item.class) >= classes
        {
            return Err(CodecError::InvalidValue);
        }
    }
    Ok(())
}
impl State for VisualStream {
    fn save(&self, out: &mut Writer<'_>) -> Result<()> {
        let Self { pulses, densities } = self;
        out.length(pulses.len(), pulses.capacity())?;
        for value in pulses {
            value.save(out)?;
        }
        out.length(densities.len(), densities.capacity())?;
        for value in densities {
            value.save(out)?;
        }
        Ok(())
    }
    fn validate(&self, input: &mut Reader<'_>) -> Result<()> {
        for _ in 0..input.length(self.pulses.capacity())? {
            pulse(input)?;
        }
        for _ in 0..input.length(self.densities.capacity())? {
            density(input)?;
        }
        Ok(())
    }
    fn apply(&mut self, input: &mut Reader<'_>) -> Result<()> {
        let count = input.length(self.pulses.capacity())?;
        self.pulses.clear();
        for _ in 0..count {
            self.pulses.push(pulse(input)?);
        }
        let count = input.length(self.densities.capacity())?;
        self.densities.clear();
        for _ in 0..count {
            self.densities.push(density(input)?);
        }
        Ok(())
    }
}
