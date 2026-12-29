//! Read a unit metric directly, without an intermediate tag enum.
use crate::Metric;
use serde::{
    Deserialize, Deserializer,
    de::{self, EnumAccess, VariantAccess, Visitor},
};
use std::fmt;
const VALUES: [Metric; 72] = [
    Metric::P50,
    Metric::P99,
    Metric::ErrorRate,
    Metric::Throughput,
    Metric::Availability,
    Metric::Durability,
    Metric::Freshness,
    Metric::Cost,
    Metric::Parts,
    Metric::Edits,
    Metric::LostWrites,
    Metric::StaleReads,
    Metric::ReadYourWritesViolations,
    Metric::Duplicates,
    Metric::DoubleSpends,
    Metric::DoubleBookings,
    Metric::OutOfOrder,
    Metric::LateEventsDropped,
    Metric::SplitBrainWrites,
    Metric::DirtyReads,
    Metric::NonRepeatableReads,
    Metric::LostUpdates,
    Metric::WriteSkew,
    Metric::Phantoms,
    Metric::CpuUtilization,
    Metric::RamGb,
    Metric::DiskGb,
    Metric::BandwidthMbps,
    Metric::HitRatio,
    Metric::OriginEgressGb,
    Metric::ReplicaLag,
    Metric::QueueLag,
    Metric::CompletionTime,
    Metric::Rpo,
    Metric::Rto,
    Metric::Ttft,
    Metric::Recall,
    Metric::Precision,
    Metric::Accuracy,
    Metric::Quality,
    Metric::FalsePositiveRate,
    Metric::BlockRate,
    Metric::SecurityScore,
    Metric::TheftRisk,
    Metric::RebufferRate,
    Metric::DataMismatches,
    Metric::RemappedKeys,
    Metric::DetectionTime,
    Metric::ReplayTime,
    Metric::SloTime,
    Metric::BudgetLoss,
    Metric::GasCost,
    Metric::Pages,
    Metric::FalsePages,
    Metric::ChangeExposure,
    Metric::RollbackTime,
    Metric::DeadLetters,
    Metric::ForbiddenReach,
    Metric::TimeToFirstAudio,
    Metric::TalkOver,
    Metric::PriceError,
    Metric::PriceAge,
    Metric::PrekeyExhaustion,
    Metric::KeyHolders,
    Metric::SupersededUpdates,
    Metric::CorruptedReads,
    Metric::TopKError,
    Metric::DuplicateIds,
    Metric::IdDisorder,
    Metric::ClaimDuplicates,
    Metric::UnauthenticatedCalls,
    Metric::CompromisedRows,
];
const NAMES: [&str; 72] = [
    "p50",
    "p99",
    "errorRate",
    "throughput",
    "availability",
    "durability",
    "freshness",
    "cost",
    "parts",
    "edits",
    "lostWrites",
    "staleReads",
    "readYourWritesViolations",
    "duplicates",
    "doubleSpends",
    "doubleBookings",
    "outOfOrder",
    "lateEventsDropped",
    "splitBrainWrites",
    "dirtyReads",
    "nonRepeatableReads",
    "lostUpdates",
    "writeSkew",
    "phantoms",
    "cpuUtilization",
    "ramGb",
    "diskGb",
    "bandwidthMbps",
    "hitRatio",
    "originEgressGb",
    "replicaLag",
    "queueLag",
    "completionTime",
    "rpo",
    "rto",
    "ttft",
    "recall",
    "precision",
    "accuracy",
    "quality",
    "falsePositiveRate",
    "blockRate",
    "securityScore",
    "theftRisk",
    "rebufferRate",
    "dataMismatches",
    "remappedKeys",
    "detectionTime",
    "replayTime",
    "sloTime",
    "budgetLoss",
    "gasCost",
    "pages",
    "falsePages",
    "changeExposure",
    "rollbackTime",
    "deadLetters",
    "forbiddenReach",
    "timeToFirstAudio",
    "talkOver",
    "priceError",
    "priceAge",
    "prekeyExhaustion",
    "keyHolders",
    "supersededUpdates",
    "corruptedReads",
    "topKError",
    "duplicateIds",
    "idDisorder",
    "claimDuplicates",
    "unauthenticatedCalls",
    "compromisedRows",
];
struct Tag(Metric);
impl<'de> Deserialize<'de> for Tag {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct ReadTag;
        impl Visitor<'_> for ReadTag {
            type Value = Tag;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a metric name")
            }
            fn visit_u64<E: de::Error>(self, value: u64) -> Result<Tag, E> {
                usize::try_from(value)
                    .ok()
                    .and_then(|index| VALUES.get(index))
                    .copied()
                    .map(Tag)
                    .ok_or_else(|| E::invalid_value(de::Unexpected::Unsigned(value), &self))
            }
            fn visit_str<E: de::Error>(self, value: &str) -> Result<Tag, E> {
                NAMES
                    .iter()
                    .position(|name| *name == value)
                    .map(|index| Tag(VALUES[index]))
                    .ok_or_else(|| E::unknown_variant(value, &NAMES))
            }
            fn visit_bytes<E: de::Error>(self, value: &[u8]) -> Result<Tag, E> {
                match std::str::from_utf8(value) {
                    Ok(value) => self.visit_str(value),
                    Err(_) => Err(E::invalid_value(de::Unexpected::Bytes(value), &self)),
                }
            }
        }
        d.deserialize_identifier(ReadTag)
    }
}
impl<'de> Deserialize<'de> for Metric {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct ReadMetric;
        impl<'de> Visitor<'de> for ReadMetric {
            type Value = Metric;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a metric")
            }
            fn visit_enum<A: EnumAccess<'de>>(self, input: A) -> Result<Metric, A::Error> {
                let (Tag(value), variant) = input.variant::<Tag>()?;
                variant.unit_variant()?;
                Ok(value)
            }
        }
        d.deserialize_enum("Metric", &NAMES, ReadMetric)
    }
}
