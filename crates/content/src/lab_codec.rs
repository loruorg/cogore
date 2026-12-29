//! Keep Path and queue numeric tokens intact through the surrounding lab record.
//!
//! Read untrusted JSON with `from_str`, `from_slice`, or `from_reader` so this
//! decoder can check the source bytes. `from_value` still checks the shape and
//! values, but cannot recover duplicate fields or numeric precision that an
//! earlier parse into `serde_json::Value` discarded.
//! A queue envelope is limited to 2 MiB plus 128 bytes. Its source keeps the
//! separate 2 MiB and 32-level bounds. A surrounding buffered enum may decode
//! legacy labs, but must not decode Path or queue data without raw tokens.

use crate::spec::{
    ClockMode, ClockNode, ClockWrite, Isolation, LabSpec, RaftNode, ScheduledOperation,
    Transaction, TransactionInvariant,
};
use crate::work_queue::WorkQueueSpec;
use crate::work_queue_v2::WorkQueueSpecV2;
use serde::{Deserialize, Deserializer, de};
use serde_json::value::RawValue;
use std::{collections::BTreeMap, fmt};

const MAX_QUEUE_ENVELOPE_BYTES: usize = 2 * 1024 * 1024 + 128;
const MAX_PATH_ENVELOPE_BYTES: usize = crate::path::MAX_PATH_INPUT_BYTES + 128;
// This is the raw_value newtype protocol in the pinned serde_json release.
// The visitor also keeps the legacy path usable after a surrounding enum has
// buffered it. Such a buffer cannot supply raw queue number tokens.
const RAW_VALUE_TOKEN: &str = "$serde_json::private::RawValue";

#[derive(Deserialize)]
struct Kind {
    kind: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct QueueEnvelope<'a> {
    kind: QueueKind,
    #[serde(borrow)]
    source: &'a RawValue,
}

#[derive(Deserialize)]
enum QueueKind {
    #[serde(rename = "workQueue")]
    WorkQueue,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PathEnvelope<'a> {
    kind: PathKind,
    #[serde(borrow)]
    source: &'a RawValue,
}

#[derive(Deserialize)]
enum PathKind {
    #[serde(rename = "path")]
    Path,
}

// These fields keep the existing Tx, Raft, and Clock decoding rules. Queue
// source data must not enter this internally tagged enum: serde buffers the
// content of tagged enums and can round numbers before the queue checks them.
#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum LegacyLab {
    Tx {
        isolation: Isolation,
        rows: BTreeMap<String, i64>,
        transactions: Vec<Transaction>,
        schedule: Vec<ScheduledOperation>,
        #[serde(default)]
        invariants: Vec<TransactionInvariant>,
    },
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
    Clock {
        mode: ClockMode,
        nodes: Vec<ClockNode>,
        writes: Vec<ClockWrite>,
    },
}

impl From<LegacyLab> for LabSpec {
    fn from(lab: LegacyLab) -> Self {
        match lab {
            LegacyLab::Tx {
                isolation,
                rows,
                transactions,
                schedule,
                invariants,
            } => Self::Tx {
                isolation,
                rows,
                transactions,
                schedule,
                invariants,
            },
            LegacyLab::Raft {
                nodes,
                heartbeat_ms,
                election_min_ms,
                election_max_ms,
                fencing,
                entries,
            } => Self::Raft {
                nodes,
                heartbeat_ms,
                election_min_ms,
                election_max_ms,
                fencing,
                entries,
            },
            LegacyLab::Clock {
                mode,
                nodes,
                writes,
            } => Self::Clock {
                mode,
                nodes,
                writes,
            },
        }
    }
}

impl<'de> Deserialize<'de> for LabSpec {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_newtype_struct(RAW_VALUE_TOKEN, RawOrLegacy)
    }
}

struct RawOrLegacy;
impl<'de> de::Visitor<'de> for RawOrLegacy {
    type Value = LabSpec;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("raw lab JSON or a buffered legacy lab")
    }

    fn visit_newtype_struct<D: Deserializer<'de>>(
        self,
        deserializer: D,
    ) -> Result<Self::Value, D::Error> {
        // Legacy variants remain valid inside tagged share records. A queue
        // variant is absent here, so a token-losing buffer cannot admit it.
        LegacyLab::deserialize(deserializer).map(Into::into)
    }

    fn visit_map<A: de::MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
        if map.next_key::<String>()?.as_deref() != Some(RAW_VALUE_TOKEN) {
            return Err(de::Error::custom("Raw lab JSON is unavailable."));
        }
        let raw: String = map.next_value()?;
        decode_raw(&raw)
    }
}

fn decode_raw<E: de::Error>(raw: &str) -> Result<LabSpec, E> {
    let kind: Kind = serde_json::from_str(raw).map_err(de::Error::custom)?;
    if kind.kind == "path" {
        if raw.len() > MAX_PATH_ENVELOPE_BYTES {
            return Err(de::Error::custom(
                "Path lab envelope exceeds 2 MiB plus 128 bytes.",
            ));
        }
        let envelope: PathEnvelope<'_> = serde_json::from_str(raw).map_err(de::Error::custom)?;
        let PathKind::Path = envelope.kind;
        crate::path::PathSpec::parse_json(envelope.source.get().as_bytes())
            .map(|source| LabSpec::Path {
                source: Box::new(source),
            })
            .map_err(de::Error::custom)
    } else if kind.kind == "workQueue" {
        if raw.len() > MAX_QUEUE_ENVELOPE_BYTES {
            return Err(de::Error::custom(
                "Queue lab envelope exceeds 2 MiB plus 128 bytes.",
            ));
        }
        let envelope: QueueEnvelope<'_> = serde_json::from_str(raw).map_err(de::Error::custom)?;
        let QueueKind::WorkQueue = envelope.kind;
        let raw_source = envelope.source.get().as_bytes();
        // Read only the original discriminator token. Neither version may fall
        // back to the other parser when its closed source check fails.
        #[derive(Deserialize)]
        struct Version {
            schema: u64,
        }
        // Scan all original source tokens, duplicates and structural bounds
        // before the schema selects a typed source parser.
        let version: Version = crate::path::codec::decode_lab_integer_json(raw_source, 4096)
            .map_err(de::Error::custom)?;
        let schema = version.schema;
        match schema {
            1 => WorkQueueSpec::parse_json(raw_source)
                .map(|source| LabSpec::WorkQueue {
                    source: Box::new(source),
                })
                .map_err(de::Error::custom),
            2 => WorkQueueSpecV2::parse_json(raw_source)
                .map(|source| LabSpec::WorkQueueV2 {
                    source: Box::new(source),
                })
                .map_err(de::Error::custom),
            _ => Err(de::Error::custom("Queue source schema must be 1 or 2.")),
        }
    } else {
        let legacy: LegacyLab = serde_json::from_str(raw).map_err(de::Error::custom)?;
        Ok(legacy.into())
    }
}
