use crate::board::{BoardSnapshot, Properties, one, yes};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use ts_rs::TS;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "lowercase")]
pub enum LevelType {
    Build,
    Fix,
    Tune,
    Estimate,
    Order,
    Choose,
    Survive,
}

#[derive(Clone, Debug, Serialize, JsonSchema, TS)]
#[serde(tag = "type", rename_all = "lowercase", deny_unknown_fields)]
pub enum PlayerAnswer {
    Estimate { value: f64, unit: String },
    Order { steps: Vec<String> },
    Choose { option: String },
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BoardCheckpoint {
    pub tick: u32,
    pub board: BoardSnapshot,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "lowercase")]
pub enum World {
    Signal,
    Wire,
    Cache,
    Store,
    Scale,
    Queue,
    Quorum,
    Guard,
    Lock,
    Watch,
    Pixel,
    Model,
    Agent,
    Chain,
    Flow,
    Metal,
    Fabric,
    Light,
}
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LevelSpec {
    pub id: String,
    pub slug: String,
    pub world: World,
    #[serde(default, skip_serializing_if = "crate::Span::is_region")]
    pub span: crate::Span,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "crate::link_physics::present"
    )]
    #[schemars(with = "crate::GeoMode")]
    #[ts(optional)]
    pub geo: Option<crate::GeoMode>,
    #[schemars(range(min = 1))]
    pub order: u32,
    #[serde(rename = "type")]
    pub level_type: LevelType,
    #[schemars(range(min = 1, max = 5))]
    pub difficulty: u8,
    #[schemars(length(min = 1, max = 3))]
    pub concepts: Vec<String>,
    pub price_table: String,
    pub sim_version: String,
    #[serde(with = "crate::seed")]
    #[schemars(schema_with = "crate::seed::schema")]
    #[ts(type = "string")]
    pub seed: u64,
    pub time: TimeSpec,
    pub traffic: Traffic,
    pub limits: Limits,
    pub targets: Vec<Target>,
    #[serde(default)]
    pub events: Vec<Event>,
    pub given: BoardSnapshot,
    /// An authored list of editable settings. None keeps existing Tune behavior.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional = nullable)]
    pub tune_controls: Option<crate::TuneControls>,
    /// Fixed apply delay for each indexed replica in a given database group.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    #[schemars(schema_with = "crate::replication_timing_schema")]
    pub replication_timing: BTreeMap<String, crate::ReplicaTiming>,
    /// Fixed obligations for traffic classes that must use separate worker pools.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[schemars(length(max = 6))]
    pub isolation_rules: Vec<crate::IsolationRule>,
    /// Round trip times between region pairs. A link with automatic latency
    /// between two listed regions uses this time in place of the continent
    /// range. Empty keeps every existing result.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[schemars(length(max = 28))]
    pub region_rtt: Vec<RegionRtt>,
    pub stars: Stars,
    pub reference: BoardReference,
    pub naive: BoardReference,
    #[serde(default)]
    pub alternatives: Vec<BoardReference>,
    #[serde(default)]
    pub lab: Option<LabSpec>,
    #[serde(default)]
    pub estimate: Option<EstimatePuzzle>,
    #[serde(default)]
    pub order_puzzle: Option<OrderPuzzle>,
    #[serde(default)]
    pub choose: Option<ChoosePuzzle>,
    #[serde(default)]
    pub survive: Option<SurviveSpec>,
}
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TimeSpec {
    #[schemars(range(min = 1, max = 864000))]
    pub ticks: u32,
    #[schemars(range(min = 0.001, max = 86400))]
    pub tick_seconds: f64,
}
impl Default for TimeSpec {
    fn default() -> Self {
        Self {
            ticks: 600,
            tick_seconds: 0.1,
        }
    }
}
#[derive(Clone, Debug, Default, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Traffic {
    pub classes: Vec<TrafficClass>,
    pub primary_class: String,
}
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TrafficClass {
    pub id: String,
    /// Fixed data identity shared by writer and reader classes; absent means id.
    #[serde(default)]
    #[schemars(
        length(min = 1, max = 64),
        regex(pattern = "^[a-z0-9]+(?:-[a-z0-9]+)*$")
    )]
    pub dataset: Option<String>,
    pub from: String,
    pub rate: Rate,
    #[ts(type = "number")]
    pub req_bytes: u64,
    #[ts(type = "number")]
    pub resp_bytes: u64,
    pub read_ratio: f64,
    /// The complete response contains data that is private to the caller.
    #[serde(default)]
    pub personalized: bool,
    /// Fixed storage operation and data population for this request class.
    #[serde(default)]
    pub query: Option<QuerySpec>,
    /// Fixed retention and maximum aggregation interval for stored points.
    #[serde(default)]
    pub retention: Option<RetentionSpec>,
    /// Fixed task count and execution facts; independent of traffic scaling.
    #[serde(default)]
    pub jobs: Option<JobSpec>,
    /// Fixed forward and compensation targets for an ordered business task.
    #[serde(default)]
    pub saga: Option<SagaSpec>,
    /// Fixed sink parts that must each complete this class's event effect.
    #[serde(default)]
    #[schemars(length(max = 500), extend("uniqueItems" = true))]
    pub destinations: Vec<String>,
    #[serde(default)]
    pub keys: Option<KeyDistribution>,
    #[serde(default)]
    pub priority: u8,
    #[serde(default)]
    pub input_tokens: u32,
    #[serde(default)]
    pub output_tokens: u32,
    /// Fixed ground truth for quality metrics. Absent keeps every existing result.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub labels: Option<LabelSpec>,
    /// HTTP path of the requests, such as "/images/a.jpg". An L7 balancer that
    /// ends TLS can route by its prefix. Absent keeps every existing result.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(length(min = 1, max = 200), regex(pattern = "^/"))]
    #[ts(optional)]
    pub path: Option<String>,
    /// Fixed SLO, alert rules, real incidents and probe facts for this class.
    /// Absent keeps every existing result.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub monitoring: Option<MonitoringSpec>,
    /// The part that each request asks for, such as a URL host. A request
    /// takes only links that can reach this part and ends there. This is not
    /// `destinations` (named delivery sinks). Absent keeps every existing result.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(length(min = 1, max = 32))]
    #[ts(optional)]
    pub destination: Option<String>,
    /// LLM serving facts: first token time, held workers, prompt cache and
    /// router fallbacks. Absent keeps every existing result.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub llm: Option<LlmSpec>,
    /// Voice turn facts: streaming stages, time to first audio and barge-in.
    /// Absent keeps every existing result.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub voice: Option<VoiceSpec>,
    /// Chain facts: reads, fee market, reorgs, custody and price feeds.
    /// Absent keeps every existing result.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub chain: Option<ChainSpec>,
    /// End-to-end key facts: one-time prekeys and key holders.
    /// Absent keeps every existing result.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub e2e: Option<E2eSpec>,
    /// Client device facts: per-user link speed, device time, image resize,
    /// feed scroll and update conflation. Absent keeps every existing result.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub client: Option<ClientSpec>,
    /// Stream event facts: late events, a schema change and bad batches.
    /// Absent keeps every existing result.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub stream: Option<StreamSpec>,
    /// Each write is a durable commit: a SQL database flushes its log (one
    /// fsync) before it answers. The groupCommitMs prop lets one flush carry
    /// the commits of a time window. False keeps every existing result.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub durable_commits: bool,
    /// The requests come from bots. A bot check (sec.bot) blocks its
    /// blockRate share of bot requests and its falsePositiveRate share of
    /// other requests. False in every class keeps every existing result.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub automated: bool,
    /// User sessions: a balancer with stickySessions sends the requests of a
    /// session to its home node. Absent keeps every existing result.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub sessions: Option<SessionSpec>,
    /// Table scan facts of a query class: the table size, the share that one
    /// query needs and the files that writers make. Absent keeps every
    /// existing result.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub table: Option<TableSpec>,
    /// Top-K report facts of an event class: the K most frequent keys over a
    /// window. Absent keeps every existing result.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub top_k: Option<TopKSpec>,
    /// Each request mints one id at the first service on its path (the
    /// service prop idScheme). Absent keeps every existing result.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub ids: Option<IdSpec>,
    /// Each request claims a unique handle. Absent keeps every existing result.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub claims: Option<ClaimSpec>,
}
/// Table scan facts for one query class.
#[derive(Clone, Debug, PartialEq, JsonSchema, TS)]
#[cfg_attr(feature = "ext", derive(Serialize, Deserialize))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TableSpec {
    /// Table size in GB.
    #[schemars(range(min = 0.001, max = 1e9))]
    pub gb: f64,
    /// Share of the table that one query needs when partitions and file
    /// statistics are known.
    #[serde(default = "crate::board::one")]
    #[schemars(range(min = 0.0, max = 1.0))]
    pub read_share: f64,
    /// Size of the files that the writers make, in MB.
    #[serde(default = "default_file_mb")]
    #[schemars(range(min = 0.001, max = 100000.0))]
    pub file_mb: f64,
    /// Time to open one file, in ms.
    #[serde(default = "default_open_ms")]
    #[schemars(range(min = 0.0, max = 10000.0))]
    pub open_ms: f64,
}
fn default_file_mb() -> f64 {
    128.0
}
fn default_open_ms() -> f64 {
    2.0
}
/// Top-K report facts for one event class.
#[derive(Clone, Debug, PartialEq, JsonSchema, TS)]
#[cfg_attr(feature = "ext", derive(Serialize, Deserialize))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TopKSpec {
    /// Report size: the K most frequent keys.
    #[schemars(range(min = 1, max = 100000))]
    pub k: u32,
    /// Report window in seconds.
    #[serde(default = "default_top_window")]
    #[schemars(range(min = 1.0, max = 2592000.0))]
    pub window_s: f64,
}
fn default_top_window() -> f64 {
    3600.0
}
/// Id facts for one class.
#[derive(Clone, Debug, PartialEq, JsonSchema, TS)]
#[cfg_attr(feature = "ext", derive(Serialize, Deserialize))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct IdSpec {
    /// Clock offset of the nodes that serve this class, in ms.
    #[serde(default)]
    #[schemars(range(min = -3600000.0, max = 3600000.0))]
    pub skew_ms: f64,
    /// Ids in one leased block.
    #[serde(default = "default_id_block")]
    #[schemars(range(min = 1.0, max = 1e9))]
    pub block_size: f64,
}
fn default_id_block() -> f64 {
    1000.0
}
/// Handle claim facts for one class.
#[derive(Clone, Debug, PartialEq, JsonSchema, TS)]
#[cfg_attr(feature = "ext", derive(Serialize, Deserialize))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ClaimSpec {
    /// Handles that users try to claim.
    #[schemars(range(min = 1.0, max = 1e12))]
    pub handles: f64,
}
/// Round trip time between two regions, in ms.
#[derive(Clone, Debug, PartialEq, JsonSchema, TS)]
#[cfg_attr(feature = "ext", derive(Serialize, Deserialize))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RegionRtt {
    pub a: crate::RegionId,
    pub b: crate::RegionId,
    #[schemars(range(min = 0.0, max = 10000.0))]
    pub ms: f64,
}
/// Session facts for one class.
#[derive(Clone, Debug, PartialEq, JsonSchema, TS)]
#[cfg_attr(feature = "ext", derive(Serialize, Deserialize))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionSpec {
    /// Share of requests that belong to a session that already has a home node.
    #[serde(default = "default_session_share")]
    #[schemars(range(min = 0.0, max = 1.0))]
    pub share: f64,
    /// Mean session length in seconds. New sessions replace old ones at this pace.
    #[serde(default = "default_session_seconds")]
    #[schemars(range(min = 1.0))]
    pub seconds: f64,
}
fn default_session_share() -> f64 {
    0.9
}
fn default_session_seconds() -> f64 {
    1800.0
}
/// Stream event facts for one class.
#[derive(Clone, Debug, Default, PartialEq, JsonSchema, TS)]
#[cfg_attr(feature = "ext", derive(Serialize, Deserialize))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StreamSpec {
    /// Shares of events that arrive late by a delay.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[schemars(length(max = 16))]
    pub late: Vec<LateShare>,
    /// From this time, events carry a new field that an incompatible stream processor rejects.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 0.0))]
    #[ts(optional)]
    pub schema_change_at: Option<f64>,
    /// Time ranges with bad records.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[schemars(length(max = 16))]
    pub bad_batches: Vec<BadBatch>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LateShare {
    /// Event time delay in seconds.
    #[schemars(range(min = 0.0))]
    pub delay_s: f64,
    #[schemars(range(min = 0.0, max = 1.0))]
    pub share: f64,
}
fn default_bad_share() -> f64 {
    1.0
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BadBatch {
    #[schemars(range(min = 0.0))]
    pub at: f64,
    #[schemars(range(min = 0.0))]
    pub duration: f64,
    /// Share of the records in the range that are bad.
    #[serde(default = "default_bad_share")]
    #[schemars(range(min = 0.0, max = 1.0))]
    pub share: f64,
}
/// LLM serving facts for one class.
#[derive(Clone, Debug, Default, PartialEq, JsonSchema, TS)]
#[cfg_attr(feature = "ext", derive(Serialize, Deserialize))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LlmSpec {
    /// Share of input tokens that is a shared prompt prefix. A prompt cache
    /// (promptCacheRatio, prefixCacheRatio) can serve only this share.
    #[serde(default)]
    #[schemars(range(min = 0.0, max = 1.0))]
    pub prefix_share: f64,
}
fn default_chunk_share() -> f64 {
    0.1
}
fn default_barge_at() -> f64 {
    0.5
}
/// Voice turn facts for one class.
#[derive(Clone, Debug, PartialEq, JsonSchema, TS)]
#[cfg_attr(feature = "ext", derive(Serialize, Deserialize))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct VoiceSpec {
    /// Share of a streaming stage's own time before its first output chunk.
    #[serde(default = "default_chunk_share")]
    #[schemars(range(min = 0.001, max = 1.0))]
    pub chunk_share: f64,
    /// Present: some users speak while the agent answers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub barge_in: Option<BargeIn>,
}
/// Users who interrupt the spoken answer.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BargeIn {
    /// Share of turns that the user interrupts.
    #[schemars(range(min = 0.0, max = 1.0))]
    pub share: f64,
    /// Share of the answer that has played when the user speaks.
    #[serde(default = "default_barge_at")]
    #[schemars(range(min = 0.0, max = 1.0))]
    pub at: f64,
}
fn default_read_cpu_ms() -> f64 {
    0.3
}
fn default_read_ms() -> f64 {
    2.0
}
fn default_signature_share() -> f64 {
    0.3
}
/// Chain facts for one class.
#[derive(Clone, Debug, PartialEq, JsonSchema, TS)]
#[cfg_attr(feature = "ext", derive(Serialize, Deserialize))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChainSpec {
    /// CPU ms of one read call (balance or state read) on a chain node.
    #[serde(default = "default_read_cpu_ms")]
    #[schemars(range(min = 0.001, max = 60000.0))]
    pub read_cpu_ms: f64,
    /// Latency ms of one read call on a chain node.
    #[serde(default = "default_read_ms")]
    #[schemars(range(min = 0.0, max = 60000.0))]
    pub read_ms: f64,
    /// Present: other users compete for block space with fee bids.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub market: Option<FeeMarket>,
    /// Extra fee share for each extra on-chain signature of a multisig wallet.
    #[serde(default = "default_signature_share")]
    #[schemars(range(min = 0.0, max = 10.0))]
    pub signature_share: f64,
    /// Reorgs: at each time the chain drops its newest blocks.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[schemars(length(max = 16))]
    pub reorgs: Vec<ReorgSpec>,
    /// Present: withdrawals move customer funds out of wallet parts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub custody: Option<CustodySpec>,
    /// Present: reads return a price from feed parts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub price_feed: Option<PriceFeedSpec>,
}
fn default_fee_sigma() -> f64 {
    0.5
}
fn default_fee_usd() -> f64 {
    1.0
}
/// Competing transactions and their fee bids.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FeeMarket {
    /// Steps of other demand. Each point holds until the next one.
    #[schemars(length(min = 1, max = 64))]
    pub points: Vec<FeePoint>,
    /// Spread of other bids (lognormal sigma around the median fee).
    #[serde(default = "default_fee_sigma")]
    #[schemars(range(min = 0.01, max = 3.0))]
    pub fee_sigma: f64,
    /// USD for one fee unit (the feeBid prop is in fee units).
    #[serde(default = "default_fee_usd")]
    #[schemars(range(min = 0.0))]
    pub fee_usd: f64,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FeePoint {
    #[schemars(range(min = 0.0))]
    pub at: f64,
    /// Other transactions per second that want block space.
    #[schemars(range(min = 0.0))]
    pub demand_tx_s: f64,
    /// Median fee bid of the other transactions, in fee units.
    #[schemars(range(min = 0.0))]
    pub median_fee: f64,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReorgSpec {
    #[schemars(range(min = 0.0))]
    pub at: f64,
    /// Number of newest blocks that the reorg removes.
    #[schemars(range(min = 1, max = 100))]
    pub depth: u32,
}
fn default_refill_seconds() -> f64 {
    3600.0
}
/// Customer funds that withdrawals move out of wallet parts.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CustodySpec {
    /// All customer funds in custody.
    #[schemars(range(min = 0.0))]
    pub funds_usd: f64,
    /// Amount of one withdrawal of this class.
    #[schemars(range(min = 0.0))]
    pub amount_usd: f64,
    /// Seconds from a hot wallet refill request to the funds from cold storage.
    #[serde(default = "default_refill_seconds")]
    #[schemars(range(min = 0.0))]
    pub refill_seconds: f64,
    /// Yearly compromise chance of one key by wallet part type. Absent types use the defaults.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub compromise: BTreeMap<String, f64>,
}
fn default_price_drift() -> f64 {
    0.0002
}
fn default_max_age_s() -> f64 {
    60.0
}
/// A price that feed parts publish and an aggregator reads.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PriceFeedSpec {
    /// Share that the true price moves up each second.
    #[serde(default = "default_price_drift")]
    #[schemars(range(min = 0.0, max = 1.0))]
    pub drift_per_s: f64,
    /// An aggregator drops a feed value older than this.
    #[serde(default = "default_max_age_s")]
    #[schemars(range(min = 0.0))]
    pub max_age_s: f64,
    /// Feed faults: a wrong value (bias) or a stopped feed.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[schemars(length(max = 32))]
    pub faults: Vec<FeedFault>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FeedFault {
    #[schemars(range(min = 0.0))]
    pub at: f64,
    /// The feed part.
    #[schemars(length(min = 1, max = 64))]
    pub part: String,
    /// Absent: until the end of the run.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 0.0))]
    #[ts(optional)]
    pub duration: Option<f64>,
    /// Share that the feed value is off, such as 0.05.
    #[serde(default)]
    #[schemars(range(min = -1.0, max = 10.0))]
    pub bias: f64,
    /// True: the feed stops updating and keeps its last value.
    #[serde(default)]
    pub stop: bool,
}
/// End-to-end key facts for one class.
#[derive(Clone, Debug, Default, PartialEq, JsonSchema, TS)]
#[cfg_attr(feature = "ext", derive(Serialize, Deserialize))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct E2eSpec {
    /// Present: each request starts a session that takes one one-time prekey
    /// of the recipient device (the class keys are the devices).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub prekeys: Option<PrekeySpec>,
    /// True: the class carries data that only the user may read. keyHolders
    /// counts the server key parts on its path.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub private: bool,
    /// True: the requests carry no valid signed link. A store.object with
    /// signedUrls rejects them.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub unsigned: bool,
}
fn default_refill_per_hour() -> f64 {
    1.0
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PrekeySpec {
    /// One-time prekeys that one device uploads each hour.
    #[serde(default = "default_refill_per_hour")]
    #[schemars(range(min = 0.0))]
    pub refill_per_hour: f64,
}
fn default_resize_factor() -> f64 {
    1.0
}
/// Client device facts for one class.
#[derive(Clone, Debug, PartialEq, JsonSchema, TS)]
#[cfg_attr(feature = "ext", derive(Serialize, Deserialize))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ClientSpec {
    /// Download speed of one user. The response transfer time adds to latency.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 0.001))]
    #[ts(optional)]
    pub downlink_mbps: Option<f64>,
    /// Upload speed of one user. The request transfer time adds to latency.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 0.001))]
    #[ts(optional)]
    pub uplink_mbps: Option<f64>,
    /// Device CPU ms for each MB of response (parse and run).
    #[serde(default)]
    #[schemars(range(min = 0.0))]
    pub device_ms_per_mb: f64,
    /// Response bytes after an image resize at a CDN with imageResize, as a share.
    #[serde(default = "default_resize_factor")]
    #[schemars(range(min = 0.001, max = 1.0))]
    pub resize_factor: f64,
    /// Present: users scroll a feed page by page while new items arrive.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub scroll: Option<ScrollSpec>,
    /// Present: each request is an update of one key that a gateway pushes to subscribers.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub conflation: Option<ConflationSpec>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ScrollSpec {
    /// Seconds a user reads one page before the next page request.
    #[schemars(range(min = 0.001))]
    pub page_seconds: f64,
    /// New items per second that go to the top of the feed.
    #[schemars(range(min = 0.0))]
    pub inserts_per_s: f64,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConflationSpec {
    /// Keys that the updates spread over (the class keys when absent).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 1))]
    #[ts(optional, type = "number")]
    pub keys: Option<u64>,
    /// A conflating gateway sends at most one update for each key and subscriber in this time.
    #[schemars(range(min = 0.001))]
    pub interval_s: f64,
}
fn default_slo() -> f64 {
    0.999
}
fn default_probe_failures() -> u32 {
    2
}
fn default_probe_timeout_ms() -> f64 {
    10_000.0
}
/// Alert rules that an obs.alerts part runs, real incidents for page truth,
/// and the probe facts that an obs.synthetic part uses for this class.
#[derive(Clone, Debug, PartialEq, JsonSchema, TS)]
#[cfg_attr(feature = "ext", derive(Serialize, Deserialize))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MonitoringSpec {
    /// Share of good requests that the SLO promises. Burn rate 1 spends the
    /// error budget (1 - slo) exactly over the SLO period.
    #[serde(default = "default_slo")]
    #[schemars(range(min = 0.5, max = 0.99999))]
    pub slo: f64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[schemars(length(max = 16))]
    pub rules: Vec<AlertRule>,
    /// Time ranges of real incidents. A page in a range is true; any other page is false.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[schemars(length(max = 64))]
    pub incidents: Vec<Incident>,
    /// Present: each obs.synthetic part probes this class on each of its links.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub probe: Option<ProbeSpec>,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub enum AlertMetric {
    /// Failed requests over all requests in the window.
    #[default]
    ErrorRate,
    /// The p99 latency in ms of the newest tick in the window.
    P99,
}
/// One alert rule. With burnRate, the rule fires when the error rate over both
/// windows is above burnRate x (1 - slo). With no burnRate, it fires when the
/// window value is above threshold. Each start of firing is one page.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AlertRule {
    #[schemars(length(min = 1, max = 64))]
    pub id: String,
    #[serde(default)]
    pub metric: AlertMetric,
    /// Error rate (0 to 1) or p99 ms for a rule with no burnRate.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 0.0))]
    #[ts(optional)]
    pub threshold: Option<f64>,
    /// Multiple of the error budget rate, such as 14.4.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 0.0))]
    #[ts(optional)]
    pub burn_rate: Option<f64>,
    /// Long window in seconds.
    #[schemars(range(min = 0.0))]
    pub window_s: f64,
    /// Short window in seconds. A burn-rate rule with no short window uses the long window only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 0.0))]
    #[ts(optional)]
    pub short_window_s: Option<f64>,
    /// The condition must stay true this long before the rule fires.
    #[serde(default)]
    #[schemars(range(min = 0.0))]
    pub for_s: f64,
    /// Present: the rule runs only when the burnRateAlert prop of the alerts part has this value.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub burn_rate_alert: Option<bool>,
    /// Present: only the obs.alerts part with this ID runs the rule.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub part: Option<String>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Incident {
    #[schemars(range(min = 0.0))]
    pub at: f64,
    #[schemars(range(min = 0.0))]
    pub duration: f64,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProbeSpec {
    /// Failed probes in a row that make one probe alert.
    #[serde(default = "default_probe_failures")]
    #[schemars(range(min = 1, max = 100))]
    pub failures: u32,
    /// A probe slower than this fails.
    #[serde(default = "default_probe_timeout_ms")]
    #[schemars(range(min = 1.0))]
    pub timeout_ms: f64,
}
fn default_bake_s() -> f64 {
    60.0
}
fn default_max_error_rate() -> f64 {
    0.01
}
fn default_gate_s() -> f64 {
    5.0
}
/// Rollout facts of one change. A controller (obs.alerts with stagedConfig)
/// moves the change in steps; with automaticRollback it rolls back a change
/// that fails a gate.
#[derive(Clone, Debug, PartialEq, JsonSchema, TS)]
#[cfg_attr(feature = "ext", derive(Serialize, Deserialize))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RolloutSpec {
    /// Shares of the change after each step. The last step must be 1.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[schemars(length(max = 16))]
    pub steps: Vec<f64>,
    /// Seconds between two steps.
    #[serde(default = "default_bake_s")]
    #[schemars(range(min = 0.0))]
    pub bake_s: f64,
    /// Gate: the highest error rate of the changed traffic.
    #[serde(default = "default_max_error_rate")]
    #[schemars(range(min = 0.0, max = 1.0))]
    pub max_error_rate: f64,
    /// Gate: the highest latency of the changed traffic over the old latency.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(range(min = 1.0))]
    #[ts(optional)]
    pub max_latency_factor: Option<f64>,
    /// Seconds a gate must stay failed before the controller rolls back.
    #[serde(default = "default_gate_s")]
    #[schemars(range(min = 0.0))]
    pub gate_s: f64,
}
impl Default for RolloutSpec {
    fn default() -> Self {
        Self {
            steps: vec![],
            bake_s: default_bake_s(),
            max_error_rate: default_max_error_rate(),
            max_latency_factor: None,
            gate_s: default_gate_s(),
        }
    }
}
fn default_skill() -> f64 {
    0.8
}
fn default_alert_drop() -> f64 {
    0.02
}
fn default_retrain_seconds() -> f64 {
    3600.0
}
fn default_exploration_needed() -> f64 {
    0.05
}
fn default_paraphrase_similarity() -> f64 {
    0.9
}
fn default_confusable_share() -> f64 {
    0.05
}
fn default_context_share() -> f64 {
    1.0
}
fn default_training_days() -> f64 {
    30.0
}
fn default_missing_label_loss() -> f64 {
    1.0
}
/// Fixed ground truth for the quality metrics of one traffic class.
#[derive(Clone, Debug, PartialEq, JsonSchema, TS)]
#[cfg_attr(feature = "ext", derive(Serialize, Deserialize))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LabelSpec {
    /// Share of requests that are true positives, such as fraud. Zero makes an answer class.
    #[serde(default)]
    #[schemars(range(min = 0.0, max = 1.0))]
    pub positive_rate: f64,
    /// Model skill from 0 (random) to 0.999 for a model trained on current data.
    #[serde(default = "default_skill")]
    #[schemars(range(min = 0.0, max = 0.999))]
    pub skill: f64,
    /// Skill by the modelKind prop, or by part type for a model with no modelKind.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub skill_by_kind: BTreeMap<String, f64>,
    /// Skill lost when no point-in-time feature store is on the request path.
    #[serde(default)]
    #[schemars(range(min = 0.0, max = 1.0))]
    pub leakage: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub costs: Option<LabelCosts>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub drift: Option<LabelDrift>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub feedback: Option<LabelFeedback>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub retrieval: Option<LabelRetrieval>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub semantic_cache: Option<LabelSemanticCache>,
    /// Answer share that an LLM gets right, by model. Absent keeps every existing result.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub llm: Option<LabelLlm>,
    /// Labels that arrive late, such as chargebacks. Absent keeps every existing result.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub label_delay: Option<LabelDelay>,
}
/// Positive labels arrive after a delay. A retrain uses data that is at least
/// `labelWaitDays` (trainer prop) old, over `trainingDays` days. Its model
/// learns the patterns up to that data and loses skill for missing labels.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LabelDelay {
    /// Share of positives with a label at an age in days, in order of days.
    /// Straight lines join the points. The share is 1 after the last point.
    #[schemars(length(min = 1, max = 16))]
    pub curve: Vec<LabelPoint>,
    /// Days of data in one training set.
    #[serde(default = "default_training_days")]
    #[schemars(range(min = 0.1, max = 3650.0))]
    pub training_days: f64,
    /// Skill lost when no positive has a label: the skill is
    /// `skill x (1 - missingLabelLoss x (1 - mean label share))`.
    #[serde(default = "default_missing_label_loss")]
    #[schemars(range(min = 0.0, max = 1.0))]
    pub missing_label_loss: f64,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LabelPoint {
    #[schemars(range(min = 0.0, max = 3650.0))]
    pub days: f64,
    #[schemars(range(min = 0.0, max = 1.0))]
    pub share: f64,
}
/// Answer quality of LLM parts on the request path.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LabelLlm {
    /// Right-answer share by the modelTier of an llm.api part ("small", "large")
    /// or by the part type of a GPU model server ("llm.server").
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub skill: BTreeMap<String, f64>,
    /// Context tokens that a good answer needs. A GPU server with a smaller
    /// contextTokens prop cuts the context and the answer share in proportion.
    #[serde(default)]
    #[schemars(range(min = 0.0))]
    pub context_tokens: f64,
}
/// USD for each outcome. BudgetLoss is their sum over the run.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LabelCosts {
    /// Each positive that no model flags.
    #[serde(default)]
    #[schemars(range(min = 0.0))]
    pub miss_usd: f64,
    /// Each flagged request, such as one manual review.
    #[serde(default)]
    #[schemars(range(min = 0.0))]
    pub flag_usd: f64,
    /// Each flagged negative, such as a blocked good customer.
    #[serde(default)]
    #[schemars(range(min = 0.0))]
    pub false_flag_usd: f64,
    /// Each wrong answer.
    #[serde(default)]
    #[schemars(range(min = 0.0))]
    pub wrong_usd: f64,
    /// Each started retrain.
    #[serde(default)]
    #[schemars(range(min = 0.0))]
    pub retrain_usd: f64,
}
/// Input shifts that lower model skill until a retrain.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LabelDrift {
    #[schemars(length(min = 1, max = 16))]
    pub shifts: Vec<LabelShift>,
    /// Skill drop that makes a drift monitor send an alert.
    #[serde(default = "default_alert_drop")]
    #[schemars(range(min = 0.0, max = 1.0))]
    pub alert_drop: f64,
    /// Seconds from the retrain start to the new model in service.
    #[serde(default = "default_retrain_seconds")]
    #[schemars(range(min = 0.0))]
    pub retrain_seconds: f64,
    /// Fixed retrain schedule in seconds. Zero means no schedule.
    #[serde(default)]
    #[schemars(range(min = 0.0))]
    pub retrain_every_seconds: f64,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LabelShift {
    /// Simulated second of the shift.
    #[schemars(range(min = 0.0))]
    pub at: f64,
    /// Skill lost at once, such as a new attack pattern.
    #[serde(default)]
    #[schemars(range(min = 0.0, max = 1.0))]
    pub drop: f64,
    /// Skill lost for each simulated day after the shift.
    #[serde(default)]
    #[schemars(range(min = 0.0, max = 1.0))]
    pub loss_per_day: f64,
}
/// A model that learns only from what it shows loses skill over time.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LabelFeedback {
    /// Skill lost for each simulated day with no exploration.
    #[schemars(range(min = 0.0, max = 1.0))]
    pub loss_per_day: f64,
    /// Exploration share that stops the loss.
    #[serde(default = "default_exploration_needed")]
    #[schemars(range(min = 0.001, max = 1.0))]
    pub exploration_needed: f64,
    /// Skill of an exploration slot, such as a random item.
    #[serde(default)]
    #[schemars(range(min = 0.0, max = 1.0))]
    pub random_skill: f64,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LabelRetrieval {
    /// A path with no vector index finds nothing.
    #[serde(default)]
    pub required: bool,
    /// Share of queries that need exact terms, such as codes or names.
    #[serde(default)]
    #[schemars(range(min = 0.0, max = 1.0))]
    pub keyword_share: f64,
    /// Share of found items that reach the answer with no rerank.
    #[serde(default = "default_context_share")]
    #[schemars(range(min = 0.0, max = 1.0))]
    pub context_share: f64,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LabelSemanticCache {
    /// Similarity of two phrasings of one question.
    #[serde(default = "default_paraphrase_similarity")]
    #[schemars(range(min = 0.0, max = 0.999))]
    pub paraphrase_similarity: f64,
    /// Share of wrong hits when similarityThreshold equals paraphraseSimilarity.
    #[serde(default = "default_confusable_share")]
    #[schemars(range(min = 0.0, max = 1.0))]
    pub confusable_share: f64,
}
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct QuerySpec {
    pub kind: QueryKind,
    #[ts(type = "number")]
    #[schemars(range(min = 1, max = 9_007_199_254_740_991_u64))]
    pub rows: u64,
    #[schemars(range(min = 1, max = 10000))]
    pub result_rows: u32,
    #[schemars(range(min = 1, max = 1000))]
    pub terms: u32,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct JobSpec {
    #[serde(default)]
    #[ts(type = "number")]
    #[schemars(range(min = 0, max = 9_007_199_254_740_991_u64))]
    pub initial_count: u64,
    #[serde(default)]
    #[schemars(range(min = 0.0))]
    pub duration_seconds: f64,
    #[serde(default)]
    #[schemars(range(min = 0.0, max = 1.0))]
    pub poison_ratio: f64,
    #[serde(default)]
    #[schemars(range(min = 0.0))]
    pub delay_seconds: f64,
}
#[derive(Clone, Debug, JsonSchema, TS)]
#[cfg_attr(feature = "ext", derive(Serialize, Deserialize))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SagaSpec {
    #[schemars(length(min = 1, max = 16))]
    pub steps: Vec<SagaStep>,
}
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SagaStep {
    pub forward: String,
    #[serde(default)]
    pub compensate: Option<String>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
pub enum QueryKind {
    Point,
    JsonPath,
    FullText,
    Nearby,
    History,
}
#[derive(Clone, Debug, JsonSchema, TS)]
#[cfg_attr(feature = "ext", derive(Serialize, Deserialize))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RetentionSpec {
    #[schemars(range(min = 0.0, max = 3_153_600_000.0))]
    pub total_seconds: f64,
    #[schemars(range(min = 0.0, max = 3_153_600_000.0))]
    pub raw_seconds: f64,
    #[schemars(range(min = 0.0, max = 3_153_600_000.0))]
    pub aggregate_seconds: f64,
}
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct KeyDistribution {
    #[ts(type = "number")]
    pub count: u64,
    pub zipf: f64,
    /// Raw cache keys that identify one value after safe key normalization.
    #[serde(default = "one_key_variant")]
    #[ts(type = "number")]
    #[schemars(range(min = 1))]
    pub variants_per_key: u64,
    /// Fraction of requested keys that do not exist in the source.
    #[serde(default)]
    #[schemars(range(min = 0.0, max = 1.0))]
    pub missing_ratio: f64,
}
fn one_key_variant() -> u64 {
    1
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
pub enum Curve {
    #[default]
    Flat,
    Spike,
    Ramp,
    Step,
    Sine,
    Points,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Rate {
    pub base: f64,
    #[serde(default)]
    pub curve: Curve,
    #[serde(default)]
    pub spike_at: Option<f64>,
    #[serde(default)]
    pub factor: Option<f64>,
    #[serde(default)]
    pub duration: Option<f64>,
    #[serde(default)]
    pub points: Vec<RatePoint>,
}
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
pub struct RatePoint {
    pub at: f64,
    pub rate: f64,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Limits {
    #[serde(default)]
    pub budget_usd_per_month: Option<f64>,
    #[serde(default)]
    pub hosts: Option<HostLimits>,
    #[serde(default)]
    pub allowed_parts: Vec<String>,
    #[serde(default)]
    pub banned_parts: Vec<String>,
    #[serde(default)]
    pub max_parts: Option<u32>,
    #[serde(default)]
    pub regions: Vec<crate::RegionId>,
    #[serde(default)]
    pub managed_services: Option<bool>,
    #[serde(default)]
    pub max_edits: Option<u32>,
    /// Link settings that the player cannot make faster. Absent keeps existing results.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub link_lock: Option<LinkLock>,
    /// Extra price items that this level bills: "memory.cache" (cache sizeGb),
    /// "storage.cdn" (CDN sizeGb), "probes.synthetic" (probe runs). Absent keeps the old bill.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    #[schemars(length(max = 8), extend("uniqueItems" = true))]
    pub billed_items: Vec<String>,
    /// True: each part, zone and link that a level event names by ID must be
    /// on the board, so a rename cannot dodge the event. Absent keeps old results.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub require_event_targets: bool,
}
fn default_link_lock() -> Vec<LinkLockProp> {
    vec![LinkLockProp::Latency]
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LinkLock {
    /// Locked settings on given links: no lower latency, no higher bandwidth, the same medium.
    #[serde(default = "default_link_lock")]
    #[schemars(length(min = 1, max = 3), extend("uniqueItems" = true))]
    pub props: Vec<LinkLockProp>,
    /// Added links keep automatic latency and bandwidth and no medium for the locked settings.
    #[serde(default)]
    pub added_links: bool,
}
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema, TS,
)]
#[serde(rename_all = "camelCase")]
pub enum LinkLockProp {
    Latency,
    Bandwidth,
    Medium,
}
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct HostLimits {
    pub fixed: Vec<FixedHost>,
    pub allow_new: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FixedHost {
    pub id: String,
    pub vcpu: f64,
    pub ram_gb: f64,
    pub disk_gb: f64,
    pub nic_mbps: f64,
    pub cpu_class: CpuClass,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "lowercase")]
pub enum CpuClass {
    Shared,
    Dedicated,
    Gpu,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub enum Metric {
    P50,
    P99,
    ErrorRate,
    Throughput,
    Availability,
    Durability,
    Freshness,
    Cost,
    Parts,
    Edits,
    LostWrites,
    StaleReads,
    ReadYourWritesViolations,
    Duplicates,
    DoubleSpends,
    DoubleBookings,
    OutOfOrder,
    LateEventsDropped,
    SplitBrainWrites,
    DirtyReads,
    NonRepeatableReads,
    LostUpdates,
    WriteSkew,
    Phantoms,
    CpuUtilization,
    RamGb,
    DiskGb,
    BandwidthMbps,
    HitRatio,
    OriginEgressGb,
    ReplicaLag,
    QueueLag,
    CompletionTime,
    Rpo,
    Rto,
    Ttft,
    Recall,
    Precision,
    Accuracy,
    Quality,
    FalsePositiveRate,
    BlockRate,
    SecurityScore,
    TheftRisk,
    RebufferRate,
    DataMismatches,
    RemappedKeys,
    DetectionTime,
    ReplayTime,
    SloTime,
    BudgetLoss,
    GasCost,
    /// Pages sent by alert rules and probes over the run.
    Pages,
    /// Pages that started outside every real incident.
    FalsePages,
    /// The largest share of a change target that ran a change.
    ChangeExposure,
    /// Seconds from a change start to its rollback, for a change that failed its gate.
    RollbackTime,
    /// Messages that a queue moved to dead letters.
    DeadLetters,
    /// Requests of a class with a destination that reached that part.
    ForbiddenReach,
    /// p99 time from the end of the user's turn to the first audio of the answer, in ms.
    TimeToFirstAudio,
    /// Share of interrupted turns where the agent keeps talking.
    TalkOver,
    /// Largest mean error of the served price, as a share of the true price.
    PriceError,
    /// Largest mean age of the served price, in seconds.
    PriceAge,
    /// Share of new sessions that found no one-time prekey.
    PrekeyExhaustion,
    /// Server key parts that can read private data of a class.
    KeyHolders,
    /// Updates that a conflating gateway dropped because a newer value existed.
    SupersededUpdates,
    /// Reads that returned silently corrupted data.
    CorruptedReads,
    /// Share of the true top K keys that a top-K report misses.
    TopKError,
    /// Ids that were minted more than once.
    DuplicateIds,
    /// The longest time by which an id can sort before an older id, in ms.
    IdDisorder,
    /// Handles that two users claimed.
    ClaimDuplicates,
    /// Calls between services over links with no mutual TLS.
    UnauthenticatedCalls,
    /// Rows that a compromised part changed.
    CompromisedRows,
}
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Target {
    pub metric: Metric,
    #[serde(default)]
    pub class: Option<String>,
    #[serde(default)]
    pub min: Option<f64>,
    #[serde(default)]
    pub max: Option<f64>,
}
#[derive(Clone, Debug, Serialize, JsonSchema, TS)]
#[serde(untagged)]
pub enum ParBound {
    Number(f64),
    Par(Par),
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema, TS)]
pub enum Par {
    #[serde(rename = "par")]
    Par,
}
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct StarObjective {
    pub metric: Metric,
    #[serde(default)]
    pub class: Option<String>,
    #[serde(default)]
    pub min: Option<ParBound>,
    #[serde(default)]
    pub max: Option<ParBound>,
}
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
pub struct Stars {
    pub third: StarObjective,
}
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
pub struct BoardReference {
    pub board: String,
}
#[derive(Clone, Debug, Serialize, JsonSchema, TS)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Event {
    /// Delete a fraction of the selected source key population.
    Delete {
        at: f64,
        part: String,
        class: String,
        #[schemars(range(min = 0.0, max = 1.0))]
        fraction: f64,
    },
    /// Destroy the selected simulated database data and start backup recovery.
    DataLoss {
        at: f64,
        part: String,
    },
    Fail {
        at: f64,
        #[serde(default)]
        part: Option<String>,
        #[serde(default)]
        zone: Option<String>,
        #[serde(default)]
        duration: Option<f64>,
    },
    Recover {
        at: f64,
        #[serde(default)]
        part: Option<String>,
        #[serde(default)]
        zone: Option<String>,
    },
    Slow {
        at: f64,
        part: String,
        factor: f64,
        duration: f64,
    },
    Partition {
        at: f64,
        a: String,
        b: String,
        duration: f64,
    },
    Cut {
        at: f64,
        connection: String,
        #[serde(default)]
        duration: Option<f64>,
    },
    Heal {
        at: f64,
        connection: String,
    },
    /// Add measured latency to one connection, with optional expiry.
    LinkLatency {
        at: f64,
        connection: String,
        #[schemars(range(min = 0.0))]
        ms: f64,
        #[serde(default)]
        #[schemars(extend("exclusiveMinimum" = 0.0))]
        duration: Option<f64>,
    },
    Loss {
        at: f64,
        connection: String,
        p: f64,
        duration: f64,
    },
    Spike {
        at: f64,
        class: String,
        factor: f64,
        duration: f64,
    },
    HotKey {
        at: f64,
        class: String,
        share: f64,
        duration: f64,
    },
    GcPause {
        at: f64,
        part: String,
        ms: f64,
    },
    NoisyNeighbor {
        at: f64,
        host: String,
        factor: f64,
        duration: f64,
    },
    ClockSkew {
        at: f64,
        part: String,
        ms: f64,
    },
    Deploy {
        at: f64,
        part: String,
        mode: DeployKind,
        #[serde(default)]
        error_rate: f64,
        /// Service time of the new build over the old build. Absent means 1.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[schemars(range(min = 0.0))]
        #[ts(optional)]
        latency_factor: Option<f64>,
        /// Steps, bake time and gates. Absent uses the defaults of the mode.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        rollout: Option<RolloutSpec>,
    },
    RegionOutage {
        at: f64,
        region: crate::RegionId,
        #[serde(default)]
        duration: Option<f64>,
    },
    PriceChange {
        at: f64,
        item: String,
        factor: f64,
    },
    ConfigChange {
        at: f64,
        part: String,
        #[serde(deserialize_with = "crate::link_physics::deserialize_properties")]
        #[schemars(schema_with = "crate::link_physics::properties_schema")]
        props: Properties,
        /// Steps, bake time and gates. Absent pushes to every target at once.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        rollout: Option<RolloutSpec>,
    },
    /// A share of the rows of a data part changes silently: no error and no
    /// delay. Reads of those rows return wrong data until a check repairs them.
    Corrupt {
        at: f64,
        part: String,
        #[schemars(range(min = 0.0, max = 1.0))]
        share: f64,
    },
    /// An attacker takes over a part. From `at`, the part sends `rate` row
    /// changes per second (deletes) on each of its links to a data part. A
    /// link with a read grant rejects them.
    Compromise {
        at: f64,
        part: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[schemars(range(min = 0.0, max = 1e9))]
        #[ts(optional)]
        rate: Option<f64>,
    },
}
#[path = "event_decode.rs"]
mod event_decode;

impl Event {
    pub fn at(&self) -> f64 {
        match self {
            Self::Delete { at, .. }
            | Self::DataLoss { at, .. }
            | Self::Fail { at, .. }
            | Self::Recover { at, .. }
            | Self::Slow { at, .. }
            | Self::Partition { at, .. }
            | Self::Cut { at, .. }
            | Self::Heal { at, .. }
            | Self::LinkLatency { at, .. }
            | Self::Loss { at, .. }
            | Self::Spike { at, .. }
            | Self::HotKey { at, .. }
            | Self::GcPause { at, .. }
            | Self::NoisyNeighbor { at, .. }
            | Self::ClockSkew { at, .. }
            | Self::Deploy { at, .. }
            | Self::RegionOutage { at, .. }
            | Self::PriceChange { at, .. }
            | Self::ConfigChange { at, .. }
            | Self::Corrupt { at, .. }
            | Self::Compromise { at, .. } => *at,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, JsonSchema, TS)]
#[cfg_attr(feature = "ext", derive(Serialize, Deserialize))]
#[serde(rename_all = "snake_case")]
pub enum DeployKind {
    Rolling,
    Canary,
    BlueGreen,
    AllAtOnce,
    Rollback,
}
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EstimatePuzzle {
    pub answer: f64,
    pub unit: String,
    pub bands: [f64; 3],
    pub worked: Vec<WorkedStep>,
}
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorkedStep {
    pub text_key: String,
    pub operands: Vec<f64>,
    pub operation: Operation,
    pub result: f64,
    pub unit: String,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
pub enum Operation {
    Add,
    Subtract,
    Multiply,
    Divide,
    Power,
    Log,
    Ceiling,
    Binomial,
    Identity,
}
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OrderPuzzle {
    pub steps: Vec<String>,
    pub solution: Vec<String>,
    #[serde(default)]
    pub alternative_solutions: Vec<Vec<String>>,
    pub consequences: Vec<WorkedStep>,
}
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChoosePuzzle {
    pub options: Vec<String>,
    pub correct: String,
    pub simulate: BTreeMap<String, ChoiceOutcome>,
}
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChoiceOutcome {
    pub board: BoardReference,
    pub reason_key: String,
}
#[derive(Clone, Debug, JsonSchema, TS)]
#[cfg_attr(feature = "ext", derive(Serialize, Deserialize))]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SurviveSpec {
    pub waves: Vec<Wave>,
    pub required_slo_fraction: f64,
}
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Wave {
    pub at: f64,
    pub duration: f64,
    pub rate_factor: f64,
    pub budget_grant: f64,
    pub build_seconds: f64,
    #[serde(default)]
    pub events: Vec<Event>,
}

#[derive(Clone, Debug, Serialize, JsonSchema, TS)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum LabSpec {
    #[cfg(feature = "lab-codec")]
    Path { source: Box<crate::path::PathSpec> },
    #[cfg(feature = "lab-codec")]
    #[serde(rename = "workQueue")]
    WorkQueue {
        #[ts(type = "WorkQueueSpec & { schema: 1 }")]
        source: Box<crate::work_queue::WorkQueueSpec>,
    },
    #[cfg(feature = "lab-codec")]
    #[serde(rename = "workQueue")]
    WorkQueueV2 {
        #[ts(type = "WorkQueueSpecV2 & { schema: 2 }")]
        source: Box<crate::work_queue_v2::WorkQueueSpecV2>,
    },
    #[cfg_attr(not(feature = "lab-codec"), serde(skip_serializing))]
    Tx {
        isolation: Isolation,
        rows: BTreeMap<String, i64>,
        transactions: Vec<Transaction>,
        schedule: Vec<ScheduledOperation>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        #[schemars(length(max = 16))]
        invariants: Vec<TransactionInvariant>,
    },
    #[cfg_attr(not(feature = "lab-codec"), serde(skip_serializing))]
    Raft {
        nodes: Vec<RaftNode>,
        #[serde(rename = "heartbeatMs")]
        heartbeat_ms: f64,
        #[serde(rename = "electionMinMs")]
        election_min_ms: f64,
        #[serde(rename = "electionMaxMs")]
        election_max_ms: f64,
        fencing: bool,
        entries: Vec<String>,
    },
    #[cfg_attr(not(feature = "lab-codec"), serde(skip_serializing))]
    Clock {
        mode: ClockMode,
        nodes: Vec<ClockNode>,
        writes: Vec<ClockWrite>,
    },
}
#[cfg(not(feature = "lab-codec"))]
impl<'de> Deserialize<'de> for LabSpec {
    fn deserialize<D: serde::Deserializer<'de>>(_deserializer: D) -> Result<Self, D::Error> {
        Err(serde::de::Error::custom(
            "Lab data requires the separate lab module.",
        ))
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
pub enum Isolation {
    ReadUncommitted,
    ReadCommitted,
    Snapshot,
    Serializable,
}
/// Fixed final-state rules. Players cannot replace these when they change lab settings.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum TransactionInvariant {
    SumAtLeast {
        #[schemars(length(min = 1, max = 256), extend("uniqueItems" = true))]
        rows: Vec<String>,
        #[schemars(range(min = -9_007_199_254_740_991_i64, max = 9_007_199_254_740_991_i64))]
        minimum: i64,
    },
    RowCountAtMost {
        #[schemars(length(min = 1, max = 128))]
        prefix: String,
        #[schemars(range(max = 256))]
        maximum: u32,
    },
}
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
pub struct Transaction {
    pub id: String,
    pub operations: Vec<TransactionOperation>,
}
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, TS)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum TransactionOperation {
    Read {
        row: String,
    },
    Write {
        row: String,
        value: i64,
    },
    Add {
        row: String,
        value: i64,
    },
    Scan {
        prefix: String,
    },
    Lock {
        row: String,
    },
    CompareAndSet {
        row: String,
        expected: i64,
        value: i64,
    },
    Commit,
    Abort,
}
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
pub struct ScheduledOperation {
    pub transaction: String,
    pub operation: u32,
}
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
pub struct RaftNode {
    pub id: String,
    #[serde(default = "yes")]
    pub alive: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
pub enum ClockMode {
    LastWriteWins,
    VersionVector,
    HybridLogical,
}
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ClockNode {
    pub id: String,
    pub skew_ms: f64,
}
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
pub struct ClockWrite {
    pub at: f64,
    pub node: String,
    pub key: String,
    pub value: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChallengeSpec {
    pub id: String,
    pub product: String,
    pub focus: String,
    pub prerequisites: Vec<String>,
    pub stages: Vec<ChallengeStage>,
    pub burn_in: BurnIn,
}
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChallengeStage {
    pub id: String,
    pub level: LevelSpec,
    pub carry_board: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BurnIn {
    #[serde(with = "crate::seed")]
    #[schemars(schema_with = "crate::seed::schema")]
    #[ts(type = "string")]
    pub seed: u64,
    pub events: Vec<Event>,
}
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
pub struct LevelText {
    #[schemars(length(min = 1, max = 40))]
    pub title: String,
    #[schemars(length(min = 1, max = 280))]
    pub brief: String,
    #[serde(default)]
    #[schemars(length(min = 1, max = 140))]
    pub pager: Option<String>,
    pub hints: [String; 3],
    #[schemars(length(min = 1, max = 400))]
    pub explanation: String,
    pub concept_card: String,
    #[serde(default)]
    pub options: Option<BTreeMap<String, String>>,
    #[serde(default)]
    pub steps: Option<BTreeMap<String, String>>,
    #[serde(default)]
    pub worked: BTreeMap<String, String>,
}
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChallengeText {
    pub title: String,
    pub brief: String,
    pub focus: String,
    pub stages: BTreeMap<String, LevelText>,
    pub burn_in: String,
    pub attribution: String,
}
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConceptSpec {
    pub id: String,
    pub world: World,
    /// The core taxonomy ID of a sub-concept page. A core page (one of the 40
    /// taxonomy IDs) has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub parent: Option<String>,
    pub related: Vec<String>,
    pub levels: Vec<String>,
    pub comparisons: Vec<String>,
    pub numbers: Vec<ConceptNumber>,
    pub mini_board: MiniBoard,
    /// Pack only: the build runs the mini board without (`a`, naive board) and
    /// with (`b`, reference board) the mechanism. A source file has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub measured: Option<crate::concept::BoardPair>,
}
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
pub struct ConceptNumber {
    /// A key into the `labels` of the concept text.
    pub label: String,
    pub value: f64,
    pub unit: String,
    /// Where the value comes from, such as `part:cache.redis#/latency/median`,
    /// `price:2026-10#/items/host.vps.2-4/usd`, `network#/sameAzMs` or
    /// `physics#/lightSpeedMps`. The content check reads it and compares the value.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub source: Option<String>,
}
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
pub struct MiniBoard {
    pub spec: LevelSpec,
    pub interactive: InteractiveControl,
}
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, TS)]
#[serde(tag = "kind", rename_all = "lowercase", deny_unknown_fields)]
pub enum InteractiveControl {
    Slider {
        target: String,
        min: f64,
        max: f64,
        #[serde(default = "one")]
        step: f64,
    },
    Toggle {
        target: String,
    },
    Swap {
        target: String,
        options: Vec<String>,
    },
}
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConceptText {
    pub title: String,
    pub definition: String,
    pub body: String,
    pub numbers_caption: String,
    /// The search description: 120 to 155 characters.
    #[serde(default)]
    pub description: String,
    /// Names of the key numbers by label key, and the two mini board states
    /// `without` and `with`.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub labels: BTreeMap<String, String>,
}
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ComparisonSpec {
    pub id: String,
    pub a: String,
    pub b: String,
    pub concepts: Vec<String>,
    /// Levels that use the difference. The first one is the Play link.
    pub levels: Vec<String>,
    pub cases: Vec<ComparisonCase>,
    /// The scenario of every case: time, seed, prices, limits and events. A case
    /// replaces its traffic and targets. The content check requires it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub base: Option<LevelSpec>,
}
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ComparisonCase {
    pub id: String,
    pub traffic: Traffic,
    pub board_a: BoardReference,
    pub board_b: BoardReference,
    pub targets: Vec<Target>,
    /// Pack only: the simulator runs of both boards. A source file has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub measured: Option<crate::concept::BoardPair>,
}
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ComparisonText {
    pub title: String,
    pub summary: String,
    /// The names of the two choices (`a`, `b`).
    pub labels: BTreeMap<String, String>,
    pub cases: BTreeMap<String, String>,
    /// The search description: 120 to 155 characters.
    #[serde(default)]
    pub description: String,
}
#[cfg(not(feature = "ext"))]
crate::ext_only!(MonitoringSpec);
#[cfg(not(feature = "ext"))]
crate::ext_only!(LlmSpec);
#[cfg(not(feature = "ext"))]
crate::ext_only!(VoiceSpec);
#[cfg(not(feature = "ext"))]
crate::ext_only!(ChainSpec);
#[cfg(not(feature = "ext"))]
crate::ext_only!(E2eSpec);
#[cfg(not(feature = "ext"))]
crate::ext_only!(ClientSpec);
#[cfg(not(feature = "ext"))]
crate::ext_only!(StreamSpec);
#[cfg(not(feature = "ext"))]
crate::ext_only!(SessionSpec);
#[cfg(not(feature = "ext"))]
crate::ext_only!(TableSpec);
#[cfg(not(feature = "ext"))]
crate::ext_only!(TopKSpec);
#[cfg(not(feature = "ext"))]
crate::ext_only!(IdSpec);
#[cfg(not(feature = "ext"))]
crate::ext_only!(ClaimSpec);
#[cfg(not(feature = "ext"))]
crate::ext_only!(LabelSpec);
#[cfg(not(feature = "ext"))]
crate::ext_only!(SagaSpec);
#[cfg(not(feature = "ext"))]
crate::ext_only!(RetentionSpec);
#[cfg(not(feature = "ext"))]
crate::ext_only!(RegionRtt);
#[cfg(not(feature = "ext"))]
crate::ext_only!(SurviveSpec);
#[cfg(not(feature = "ext"))]
crate::ext_only!(RolloutSpec);
#[cfg(not(feature = "ext"))]
crate::ext_only!(DeployKind);
