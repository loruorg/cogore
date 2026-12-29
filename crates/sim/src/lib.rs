//! Deterministic simulation contracts. The engine has no I/O or wall clock.
#[cfg(feature = "labs")]
use cogore_content::{EthernetForward, HardwareProfile, Medium, PhysicsCatalog};

mod access;
pub mod backup;
mod billing;
pub mod board_check;
mod bots;
pub mod cache;
mod canonical_hash;
mod chain;
mod client;
mod control;
mod delivery;
pub mod derived;
mod destination;
mod engine;
mod events;
mod ext;
mod extended;
mod flow;
pub mod fluid;
pub mod gauge;
pub mod geo;
pub mod hist;
mod hosting;
mod ids;
mod integrity;
mod invalidation;
mod key_placement;
#[cfg(feature = "labs")]
mod lab_report;
#[cfg(feature = "labs")]
pub mod labs;
mod lake;
mod llm;
pub mod log_state;
mod model;
mod monitoring;
mod network;
pub mod physical_timing;
mod physical_version;
mod power_domains;
mod puzzle;
mod quality;
mod queue_merge;
mod queue_ranges;
mod queue_scan;
mod queue_state;
#[cfg(feature = "labs")]
mod raft_board;
pub mod replay;
#[cfg(feature = "replay-state")]
#[doc(hidden)]
pub mod replay_codec;
#[cfg(feature = "replay-state")]
#[doc(hidden)]
pub mod replay_fields;
pub mod replication;
pub mod report;
pub mod resources;
pub mod retention;
pub mod rng;
mod rollout;
mod route_rules;
mod routing;
mod runtime;
pub mod saga;
pub mod scheduler;
pub mod session;
mod sessions;
mod storage;
pub use engine::{Engine, ReplayPlan, SimError, Simulator, run, verify, visual};
pub use ext::blocks as ext_blocks;
/// This build simulates the rarely used level blocks (see `ext.rs`).
pub const EXTENDED: bool = ext::ON;

use cogore_content::{
    ParValues,
    board::BoardSnapshot,
    spec::{BoardCheckpoint, LabSpec, LevelSpec, PlayerAnswer},
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

pub use cogore_content::seed as seed_string;
pub use report::{CauseStep, TestReport, Verdict};

pub const SIM_VERSION: &str = "1.1.0";

/// A canonical board in its hashed form: catalog props added after the first
/// release are left out at their default value, so old board hashes stay.
pub fn hashed_board(board: &BoardSnapshot) -> BoardSnapshot {
    canonical_hash::legacy_board(board).into_owned()
}

/// The lazy lab WASM module uses the same report path as native verification.
/// This entry point does not include the general engine in the lab module.
#[cfg(feature = "labs")]
pub fn run_lab_with_prices(
    input: &SimInput,
    prices: cogore_content::PriceTable,
) -> Result<SimOutput, SimError> {
    let mut data = (*resources::Resources::builtin()).clone();
    data.prices = prices;
    lab_report::run(input, &data)
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct SimInput {
    pub level: LevelSpec,
    pub board: BoardSnapshot,
    #[serde(with = "seed_string")]
    #[schemars(schema_with = "cogore_content::seed::schema")]
    #[ts(type = "string")]
    pub seed: u64,
    #[serde(default)]
    pub options: SimOptions,
    #[serde(default)]
    pub answer: Option<PlayerAnswer>,
    #[serde(default)]
    pub checkpoints: Vec<BoardCheckpoint>,
    /// Player settings for a lab. The engine validates them against the level's fixed data.
    #[serde(default)]
    pub lab: Option<LabSpec>,
    /// Trusted reference metrics from the content pack, never from a ranked API submission.
    #[serde(default)]
    pub par: Option<ParValues>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(default, rename_all = "camelCase")]
pub struct SimOptions {
    /// Free-board validation. Server verification must leave this false.
    pub sandbox: bool,
    pub samples_per_class: u16,
    pub visual: bool,
    pub visual_budget: VisualBudget,
    pub stop_on_fail: bool,
    pub timeline: bool,
    pub edits: Option<u32>,
    pub hint_tier: u8,
}

impl Default for SimOptions {
    fn default() -> Self {
        Self {
            sandbox: false,
            samples_per_class: 48,
            visual: false,
            visual_budget: VisualBudget::default(),
            stop_on_fail: false,
            timeline: true,
            edits: None,
            hint_tier: 0,
        }
    }
}

impl SimOptions {
    /// Display settings never change the physical report identity. Keep the
    /// default wire values so existing non-visual run hashes stay unchanged.
    pub(crate) fn normalize_display_for_hash(&mut self) {
        self.visual = false;
        self.visual_budget = VisualBudget::default();
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(default, rename_all = "camelCase")]
pub struct VisualBudget {
    pub per_connection_per_second: u16,
    pub global_per_second: u16,
}

impl Default for VisualBudget {
    fn default() -> Self {
        Self {
            per_connection_per_second: 24,
            global_per_second: 1_200,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct SimOutput {
    pub report: TestReport,
    pub timeline: Timeline,
    pub postmortem: Vec<CauseStep>,
    pub visual: Option<VisualStream>,
    pub hash: [u8; 32],
}

/// Bounded browser result. Historical frames remain in the native replay host.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct SimOutputSummary {
    pub report: TestReport,
    pub timeline: TimelineMetadata,
    pub final_frame: Option<FrameSnapshot>,
    pub postmortem: Vec<CauseStep>,
    pub hash: [u8; 32],
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct TimelineMetadata {
    pub tick_seconds: f64,
    pub part_ids: Vec<String>,
    pub connection_ids: Vec<String>,
    pub class_ids: Vec<String>,
    pub completed_ticks: u32,
    pub frame_count: u32,
}

impl SimOutput {
    /// For lab results and native export adapters. Engine summaries use the
    /// actual final frame, including a tick after the last stored keyframe.
    pub fn into_summary(self) -> SimOutputSummary {
        SimOutputSummary {
            timeline: TimelineMetadata {
                tick_seconds: self.timeline.tick_seconds,
                part_ids: self.timeline.part_ids,
                connection_ids: self.timeline.connection_ids,
                class_ids: self.timeline.class_ids,
                completed_ticks: self.report.ticks_completed,
                frame_count: self.timeline.frames.len() as u32,
            },
            final_frame: self.timeline.frames.last().cloned(),
            report: self.report,
            postmortem: self.postmortem,
            hash: self.hash,
        }
    }
}

/// The id lists define the order of entries in each frame.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct Timeline {
    pub tick_seconds: f64,
    pub part_ids: Vec<String>,
    pub connection_ids: Vec<String>,
    pub class_ids: Vec<String>,
    pub frames: Vec<FrameSnapshot>,
    pub keyframe_ticks: Vec<u32>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct FrameSnapshot {
    pub tick: u32,
    pub parts: Vec<PartGauge>,
    pub connections: Vec<ConnectionGauge>,
    pub classes: Vec<ClassGauge>,
    pub targets: Vec<report::TargetResult>,
    pub correctness: report::Correctness,
    pub cost_usd_month: f64,
}

/// Fractions use 0..255. Queue length is clamped to 65535 for display only.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct PartGauge {
    pub cpu: u8,
    pub ram: u8,
    pub disk: u8,
    pub queue: u16,
    pub err: u8,
    pub state: PartState,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
#[repr(u8)]
pub enum PartState {
    #[default]
    Ready = 0,
    Busy = 1,
    Saturated = 2,
    Failed = 3,
    Starting = 4,
    BreakerOpen = 5,
    HalfOpen = 6,
}

/// Display-only latency: round(256 * log2(1 + nanoseconds)), clamped to u16.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConnectionGauge {
    pub util: u8,
    pub latency_log2: u16,
    pub queue: u16,
    pub cut: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct ClassGauge {
    pub rate: f64,
    pub served_rate: f64,
    pub error_rate: f64,
    pub p50_ms: f64,
    pub p99_ms: f64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct VisualStream {
    pub pulses: Vec<PulseSpawn>,
    pub densities: Vec<StreamDensity>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct PulseSpawn {
    pub connection: u16,
    pub tick: u32,
    pub t0: f64,
    pub speed: f64,
    pub class: u16,
    pub size: u8,
    pub outcome: PulseOutcome,
    pub kind: PulseKind,
    /// Trace fraction, value / 255. Flag bit 0 enables the turn.
    pub turn: u8,
    pub dir: PulseDirection,
    /// Bit 0: turn; bit 1: replica copy; bit 2: retry relaunch.
    pub flags: u8,
    /// Absolute simulation seconds, including real backoff and jitter.
    pub relaunch_at: Option<f64>,
    pub replica_lag_ms: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
#[repr(u8)]
pub enum PulseOutcome {
    Ok = 0,
    Retry = 1,
    Error = 2,
    Dropped = 3,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
#[repr(u8)]
pub enum PulseKind {
    #[default]
    Read = 0,
    Write = 1,
    Stream = 2,
    Event = 3,
    Token = 4,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
#[repr(u8)]
pub enum PulseDirection {
    #[default]
    Request = 0,
    Response = 1,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct StreamDensity {
    pub tick: u32,
    pub connection: u16,
    pub class: u16,
    pub density: u8,
    pub outcome: PulseOutcome,
    pub kind: PulseKind,
    pub dir: PulseDirection,
    pub rate: f64,
    pub flags: u8,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct BoardCheck {
    pub valid: bool,
    pub cost_usd_month: f64,
    pub limits: Vec<report::LimitResult>,
    pub issues: Vec<BoardIssue>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct BoardIssue {
    pub code: String,
    pub severity: IssueSeverity,
    pub node_id: Option<String>,
    pub connection_id: Option<String>,
    pub text_key: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub enum IssueSeverity {
    Warning,
    Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "lowercase")]
pub enum LabKind {
    #[serde(rename = "workQueue")]
    WorkQueue,
    Tx,
    Raft,
    Clock,
}

/// These states keep lab replay data independent of display labels.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct LabResult {
    pub kind: LabKind,
    pub steps: Vec<LabStep>,
    pub anomalies: Vec<LabAnomaly>,
    pub metrics: LabMetrics,
    pub complete: bool,
    pub pass: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct LabStep {
    pub step: u32,
    pub time_ms: f64,
    pub actor: String,
    pub action: String,
    pub text_key: String,
    pub state: std::collections::BTreeMap<String, LabValue>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(untagged)]
pub enum LabValue {
    Text(String),
    Number(f64),
    Flag(bool),
    Null,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct LabAnomaly {
    pub kind: LabAnomalyKind,
    pub step: u32,
    pub actors: Vec<String>,
    pub text_key: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub enum LabAnomalyKind {
    DirtyRead,
    NonRepeatableRead,
    LostUpdate,
    WriteSkew,
    Phantom,
    SplitVote,
    StaleLeaderWrite,
    LostEntry,
    ClockConflict,
    LostWrite,
    #[serde(rename = "invariant_violation")]
    InvariantViolation,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct LabMetrics {
    pub committed_transactions: u32,
    pub aborted_transactions: u32,
    pub split_votes: u32,
    pub election_time_ms: Option<f64>,
    pub committed_entries: u32,
    pub lost_entries: u32,
    pub stale_leader_writes: u32,
    pub conflicts: u32,
    pub lost_writes: u32,
}
