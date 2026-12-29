//! Rarely used level blocks. Native hosts and the extended browser module
//! simulate them. The core browser module is built without the `ext` feature:
//! it has no codec and no engine code for these blocks, and it rejects a level
//! that uses one, so it never gives a different result.
//!
//! The browser loader picks the module from the same rule
//! (`packages/sim/src/ext-blocks.ts`). The WASM test compares both rules on
//! every content level.
use cogore_content::{Event, LevelSpec, TrafficClass};

use crate::SimError;

/// The engine code of the extended blocks is in this build.
pub(crate) const ON: bool = cfg!(feature = "ext");

/// Names of the extended blocks that a level uses, in a fixed order.
pub fn blocks(level: &LevelSpec) -> Vec<&'static str> {
    let classes = &level.traffic.classes;
    let any = |test: fn(&TrafficClass) -> bool| classes.iter().any(test);
    let events: Vec<&Event> = level
        .events
        .iter()
        .chain(
            level
                .survive
                .iter()
                .flat_map(|survive| survive.waves.iter().flat_map(|wave| &wave.events)),
        )
        .collect();
    let mut blocks = vec![];
    for (used, name) in [
        (any(|class| class.llm.is_some()), "llm"),
        (any(|class| class.voice.is_some()), "voice"),
        (
            level
                .limits
                .billed_items
                .iter()
                .any(|item| item == "llm.tokens"),
            "llm.tokens",
        ),
        (any(|class| class.chain.is_some()), "chain"),
        (any(|class| class.e2e.is_some()), "e2e"),
        (any(|class| class.client.is_some()), "client"),
        (any(|class| class.stream.is_some()), "stream"),
        (any(|class| class.monitoring.is_some()), "monitoring"),
        (any(|class| class.automated), "automated"),
        (any(|class| class.sessions.is_some()), "sessions"),
        (any(|class| class.table.is_some()), "table"),
        (any(|class| class.top_k.is_some()), "topK"),
        (any(|class| class.ids.is_some()), "ids"),
        (any(|class| class.claims.is_some()), "claims"),
        (any(|class| class.labels.is_some()), "labels"),
        (any(|class| class.saga.is_some()), "saga"),
        (any(|class| class.retention.is_some()), "retention"),
        (any(|class| !class.destinations.is_empty()), "destinations"),
        (any(|class| class.destination.is_some()), "destination"),
        (level.survive.is_some(), "survive"),
        (!level.isolation_rules.is_empty(), "isolationRules"),
        (!level.replication_timing.is_empty(), "replicationTiming"),
        (!level.region_rtt.is_empty(), "regionRtt"),
        (events.iter().any(|event| changes(event)), "deploy"),
        (
            events
                .iter()
                .any(|event| matches!(event, Event::Corrupt { .. })),
            "corrupt",
        ),
    ] {
        if used {
            blocks.push(name);
        }
    }
    blocks
}

/// A deploy or config change starts the rollout state.
pub(crate) fn changes(event: &Event) -> bool {
    matches!(event, Event::Deploy { .. } | Event::ConfigChange { .. })
}

pub(crate) fn needed() -> SimError {
    SimError::Invalid(cogore_content::EXT_MODULE_ERROR.into())
}

/// The core module stops before it makes any state for such a level.
pub(crate) fn check(level: &LevelSpec) -> Result<(), SimError> {
    if ON || blocks(level).is_empty() {
        Ok(())
    } else {
        Err(needed())
    }
}

/// Survive waves. The core module has none.
pub(crate) fn survive(level: &LevelSpec) -> Option<&cogore_content::SurviveSpec> {
    if ON { level.survive.as_ref() } else { None }
}

/// Worker isolation rules are set. The core module has none.
pub(crate) fn isolation(level: &LevelSpec) -> bool {
    ON && !level.isolation_rules.is_empty()
}

/// Authored replica apply delays of a database group. The core module has none.
pub(crate) fn replica_timing<'a>(
    level: &'a LevelSpec,
    part: &str,
) -> Option<&'a cogore_content::ReplicaTiming> {
    if ON {
        level.replication_timing.get(part)
    } else {
        None
    }
}

/// Fixed round trips between region pairs. The core module has none.
pub(crate) fn region_rtt(level: &LevelSpec) -> &[cogore_content::RegionRtt] {
    if ON { &level.region_rtt } else { &[] }
}

/// Optional state of an extended block. The core module can never hold one:
/// a value there is an error, and the reads see no state.
#[derive(Clone, Debug)]
pub(crate) struct Gated<T>(Option<T>);

impl<T> Default for Gated<T> {
    fn default() -> Self {
        Self(None)
    }
}

impl<T> Gated<T> {
    pub(crate) fn new(value: Option<T>) -> Result<Self, SimError> {
        if !ON && value.is_some() {
            return Err(needed());
        }
        Ok(Self(value))
    }
    pub(crate) fn as_ref(&self) -> Option<&T> {
        if ON { self.0.as_ref() } else { None }
    }
    pub(crate) fn as_mut(&mut self) -> Option<&mut T> {
        if ON { self.0.as_mut() } else { None }
    }
    pub(crate) fn take(&mut self) -> Option<T> {
        if ON { self.0.take() } else { None }
    }
    /// Put back a value that `take` gave.
    pub(crate) fn put(&mut self, value: T) {
        self.0 = Some(value);
    }
}

/// The replay candidate keeps the exact bytes of the optional state.
#[cfg(feature = "replay-state")]
impl<T> crate::replay_fields::State for Gated<T>
where
    Option<T>: crate::replay_fields::State,
{
    fn save(&self, out: &mut crate::replay_codec::Writer<'_>) -> crate::replay_codec::Result<()> {
        self.0.save(out)
    }
    fn validate(
        &self,
        input: &mut crate::replay_codec::Reader<'_>,
    ) -> crate::replay_codec::Result<()> {
        self.0.validate(input)
    }
    fn prepare(&mut self) {
        self.0.prepare();
    }
    fn apply(
        &mut self,
        input: &mut crate::replay_codec::Reader<'_>,
    ) -> crate::replay_codec::Result<()> {
        self.0.apply(input)
    }
}
