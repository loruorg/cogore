//! Exact scheduler leases, due ranges, and issued fencing decisions.
use super::{
    Claim, DueSpan, Effects, MAX_COUNT, MAX_NODES, MAX_SPANS, Node, NodeSettings, SchedulerState,
};
use crate::replay_codec::{CodecError, Reader, Result, Writer};
use crate::replay_fields::{self, State, Value};
// Fixed fields come from the matching compiled board. Exhaustive patterns
// make a later model field a compile error until its replay role is chosen.
macro_rules! checked_state {
    ($name:ty { state: [$($field:ident),* $(,)?], fixed: [$($fixed:ident),* $(,)?] },
     |$this:ident, $input:ident| $check:block) => {
        impl State for $name {
            fn save(&self, out: &mut Writer<'_>) -> Result<()> {
                let Self { $($field,)* $($fixed: _,)* } = self;
                $(State::save($field, out)?;)*
                Ok(())
            }
            fn validate(&self, input: &mut Reader<'_>) -> Result<()> {
                let $this = self;
                let $input = input;
                $check
            }
            fn apply(&mut self, input: &mut Reader<'_>) -> Result<()> {
                let Self { $($field,)* $($fixed: _,)* } = self;
                $(State::apply($field, input)?;)*
                Ok(())
            }
        }
    };
}
fn finite(input: &mut Reader<'_>) -> Result<f64> {
    let value = input.f64()?;
    if !value.is_finite() {
        return Err(CodecError::InvalidValue);
    }
    Ok(value)
}
fn nonnegative(input: &mut Reader<'_>) -> Result<f64> {
    let value = finite(input)?;
    if value < 0.0 {
        return Err(CodecError::InvalidValue);
    }
    Ok(value)
}

fn count(input: &mut Reader<'_>) -> Result<f64> {
    let value = nonnegative(input)?;
    if value > MAX_COUNT {
        return Err(CodecError::InvalidValue);
    }
    Ok(value)
}
macro_rules! value_state {
    ($name:ty) => {
        impl State for $name {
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
    };
}

impl Value for NodeSettings {
    fn write(self, out: &mut Writer<'_>) -> Result<()> {
        let Self { lease_s, fencing } = self;
        out.f64(lease_s)?;
        out.boolean(fencing)
    }
    fn read(input: &mut Reader<'_>) -> Result<Self> {
        let value = Self {
            lease_s: nonnegative(input)?,
            fencing: input.boolean()?,
        };
        if value.lease_s == 0.0 {
            return Err(CodecError::InvalidValue);
        }
        Ok(value)
    }
}
value_state!(NodeSettings);
impl Value for Claim {
    fn write(self, out: &mut Writer<'_>) -> Result<()> {
        let Self {
            node,
            token,
            serial,
            from,
            to,
            due_at,
            fenced,
        } = self;
        replay_fields::write_index(node, MAX_NODES, out)?;
        out.u64(token)?;
        out.u64(serial)?;
        out.f64(from)?;
        out.f64(to)?;
        out.f64(due_at)?;
        out.boolean(fenced)
    }
    fn read(input: &mut Reader<'_>) -> Result<Self> {
        let value = Self {
            node: replay_fields::read_index(input, MAX_NODES)?,
            token: input.u64()?,
            serial: input.u64()?,
            from: count(input)?,
            to: count(input)?,
            due_at: nonnegative(input)?,
            fenced: input.boolean()?,
        };
        if value.to < value.from || value.token == 0 || value.serial == 0 {
            return Err(CodecError::InvalidValue);
        }
        Ok(value)
    }
}
value_state!(Claim);
impl Value for Node {
    fn write(self, out: &mut Writer<'_>) -> Result<()> {
        let Self {
            live,
            connected,
            claim,
            settings,
        } = self;
        out.boolean(live)?;
        out.boolean(connected)?;
        claim.write(out)?;
        settings.write(out)
    }
    fn read(input: &mut Reader<'_>) -> Result<Self> {
        Ok(Self {
            live: input.boolean()?,
            connected: input.boolean()?,
            claim: Option::<Claim>::read(input)?,
            settings: NodeSettings::read(input)?,
        })
    }
}
value_state!(Node);
impl Value for DueSpan {
    fn write(self, out: &mut Writer<'_>) -> Result<()> {
        let Self { to, due_at } = self;
        out.f64(to)?;
        out.f64(due_at)
    }
    fn read(input: &mut Reader<'_>) -> Result<Self> {
        Ok(Self {
            to: count(input)?,
            due_at: nonnegative(input)?,
        })
    }
}
checked_state!(
    Effects {
        state: [completed, duplicates, rejected_stale, stale_effects, early],
        fixed: []
    },
    |_this, input| {
        for _ in 0..5 {
            nonnegative(input)?;
        }
        Ok(())
    }
);
impl State for SchedulerState {
    fn save(&self, out: &mut Writer<'_>) -> Result<()> {
        let Self {
            nodes,
            spans,
            idempotency,
            leader,
            token,
            lease_until,
            serial,
            admitted,
            completed,
            last_due,
            now,
            completion_at,
        } = self;
        nodes.save(out)?;
        replay_fields::write_deque(spans, MAX_SPANS, out)?;
        idempotency.save(out)?;
        out.boolean(leader.is_some())?;
        if let Some(leader) = leader {
            replay_fields::write_index(*leader, nodes.len(), out)?;
        }
        token.save(out)?;
        lease_until.save(out)?;
        serial.save(out)?;
        admitted.save(out)?;
        completed.save(out)?;
        last_due.save(out)?;
        now.save(out)?;
        completion_at.save(out)
    }
    fn validate(&self, input: &mut Reader<'_>) -> Result<()> {
        if self.spans.capacity() < MAX_SPANS {
            return Err(CodecError::Capacity);
        }
        if input.length(self.nodes.len())? != self.nodes.len() {
            return Err(CodecError::InvalidValue);
        }
        let mut largest_token = 0;
        let mut largest_serial = 0;
        let mut largest_end: f64 = 0.0;
        let mut latest_claim_due: f64 = 0.0;
        let mut largest_lease: f64 = 0.0;
        for index in 0..self.nodes.len() {
            let node = Node::read(input)?;
            largest_lease = largest_lease.max(node.settings.lease_s);
            if let Some(claim) = node.claim {
                if claim.node != index {
                    return Err(CodecError::InvalidValue);
                }
                largest_token = largest_token.max(claim.token);
                largest_serial = largest_serial.max(claim.serial);
                largest_end = largest_end.max(claim.to);
                latest_claim_due = latest_claim_due.max(claim.due_at);
            }
        }
        let span_count = input.length(MAX_SPANS)?;
        let mut previous = DueSpan {
            to: 0.0,
            due_at: 0.0,
        };
        for _ in 0..span_count {
            let next = DueSpan::read(input)?;
            if next.to < previous.to || next.due_at < previous.due_at {
                return Err(CodecError::InvalidValue);
            }
            previous = next;
        }
        input.boolean()?;
        if input.boolean()? {
            replay_fields::read_index(input, self.nodes.len())?;
        }
        if input.u64()? < largest_token {
            return Err(CodecError::InvalidValue);
        }
        nonnegative(input)?;
        if input.u64()? < largest_serial {
            return Err(CodecError::InvalidValue);
        }
        let admitted = count(input)?;
        let completed = count(input)?;
        let last_due = nonnegative(input)?;
        let now = nonnegative(input)?;
        let completion_at = nonnegative(input)?;
        if completed > admitted
            || largest_end > admitted
            || previous.to > admitted
            || previous.due_at > last_due
            || latest_claim_due > now
            || completion_at > now
            || !(now + largest_lease).is_finite()
        {
            return Err(CodecError::InvalidValue);
        }
        Ok(())
    }
    fn apply(&mut self, input: &mut Reader<'_>) -> Result<()> {
        self.nodes.apply(input)?;
        replay_fields::restore_deque(&mut self.spans, MAX_SPANS, input)?;
        self.idempotency.apply(input)?;
        self.leader = if input.boolean()? {
            Some(replay_fields::read_index(input, self.nodes.len())?)
        } else {
            None
        };
        self.token.apply(input)?;
        self.lease_until.apply(input)?;
        self.serial.apply(input)?;
        self.admitted.apply(input)?;
        self.completed.apply(input)?;
        self.last_due.apply(input)?;
        self.now.apply(input)?;
        self.completion_at.apply(input)
    }
}
