//! Stable run results shared by the browser, API, and content tools.

use std::collections::BTreeMap;

use cogore_content::spec::Metric;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct TestReport {
    pub sim_version: String,
    pub pass: bool,
    pub targets: Vec<TargetResult>,
    pub limits: Vec<LimitResult>,
    pub cost_usd_month: f64,
    pub invoice: Vec<CostLine>,
    pub p50_ms: f64,
    pub p99_ms: f64,
    pub parts: u32,
    pub availability: f64,
    pub correctness: Correctness,
    pub classes: Vec<ClassReport>,
    pub edits: Option<u32>,
    pub stars: u8,
    pub composite_score: u16,
    pub bottleneck: Option<Bottleneck>,
    pub ticks_completed: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct TargetResult {
    pub metric: Metric,
    pub class: Option<String>,
    pub measured: f64,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub pass: bool,
    pub first_failed_tick: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct LimitResult {
    pub kind: LimitKind,
    pub pass: bool,
    pub measured: Option<f64>,
    pub maximum: Option<f64>,
    pub part_ids: Vec<String>,
    pub text_key: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub enum LimitKind {
    Budget,
    Hosts,
    AllowedParts,
    BannedParts,
    MaxParts,
    Regions,
    ManagedServices,
    MaxEdits,
    LockedParts,
    HostCapacity,
    BoardIntegrity,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct CostLine {
    pub item: String,
    pub part_id: Option<String>,
    pub quantity: f64,
    pub unit: String,
    pub unit_cost_usd: f64,
    pub cost_usd_month: f64,
}

/// Fluid counters can have a fractional value. All values must be nonnegative.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct Correctness {
    pub lost_writes: f64,
    pub stale_reads: f64,
    pub read_your_writes_violations: f64,
    pub duplicates: f64,
    pub double_spends: f64,
    pub double_bookings: f64,
    pub out_of_order: f64,
    pub late_events_dropped: f64,
    pub split_brain_writes: f64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct ClassReport {
    pub id: String,
    pub requests: f64,
    pub served: f64,
    pub errors: f64,
    pub retries: f64,
    pub dropped: f64,
    pub throughput: f64,
    pub error_rate: f64,
    pub availability: f64,
    pub p50_ms: f64,
    pub p95_ms: f64,
    pub p99_ms: f64,
    pub freshness_ms: f64,
    pub durability: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct Bottleneck {
    pub target_index: u32,
    pub tick: u32,
    pub chain: Vec<CauseStep>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct CauseStep {
    pub tick: u32,
    pub part_id: Option<String>,
    pub connection_id: Option<String>,
    pub metric: String,
    pub value: f64,
    pub threshold: f64,
    pub text_key: String,
    pub params: BTreeMap<String, CauseParam>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(untagged)]
pub enum CauseParam {
    Text(String),
    Number(f64),
    Flag(bool),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct Verdict {
    pub accepted: bool,
    pub report: TestReport,
    pub hash: [u8; 32],
    pub differences: Vec<ReportDifference>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub struct ReportDifference {
    pub path: String,
    pub claimed: String,
    pub actual: String,
}
