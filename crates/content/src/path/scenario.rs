//! Optional Path scenario records: repeated rounds under events, failover and
//! training laws. A source without `scenario` keeps the single static run.
use super::wire::{self, Count64, PathId};
use super::{CollectiveLinks, PathError, PathSpec, PathWorkload, RingLinks};
use crate::{Precision, Ps};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use ts_rs::TS;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PathScenario {
    pub rounds: ScenarioRounds,
    /// A frame message that arrives later than this counts as not available.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "deadline"
    )]
    #[schemars(schema_with = "wire::horizon_schema")]
    #[ts(optional)]
    pub deadline_ps: Option<Ps>,
    /// Time from a fault start (or end) until traffic moves to the next route.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "detect"
    )]
    #[schemars(schema_with = "wire::authored_time_schema")]
    #[ts(optional)]
    pub detect_ps: Option<Ps>,
    /// Backup routes for a slot, in order. The path-set binding stays first.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "failover"
    )]
    #[schemars(with = "Vec<FailoverSlot>")]
    #[ts(optional)]
    pub failover: Option<Vec<FailoverSlot>>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "crate::link_physics::present"
    )]
    #[schemars(with = "TrainingSpec")]
    #[ts(optional)]
    pub training: Option<TrainingSpec>,
    /// Round D1: cache-line ownership law (writes from cores to shared lines).
    /// Kept as JSON until a grade reads it (`cache_line_law`), so the run
    /// module has no decoder for it.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "crate::link_physics::present"
    )]
    #[schemars(with = "CacheLineSpec")]
    #[ts(optional, as = "Option<CacheLineSpec>")]
    pub cache_lines: Option<serde_json::Value>,
    /// Round D1: a majority commit over the messages of a burst (`quorum_law`).
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "crate::link_physics::present"
    )]
    #[schemars(with = "QuorumSpec")]
    #[ts(optional, as = "Option<QuorumSpec>")]
    pub quorum: Option<serde_json::Value>,
}

/// Decode the scenario from one JSON value. The typed decoder then exists for
/// one input kind only, which keeps the lazy Path module small.
pub(super) fn through_value<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> Result<Option<PathScenario>, D::Error> {
    let value = serde_json::Value::deserialize(d)?;
    serde_json::from_value(value)
        .map(Some)
        .map_err(serde::de::Error::custom)
}

fn deadline<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<Ps>, D::Error> {
    wire::authored_time::<D, 1>(d).map(Some)
}
fn detect<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<Ps>, D::Error> {
    wire::authored_time::<D, 0>(d).map(Some)
}
fn failover<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<Vec<FailoverSlot>>, D::Error> {
    wire::unique_list::<D, FailoverSlot, 1, 128>(d).map(Some)
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum ScenarioRounds {
    /// Round k starts at k x period while it starts before the end of the level time.
    Periodic {
        #[serde(deserialize_with = "wire::authored_time::<_, 1>")]
        #[schemars(schema_with = "wire::horizon_schema")]
        period_ps: Ps,
    },
    /// Training steps: each round starts when the round before it ends.
    BackToBack {},
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FailoverSlot {
    pub slot: PathId,
    #[serde(deserialize_with = "wire::unique_list::<_, _, 1, 16>")]
    #[schemars(length(min = 1, max = 16), extend("uniqueItems" = true))]
    pub route_ids: Vec<PathId>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub enum CheckpointMode {
    Sync,
    Async,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TrainingCollective {
    #[serde(deserialize_with = "wire::unique_list::<_, _, 2, 64>")]
    #[schemars(length(min = 2, max = 64), extend("uniqueItems" = true))]
    pub participants: Vec<PathId>,
    pub links: CollectiveLinks,
    /// Round D1: more rings of the same kind that run at the same time on the
    /// same fabric (for example one data-parallel ring for each rail). Kept as
    /// JSON; `group_rings` reads and checks it for a grade.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "crate::link_physics::present"
    )]
    #[schemars(with = "Vec<CollectiveGroup>")]
    #[ts(optional, as = "Option<Vec<CollectiveGroup>>")]
    pub groups: Option<serde_json::Value>,
}

impl TrainingLayout {
    /// The route slots of the collectives and groups of this layout.
    pub fn slots(&self) -> Vec<&str> {
        let mut out = Vec::new();
        for collective in self.data_collective.iter().chain(&self.tensor_collective) {
            out.extend(
                links_slots(&collective.links)
                    .into_iter()
                    .map(PathId::as_str),
            );
            out.extend(collective.group_slots());
        }
        out
    }
}

impl TrainingCollective {
    /// The route slots of the groups, read from their JSON.
    pub fn group_slots(&self) -> Vec<&str> {
        self.groups
            .iter()
            .filter_map(|groups| groups.as_array())
            .flatten()
            .filter_map(|group| group["links"]["edges"].as_array())
            .flatten()
            .filter_map(|edge| edge["routeSlot"].as_str())
            .collect()
    }
    /// The groups as (participants, ring links): 1 to 63 rings with the size
    /// of the main ring. It reuses the decoders of the main collective, so the
    /// run module needs no decoder for `CollectiveGroup`.
    pub fn group_rings(&self) -> Result<Vec<(Vec<PathId>, RingLinks)>, PathError> {
        let Some(value) = &self.groups else {
            return Ok(Vec::new());
        };
        let fail = || {
            PathError::at(
                "scenario.training",
                "Groups need 1 to 63 rings of the size of a main ring.",
            )
        };
        let rows = value.as_array().ok_or_else(fail)?;
        let size = match &self.links {
            CollectiveLinks::Ring(main) => main.order.len(),
            _ => 0,
        };
        check(
            (1..=63).contains(&rows.len()),
            "scenario.training",
            "Groups need 1 to 63 rings.",
        )?;
        let mut out = Vec::with_capacity(rows.len());
        for row in rows {
            let object = row
                .as_object()
                .filter(|object| object.len() == 2)
                .ok_or_else(fail)?;
            let participants = wire::unique_list::<serde_json::Value, PathId, 2, 64>(
                object.get("participants").cloned().ok_or_else(fail)?,
            )
            .map_err(|e| PathError::at("scenario.training", e.to_string()))?;
            let links =
                CollectiveLinks::deserialize(object.get("links").cloned().ok_or_else(fail)?)
                    .map_err(|e| PathError::at("scenario.training", e.to_string()))?;
            let CollectiveLinks::Ring(ring) = links else {
                return Err(fail());
            };
            check(
                ring.order.len() == size && participants.len() == size,
                "scenario.training",
                "Groups need 1 to 63 rings of the size of a main ring.",
            )?;
            out.push((participants, ring));
        }
        Ok(out)
    }
}

/// One more ring of a training collective. It has the same size and bytes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CollectiveGroup {
    #[serde(deserialize_with = "wire::unique_list::<_, _, 2, 64>")]
    #[schemars(length(min = 2, max = 64), extend("uniqueItems" = true))]
    pub participants: Vec<PathId>,
    pub links: RingLinks,
}

/// How many micro-batches of one pipeline keep their activations at once.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub enum PipelineSchedule {
    /// One forward, one backward: at most `pipeline` micro-batches in flight.
    OneFOneB,
    /// All forwards, then all backwards: every micro-batch of the step in flight.
    FillDrain,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TrainingLayout {
    pub id: PathId,
    #[serde(deserialize_with = "wire::uint::<_, 1, 4096>")]
    #[schemars(range(min = 1, max = 4096), extend("x-rejectNegativeZero" = true))]
    pub tensor: u64,
    #[serde(deserialize_with = "wire::uint::<_, 1, 4096>")]
    #[schemars(range(min = 1, max = 4096), extend("x-rejectNegativeZero" = true))]
    pub pipeline: u64,
    #[serde(deserialize_with = "wire::uint::<_, 1, 65536>")]
    #[schemars(range(min = 1, max = 65536), extend("x-rejectNegativeZero" = true))]
    pub data: u64,
    /// 0: no sharding. 1: optimizer state, 2: and gradients, 3: and weights over data ranks.
    #[serde(deserialize_with = "wire::uint::<_, 0, 3>")]
    #[schemars(range(min = 0, max = 3), extend("x-rejectNegativeZero" = true))]
    pub zero: u64,
    /// GPU nodes of one model replica group shown on the board. They set the GPU
    /// profile, the stragglers and the failures that stop the job.
    #[serde(deserialize_with = "wire::unique_list::<_, _, 1, 256>")]
    #[schemars(length(min = 1, max = 256), extend("uniqueItems" = true))]
    pub gpus: Vec<PathId>,
    /// GPU nodes that replace a failed GPU without a wait for its repair.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "spares"
    )]
    #[schemars(with = "Vec<PathId>")]
    #[ts(optional)]
    pub spares: Option<Vec<PathId>>,
    /// The gradient all-reduce over data ranks, run on the fabric.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "crate::link_physics::present"
    )]
    #[schemars(with = "TrainingCollective")]
    #[ts(optional)]
    pub data_collective: Option<TrainingCollective>,
    /// The activation all-reduce inside a tensor group, run on the fabric.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "crate::link_physics::present"
    )]
    #[schemars(with = "TrainingCollective")]
    #[ts(optional)]
    pub tensor_collective: Option<TrainingCollective>,
}

fn spares<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<Vec<PathId>>, D::Error> {
    wire::unique_list::<D, PathId, 1, 64>(d).map(Some)
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CheckpointSpec {
    /// Saved bytes per parameter (weights plus optimizer state).
    #[serde(deserialize_with = "wire::uint::<_, 1, 64>")]
    #[schemars(range(min = 1, max = 64), extend("x-rejectNegativeZero" = true))]
    pub bytes_per_parameter: u64,
    #[serde(deserialize_with = "wire::uint::<_, 1, 10000000>")]
    #[schemars(range(min = 1, max = 10000000), extend("x-rejectNegativeZero" = true))]
    pub interval_steps: u64,
    pub mode: CheckpointMode,
    /// Total write rate to checkpoint storage.
    #[serde(deserialize_with = "wire::uint::<_, 1, 1000000000000000>")]
    #[schemars(range(min = 1, max = 1000000000000000_u64), extend("x-rejectNegativeZero" = true))]
    pub write_bytes_per_second: u64,
    /// Per-GPU copy rate to host memory (the stall of an async checkpoint).
    #[serde(deserialize_with = "wire::uint::<_, 1, 1000000000000000>")]
    #[schemars(range(min = 1, max = 1000000000000000_u64), extend("x-rejectNegativeZero" = true))]
    pub snapshot_bytes_per_second: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TrainingSpec {
    pub parameters: Count64,
    pub precision: Precision,
    #[serde(deserialize_with = "wire::uint::<_, 1, 16>")]
    #[schemars(range(min = 1, max = 16), extend("x-rejectNegativeZero" = true))]
    pub weight_bytes_per_parameter: u64,
    #[serde(deserialize_with = "wire::uint::<_, 0, 16>")]
    #[schemars(range(min = 0, max = 16), extend("x-rejectNegativeZero" = true))]
    pub gradient_bytes_per_parameter: u64,
    #[serde(deserialize_with = "wire::uint::<_, 0, 32>")]
    #[schemars(range(min = 0, max = 32), extend("x-rejectNegativeZero" = true))]
    pub optimizer_bytes_per_parameter: u64,
    /// Activation bytes per token for all layers of one replica.
    pub activation_bytes_per_token: Count64,
    /// Tensor-parallel all-reduce bytes per token for all layers of one replica.
    pub tensor_bytes_per_token: Count64,
    pub tokens_per_step: Count64,
    pub microbatch_tokens: Count64,
    #[serde(deserialize_with = "wire::uint::<_, 1, 100>")]
    #[schemars(range(min = 1, max = 100), extend("x-rejectNegativeZero" = true))]
    pub flops_per_parameter_token: u64,
    /// Share of peak GPU rate that the model uses, in parts per million.
    #[serde(deserialize_with = "wire::uint::<_, 1, 1000000>")]
    #[schemars(range(min = 1, max = 1000000), extend("x-rejectNegativeZero" = true))]
    pub efficiency_ppm: u64,
    /// Share of the data all-reduce hidden behind compute, in parts per million.
    #[serde(deserialize_with = "wire::uint::<_, 0, 1000000>")]
    #[schemars(range(min = 0, max = 1000000), extend("x-rejectNegativeZero" = true))]
    pub overlap_ppm: u64,
    #[serde(deserialize_with = "wire::uint::<_, 1, 10000000>")]
    #[schemars(range(min = 1, max = 10000000), extend("x-rejectNegativeZero" = true))]
    pub steps: u64,
    /// Time to restart the job from its last checkpoint after a failure.
    #[serde(deserialize_with = "wire::authored_time::<_, 0>")]
    #[schemars(schema_with = "wire::authored_time_schema")]
    pub restart_ps: Ps,
    #[serde(deserialize_with = "wire::unique_list::<_, _, 1, 16>")]
    #[schemars(length(min = 1, max = 16), extend("x-uniqueBy" = "id"))]
    pub layouts: Vec<TrainingLayout>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "crate::link_physics::present"
    )]
    #[schemars(with = "CheckpointSpec")]
    #[ts(optional)]
    pub checkpoint: Option<CheckpointSpec>,
    /// Round D1: the pipeline schedule (default one forward, one backward).
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "crate::link_physics::present"
    )]
    #[schemars(with = "PipelineSchedule")]
    #[ts(optional)]
    pub schedule: Option<PipelineSchedule>,
    /// Round D1: micro-batches per step for each pipeline, set by a
    /// microbatches control. Each micro-batch keeps `microbatchTokens`, so a
    /// step trains more tokens; the job keeps its total tokens (steps x
    /// tokensPerStep) and needs fewer steps.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "microbatches"
    )]
    #[schemars(range(min = 1, max = 1024))]
    #[ts(optional)]
    pub microbatches: Option<u64>,
}

fn microbatches<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<u64>, D::Error> {
    wire::uint::<D, 1, 1024>(d).map(Some)
}

/// Round D1 cache-line law. The engine times one write to a line that the
/// core owns (`hitSlot`) and one line move between cores (`moveSlot`). The law
/// then runs every write: a write waits for its line, and a write to a line
/// that another core wrote last moves the line first.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CacheLineSpec {
    #[serde(deserialize_with = "wire::uint::<_, 8, 4096>")]
    #[schemars(range(min = 8, max = 4096), extend("x-rejectNegativeZero" = true))]
    pub line_bytes: u64,
    pub hit_slot: PathId,
    pub move_slot: PathId,
    #[serde(deserialize_with = "wire::unique_list::<_, _, 1, 16>")]
    #[schemars(length(min = 1, max = 16), extend("x-uniqueBy" = "id"))]
    pub writers: Vec<CacheWriter>,
    #[serde(deserialize_with = "wire::unique_list::<_, _, 1, 16>")]
    #[schemars(length(min = 1, max = 16), extend("x-uniqueBy" = "id"))]
    pub layouts: Vec<CacheLayout>,
}

/// One thread that writes its counter `writes` times, on a core node.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CacheWriter {
    pub id: PathId,
    pub node: PathId,
    #[serde(deserialize_with = "wire::uint::<_, 1, 10000000>")]
    #[schemars(range(min = 1, max = 10000000), extend("x-rejectNegativeZero" = true))]
    pub writes: u64,
}

/// The byte offset of each counter (and an optional core move) for one layout.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CacheLayout {
    pub id: PathId,
    #[serde(deserialize_with = "wire::unique_list::<_, _, 1, 16>")]
    #[schemars(length(min = 1, max = 16), extend("x-uniqueBy" = "writer"))]
    pub placements: Vec<CachePlacement>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CachePlacement {
    pub writer: PathId,
    #[serde(deserialize_with = "wire::uint::<_, 0, 1073741824>")]
    #[schemars(range(min = 0, max = 1073741824), extend("x-rejectNegativeZero" = true))]
    pub offset_bytes: u64,
    /// The core that runs the writer in this layout (default: the writer node).
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "crate::link_physics::present"
    )]
    #[schemars(with = "PathId")]
    #[ts(optional)]
    pub node: Option<PathId>,
}

/// Round D1 majority commit. Each named source of the burst workload sends one
/// message per round. The leader needs `needed` acks; each client commit also
/// needs its request and its reply. One commit time is request + the
/// `needed`-th fastest ack + reply. With no clients, one commit per round is
/// timed at the leader.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct QuorumSpec {
    /// Sources that go from the leader to one follower and back.
    #[serde(deserialize_with = "wire::unique_list::<_, _, 1, 16>")]
    #[schemars(length(min = 1, max = 16), extend("uniqueItems" = true))]
    pub acks: Vec<PathId>,
    #[serde(deserialize_with = "wire::uint::<_, 1, 16>")]
    #[schemars(range(min = 1, max = 16), extend("x-rejectNegativeZero" = true))]
    pub needed: u64,
    #[serde(default, deserialize_with = "wire::list::<_, _, 0, 16>")]
    #[schemars(length(min = 0, max = 16))]
    pub clients: Vec<QuorumClient>,
}

/// One client of a quorum commit: its request to the leader and the reply.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct QuorumClient {
    pub request: PathId,
    pub reply: PathId,
}

impl wire::UniqueKey for FailoverSlot {
    fn unique_key(&self) -> &str {
        self.slot.as_str()
    }
}
impl wire::UniqueKey for TrainingLayout {
    fn unique_key(&self) -> &str {
        self.id.as_str()
    }
}
impl wire::UniqueKey for CacheWriter {
    fn unique_key(&self) -> &str {
        self.id.as_str()
    }
}
impl wire::UniqueKey for CacheLayout {
    fn unique_key(&self) -> &str {
        self.id.as_str()
    }
}
impl wire::UniqueKey for CachePlacement {
    fn unique_key(&self) -> &str {
        self.writer.as_str()
    }
}

fn check(condition: bool, path: &str, message: &str) -> Result<(), PathError> {
    if condition {
        Ok(())
    } else {
        Err(PathError::at(path, message))
    }
}

impl TrainingSpec {
    /// Bytes of one data-parallel gradient all-reduce for a layout (0: none).
    pub fn data_bytes(&self, layout: &TrainingLayout) -> u128 {
        if layout.data < 2 {
            return 0;
        }
        u128::from(self.parameters.get()) * u128::from(self.gradient_bytes_per_parameter)
            / u128::from(layout.tensor * layout.pipeline)
    }
    /// Bytes of the tensor all-reduce traffic of one step for a layout (0: none).
    pub fn tensor_bytes(&self, layout: &TrainingLayout) -> u128 {
        if layout.tensor < 2 {
            return 0;
        }
        u128::from(self.tensor_bytes_per_token.get()) * self.step_tokens(layout)
            / u128::from(layout.data * layout.pipeline)
    }
    /// Tokens of one step. With a microbatches setting (round D1) a step has
    /// that many micro-batches of `microbatchTokens` in each data rank.
    pub fn step_tokens(&self, layout: &TrainingLayout) -> u128 {
        match self.microbatches {
            Some(count) => {
                u128::from(self.microbatch_tokens.get())
                    * u128::from(count)
                    * u128::from(layout.data)
            }
            None => u128::from(self.tokens_per_step.get()),
        }
    }
    /// Steps of the job. With a microbatches setting the job keeps its tokens
    /// (`steps` x `tokensPerStep`) and needs fewer, larger steps.
    pub fn job_steps(&self, layout: &TrainingLayout) -> u64 {
        match self.microbatches {
            Some(_) => {
                let total = u128::from(self.steps) * u128::from(self.tokens_per_step.get());
                let per_step = self.step_tokens(layout).max(1);
                u64::try_from(total.div_ceil(per_step)).unwrap_or(u64::MAX)
            }
            None => self.steps,
        }
    }
    /// Every route slot of every layout collective and group.
    pub fn collective_slots(&self) -> BTreeSet<&str> {
        self.layouts
            .iter()
            .flat_map(TrainingLayout::slots)
            .collect()
    }
}

/// The route slots of collective links.
pub fn links_slots(links: &CollectiveLinks) -> Vec<&PathId> {
    fn tree(tree: &super::TreeLinks) -> Vec<&PathId> {
        tree.reduce_edges
            .iter()
            .chain(&tree.broadcast_edges)
            .map(|edge| &edge.route_slot)
            .collect()
    }
    match links {
        CollectiveLinks::Ring(ring) => ring.edges.iter().map(|edge| &edge.route_slot).collect(),
        CollectiveLinks::Tree(links) => tree(links),
        CollectiveLinks::Hierarchical(links) => links
            .groups
            .iter()
            .flat_map(|group| tree(&group.links))
            .chain(links.inter.edges.iter().map(|edge| &edge.route_slot))
            .collect(),
    }
}

/// The route slots that a training workload uses.
/// Training runs use collectives and pipelines only; other workloads give no slots.
pub fn workload_slots(workload: &PathWorkload) -> BTreeSet<&PathId> {
    let mut out = BTreeSet::new();
    match workload {
        PathWorkload::OneWay { .. } | PathWorkload::Rtt { .. } | PathWorkload::Burst { .. } => {}
        PathWorkload::AllReduce { collective, .. } => out.extend(links_slots(&collective.links)),
        PathWorkload::AllGather { collective, .. }
        | PathWorkload::ReduceScatter { collective, .. } => {
            out.extend(collective.links.edges.iter().map(|edge| &edge.route_slot));
        }
        PathWorkload::Pipeline { stages, .. } => {
            for stage in stages {
                if let Some(collective) = &stage.collective {
                    out.extend(links_slots(&collective.links));
                }
                if let Some(output) = &stage.output {
                    out.insert(&output.route_slot);
                }
            }
        }
    }
    out
}

impl PathScenario {
    /// Static reference checks. Graph and workload rules run in the compiler.
    pub fn validate(&self, spec: &PathSpec) -> Result<(), PathError> {
        let routes: BTreeSet<_> = spec.routes.iter().map(|route| &route.id).collect();
        let nodes: BTreeSet<_> = spec.nodes.iter().map(|node| &node.id).collect();
        let slots: BTreeSet<_> = spec
            .path_sets
            .iter()
            .flat_map(|set| set.bindings.iter().map(|binding| &binding.slot))
            .collect();
        check(
            spec.comparison.is_none() && spec.path_sets.len() == 1,
            "scenario",
            "A scenario needs one path set and no comparison.",
        )?;
        for (at, row) in self.failover.iter().flatten().enumerate() {
            let path = format!("scenario.failover[{at}]");
            check(
                slots.contains(&row.slot),
                &path,
                "The failover slot is not bound.",
            )?;
            check(
                row.route_ids.iter().all(|id| routes.contains(id)),
                &path,
                "A failover route does not exist.",
            )?;
        }
        if let Some(training) = &self.training {
            check(
                matches!(self.rounds, ScenarioRounds::BackToBack {}),
                "scenario.training",
                "Training runs its steps back to back.",
            )?;
            // Round D1: a pipeline layout can show its pipeline as the workload.
            let pipelined = training.layouts.iter().any(|layout| layout.pipeline > 1);
            check(
                matches!(
                    spec.workload,
                    PathWorkload::AllReduce { .. }
                        | PathWorkload::AllGather { .. }
                        | PathWorkload::ReduceScatter { .. }
                ) || (pipelined && matches!(spec.workload, PathWorkload::Pipeline { .. })),
                "scenario.training",
                "A training source shows one collective as its workload.",
            )?;
            check(
                (1..=10_000_000_000_000).contains(&training.parameters.get())
                    && (1..=1_000_000_000).contains(&training.tokens_per_step.get())
                    && (1..=training.tokens_per_step.get())
                        .contains(&training.microbatch_tokens.get())
                    && training.activation_bytes_per_token.get() <= 1_099_511_627_776
                    && training.tensor_bytes_per_token.get() <= 1_099_511_627_776,
                "scenario.training",
                "The model, batch and byte sizes are outside their bounds.",
            )?;
            for (at, layout) in training.layouts.iter().enumerate() {
                let path = format!("scenario.training.layouts[{at}]");
                check(
                    layout
                        .gpus
                        .iter()
                        .chain(layout.spares.iter().flatten())
                        .all(|id| nodes.contains(id)),
                    &path,
                    "A layout GPU is not a node.",
                )?;
                check(
                    layout
                        .spares
                        .iter()
                        .flatten()
                        .all(|id| !layout.gpus.contains(id)),
                    &path,
                    "A spare cannot be a job GPU.",
                )?;
                let gpus = layout.tensor * layout.pipeline * layout.data;
                check(
                    gpus <= 1_048_576
                        && training.tokens_per_step.get() >= layout.data
                        && (training.data_bytes(layout) == 0) == layout.data_collective.is_none()
                        && (training.tensor_bytes(layout) == 0)
                            == layout.tensor_collective.is_none(),
                    &path,
                    "Each data or tensor group of two or more ranks needs exactly one collective.",
                )?;
                check(
                    training.data_bytes(layout) <= 1_099_511_627_776
                        && training.tensor_bytes(layout) <= 1_099_511_627_776,
                    &path,
                    "A collective exceeds 1 TiB.",
                )?;
                for collective in layout
                    .data_collective
                    .iter()
                    .chain(&layout.tensor_collective)
                {
                    check(
                        collective.participants.iter().all(|id| nodes.contains(id)),
                        &path,
                        "A collective participant is not a node.",
                    )?;
                }
            }
        }
        check(
            !matches!(self.rounds, ScenarioRounds::BackToBack {})
                || u8::from(self.training.is_some()) + u8::from(self.cache_lines.is_some()) == 1,
            "scenario.rounds",
            "Back-to-back rounds need one training or cache-line law.",
        )?;
        Ok(())
    }

    /// Round D1: the cache-line law, read and checked only by a grade.
    pub fn cache_line_law(&self) -> Result<Option<CacheLineSpec>, PathError> {
        self.cache_lines.as_ref().map(law::cache_lines).transpose()
    }
    /// Round D1: the quorum law, read and checked only by a grade.
    pub fn quorum_law(&self) -> Result<Option<QuorumSpec>, PathError> {
        self.quorum.as_ref().map(law::quorum).transpose()
    }
    /// Round D1: checks of the cache-line and quorum laws. A grade runs them
    /// before it uses a law.
    pub fn validate_laws(&self, spec: &PathSpec) -> Result<(), PathError> {
        let nodes: BTreeSet<_> = spec.nodes.iter().map(|node| &node.id).collect();
        let slots: BTreeSet<_> = spec
            .path_sets
            .iter()
            .flat_map(|set| set.bindings.iter().map(|binding| &binding.slot))
            .collect();
        for layout in self.training.iter().flat_map(|training| &training.layouts) {
            for collective in layout
                .data_collective
                .iter()
                .chain(&layout.tensor_collective)
                .filter(|collective| collective.groups.is_some())
            {
                // Groups are rings of the same size as a main ring, on design nodes.
                check(
                    matches!(collective.links, CollectiveLinks::Ring(_))
                        && collective.group_rings()?.iter().all(|(participants, _)| {
                            participants.iter().all(|id| nodes.contains(id))
                        }),
                    "scenario.training",
                    "Each group needs a ring of the same size on design nodes.",
                )?;
            }
        }
        if let Some(lines) = &self.cache_line_law()? {
            check(
                matches!(self.rounds, ScenarioRounds::BackToBack {}) && self.quorum.is_none(),
                "scenario.cacheLines",
                "A cache-line law runs alone with back-to-back rounds.",
            )?;
            check(
                lines.line_bytes.is_power_of_two()
                    && slots.contains(&lines.hit_slot)
                    && slots.contains(&lines.move_slot),
                "scenario.cacheLines",
                "The line size must be a power of two and both slots must be bound.",
            )?;
            check(
                lines.writers.iter().all(|row| nodes.contains(&row.node))
                    && lines.writers.iter().map(|row| row.writes).sum::<u64>() <= 20_000_000,
                "scenario.cacheLines.writers",
                "A writer needs a design node and all writes stay under 20,000,000.",
            )?;
            for (at, layout) in lines.layouts.iter().enumerate() {
                let placed: BTreeSet<_> = layout.placements.iter().map(|row| &row.writer).collect();
                let writers: BTreeSet<_> = lines.writers.iter().map(|row| &row.id).collect();
                check(
                    placed == writers
                        && layout
                            .placements
                            .iter()
                            .all(|row| row.node.as_ref().is_none_or(|id| nodes.contains(id))),
                    &format!("scenario.cacheLines.layouts[{at}]"),
                    "A layout places each writer once, on design nodes.",
                )?;
            }
        }
        if let Some(quorum) = &self.quorum_law()? {
            check(
                matches!(self.rounds, ScenarioRounds::Periodic { .. })
                    && self.training.is_none()
                    && self.cache_lines.is_none(),
                "scenario.quorum",
                "A quorum law runs alone with periodic rounds.",
            )?;
            let PathWorkload::Burst { sources } = &spec.workload else {
                return Err(PathError::at(
                    "scenario.quorum",
                    "A quorum law needs a burst workload.",
                ));
            };
            let single = |id: &PathId| {
                sources
                    .iter()
                    .any(|source| &source.id == id && source.count == 1)
            };
            let mut named: Vec<&PathId> = quorum.acks.iter().collect();
            for client in &quorum.clients {
                named.extend([&client.request, &client.reply]);
            }
            check(
                named.iter().all(|id| single(id))
                    && named.iter().collect::<BTreeSet<_>>().len() == named.len()
                    && quorum.needed as usize <= quorum.acks.len(),
                "scenario.quorum",
                "Each quorum source is one distinct burst message and needed is at most the acks.",
            )?;
        }
        Ok(())
    }
}

/// Round D1 law readers. A small hand reader keeps serde decoders for these
/// records out of the Path modules. The rules match the record attributes.
mod law {
    use super::{
        CacheLayout, CacheLineSpec, CachePlacement, CacheWriter, PathError, PathId, QuorumClient,
        QuorumSpec,
    };
    use serde_json::{Map, Value};

    fn bad(at: &str) -> PathError {
        PathError::at(at, "The law field is missing, unknown or out of bounds.")
    }
    fn object<'a>(
        value: &'a Value,
        keys: &[&str],
        at: &str,
    ) -> Result<&'a Map<String, Value>, PathError> {
        let map = value.as_object().ok_or_else(|| bad(at))?;
        if map.keys().all(|key| keys.contains(&key.as_str())) {
            Ok(map)
        } else {
            Err(bad(at))
        }
    }
    fn uint(
        map: &Map<String, Value>,
        key: &str,
        min: u64,
        max: u64,
        at: &str,
    ) -> Result<u64, PathError> {
        map.get(key)
            .and_then(Value::as_u64)
            .filter(|value| (min..=max).contains(value))
            .ok_or_else(|| bad(at))
    }
    fn id(value: Option<&Value>, at: &str) -> Result<PathId, PathError> {
        value
            .and_then(Value::as_str)
            .and_then(|text| PathId::new(text).ok())
            .ok_or_else(|| bad(at))
    }
    fn list<'a>(
        map: &'a Map<String, Value>,
        key: &str,
        min: usize,
        max: usize,
        at: &str,
    ) -> Result<&'a [Value], PathError> {
        map.get(key)
            .and_then(Value::as_array)
            .map(Vec::as_slice)
            .filter(|rows| (min..=max).contains(&rows.len()))
            .ok_or_else(|| bad(at))
    }
    fn unique<T, K: PartialEq>(
        rows: &[T],
        key: impl Fn(&T) -> &K,
        at: &str,
    ) -> Result<(), PathError> {
        for (index, row) in rows.iter().enumerate() {
            if rows[..index].iter().any(|other| key(other) == key(row)) {
                return Err(bad(at));
            }
        }
        Ok(())
    }

    pub(super) fn cache_lines(value: &Value) -> Result<CacheLineSpec, PathError> {
        let at = "scenario.cacheLines";
        let map = object(
            value,
            &["lineBytes", "hitSlot", "moveSlot", "writers", "layouts"],
            at,
        )?;
        let mut writers = Vec::new();
        for row in list(map, "writers", 1, 16, at)? {
            let row = object(row, &["id", "node", "writes"], at)?;
            writers.push(CacheWriter {
                id: id(row.get("id"), at)?,
                node: id(row.get("node"), at)?,
                writes: uint(row, "writes", 1, 10_000_000, at)?,
            });
        }
        unique(&writers, |row| &row.id, at)?;
        let mut layouts = Vec::new();
        for row in list(map, "layouts", 1, 16, at)? {
            let row = object(row, &["id", "placements"], at)?;
            let mut placements = Vec::new();
            for place in list(row, "placements", 1, 16, at)? {
                let place = object(place, &["writer", "offsetBytes", "node"], at)?;
                placements.push(CachePlacement {
                    writer: id(place.get("writer"), at)?,
                    offset_bytes: uint(place, "offsetBytes", 0, 1_073_741_824, at)?,
                    node: place
                        .get("node")
                        .map(|node| id(Some(node), at))
                        .transpose()?,
                });
            }
            unique(&placements, |row| &row.writer, at)?;
            layouts.push(CacheLayout {
                id: id(row.get("id"), at)?,
                placements,
            });
        }
        unique(&layouts, |row| &row.id, at)?;
        Ok(CacheLineSpec {
            line_bytes: uint(map, "lineBytes", 8, 4096, at)?,
            hit_slot: id(map.get("hitSlot"), at)?,
            move_slot: id(map.get("moveSlot"), at)?,
            writers,
            layouts,
        })
    }

    pub(super) fn quorum(value: &Value) -> Result<QuorumSpec, PathError> {
        let at = "scenario.quorum";
        let map = object(value, &["acks", "needed", "clients"], at)?;
        let acks = list(map, "acks", 1, 16, at)?
            .iter()
            .map(|row| id(Some(row), at))
            .collect::<Result<Vec<_>, _>>()?;
        unique(&acks, |row| row, at)?;
        let mut clients = Vec::new();
        if map.contains_key("clients") {
            for row in list(map, "clients", 0, 16, at)? {
                let row = object(row, &["request", "reply"], at)?;
                clients.push(QuorumClient {
                    request: id(row.get("request"), at)?,
                    reply: id(row.get("reply"), at)?,
                });
            }
        }
        Ok(QuorumSpec {
            acks,
            needed: uint(map, "needed", 1, 16, at)?,
            clients,
        })
    }
}
