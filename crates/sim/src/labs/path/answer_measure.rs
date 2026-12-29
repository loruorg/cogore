//! An answer measure is sealed in the policy asset. It is not a player input.
use cogore_content::{
    LevelType, Ps,
    path::{Count64, PathError, PathId, PathSpec, PathWorkload, PhysicsHash},
};
use serde::Deserialize;
use std::collections::BTreeSet;

fn error(message: impl ToString) -> PathError {
    PathError::at("pathAnswerMeasure", message.to_string())
}
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct OrderSource {
    step_id: PathId,
    source_id: PathId,
}
#[derive(Clone, Debug, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub(super) enum AnswerMeasure {
    #[serde(rename = "latencyDifference")]
    Difference {
        minuend_source: PathId,
        subtrahend_source: PathId,
    },
    #[serde(rename = "latencyOrder")]
    Order { sources: Vec<OrderSource> },
    #[serde(rename = "latencyLessThan")]
    LessThan {
        left_source: PathId,
        right_source: PathId,
    },
}
impl AnswerMeasure {
    /// The loader needs only this closed structural check. Full binding and
    /// evaluation stay in the grade and author entries.
    pub fn parse(raw: &[u8]) -> Result<Self, PathError> {
        if raw.len() > 1024 {
            return Err(error("The answer measure exceeds its byte limit."));
        }
        let value: Self = serde_json::from_slice(raw).map_err(error)?;
        match &value {
            Self::Difference {
                minuend_source: left,
                subtrahend_source: right,
            }
            | Self::LessThan {
                left_source: left,
                right_source: right,
            } => {
                if left == right {
                    return Err(error("A comparison needs two distinct sources."));
                }
            }
            Self::Order { sources } => {
                if sources.len() != 6
                    || sources
                        .iter()
                        .map(|r| &r.step_id)
                        .collect::<BTreeSet<_>>()
                        .len()
                        != 6
                    || sources
                        .iter()
                        .map(|r| &r.source_id)
                        .collect::<BTreeSet<_>>()
                        .len()
                        != 6
                {
                    return Err(error("An order needs six distinct steps and sources."));
                }
            }
        }
        Ok(value)
    }
    pub fn bind(
        &self,
        level_type: LevelType,
        source: &PathSpec,
    ) -> Result<BoundAnswerMeasure, PathError> {
        let (left, right, kind) = match self {
            Self::Difference {
                minuend_source,
                subtrahend_source,
            } if level_type == LevelType::Estimate => {
                (minuend_source, subtrahend_source, BoundKind::Difference)
            }
            Self::LessThan {
                left_source,
                right_source,
            } if level_type == LevelType::Tune => (left_source, right_source, BoundKind::LessThan),
            _ => return Err(error("The measure does not match this level type.")),
        };
        if left == right {
            return Err(error("A comparison needs two distinct sources."));
        }
        let mut bound = BoundAnswerMeasure::records(source, 2, kind)?;
        bound.indices = vec![bound.index(source, left)?, bound.index(source, right)?];
        Ok(bound)
    }
    pub fn bind_order(
        &self,
        level_type: LevelType,
        source: &PathSpec,
        steps: &[String],
    ) -> Result<BoundAnswerMeasure, PathError> {
        let Self::Order { sources } = self else {
            return Err(error("An Order needs an order measure."));
        };
        if level_type != LevelType::Order
            || steps.len() != 6
            || steps.iter().collect::<BTreeSet<_>>().len() != 6
            || sources.len() != 6
            || sources
                .iter()
                .map(|r| r.step_id.as_str())
                .collect::<BTreeSet<_>>()
                != steps.iter().map(String::as_str).collect()
            || sources
                .iter()
                .map(|r| &r.source_id)
                .collect::<BTreeSet<_>>()
                .len()
                != 6
        {
            return Err(error(
                "The measure must cover all six Order steps and sources once.",
            ));
        }
        let mut bound = BoundAnswerMeasure::records(source, 6, BoundKind::Order)?;
        for row in sources {
            bound.indices.push(bound.index(source, &row.source_id)?);
            bound.steps.push(row.step_id.as_str().to_owned());
        }
        Ok(bound)
    }
}
#[derive(PartialEq)]
enum BoundKind {
    Difference,
    Order,
    LessThan,
}
pub(super) struct BoundAnswerMeasure {
    path_set_id: PathId,
    release_ps: Vec<Ps>,
    horizon_ps: Ps,
    indices: Vec<usize>,
    steps: Vec<String>,
    kind: BoundKind,
}
impl BoundAnswerMeasure {
    fn records(source: &PathSpec, count: usize, kind: BoundKind) -> Result<Self, PathError> {
        if source.path_sets.len() != 1 || source.comparison.is_some() {
            return Err(error("A measure needs exactly one complete path set."));
        }
        let PathWorkload::Burst { sources } = &source.workload else {
            return Err(error("A measure needs named Burst sources."));
        };
        if sources.len() != count
            || sources.iter().any(|r| r.count != 1)
            || sources.iter().map(|r| &r.id).collect::<BTreeSet<_>>().len() != count
        {
            return Err(error(
                "A measure needs an exact set of distinct single-message sources.",
            ));
        }
        Ok(Self {
            path_set_id: source.path_sets[0].id.clone(),
            release_ps: sources.iter().map(|r| r.first_release_ps).collect(),
            horizon_ps: source.horizon_ps,
            indices: vec![],
            steps: vec![],
            kind,
        })
    }
    fn index(&self, source: &PathSpec, id: &PathId) -> Result<usize, PathError> {
        let PathWorkload::Burst { sources } = &source.workload else {
            unreachable!()
        };
        sources
            .iter()
            .position(|r| &r.id == id)
            .ok_or_else(|| error("The measured source is missing from the checked workload."))
    }
    /// Only bytes from the checked executor may enter this call. The grade
    /// identity must keep the manifest hash that seals this measure.
    fn values(&self, reply: &[u8], input_hash: &PhysicsHash) -> Result<Vec<Ps>, PathError> {
        if reply.len() > super::identity::MAX_OUTPUT_BYTES {
            return Err(error("The measured reply exceeds its byte limit."));
        }
        let reply: Reply = serde_json::from_slice(reply).map_err(error)?;
        let row = reply.result.identity;
        let count = self.release_ps.len() as u64;
        if row.schema != 1
            || row.model != "frameEvents"
            || !row.complete
            || !row.pass
            || &row.input_hash != input_hash
            || row.path_set_id != self.path_set_id
            || row.totals.scheduled_messages.get() != count
            || row.totals.released_messages.get() != count
            || row.totals.completed_messages.get() != count
            || row.totals.failed_messages.get() != 0
            || row.totals.pending_messages.get() != 0
            || row.totals.not_released_messages.get() != 0
            || row.messages.len() != self.release_ps.len()
        {
            return Err(error(
                "The measured run is incomplete or has a different identity.",
            ));
        }
        let mut values = vec![None; self.release_ps.len()];
        for message in row.messages {
            if message.path_set_id != self.path_set_id || message.outcome != "completed" {
                return Err(error(
                    "Each measured message must complete in the checked path set.",
                ));
            }
            let index = usize::try_from(message.message_index).map_err(error)?;
            let value = values
                .get_mut(index)
                .ok_or_else(|| error("The measured message index is invalid."))?;
            if value.is_some() {
                return Err(error("A measured message index is repeated."));
            }
            let latency = message
                .latency_ps
                .ok_or_else(|| error("The measured latency is missing."))?;
            let terminal = message
                .terminal_ps
                .ok_or_else(|| error("The measured terminal time is missing."))?;
            if message.release_ps != self.release_ps[index]
                || terminal > self.horizon_ps
                || terminal.get().checked_sub(message.release_ps.get()) != Some(latency.get())
            {
                return Err(error(
                    "The measured latency differs from the exact event times.",
                ));
            }
            *value = Some(latency);
        }
        values
            .into_iter()
            .map(|v| v.ok_or_else(|| error("A measured message is missing.")))
            .collect()
    }
    pub fn evaluate(&self, reply: &[u8], input_hash: &PhysicsHash) -> Result<Ps, PathError> {
        if self.kind != BoundKind::Difference {
            return Err(error("The measure is not a difference."));
        }
        let v = self.values(reply, input_hash)?;
        Ok(Ps::new(
            v[self.indices[0]]
                .get()
                .checked_sub(v[self.indices[1]].get())
                .ok_or_else(|| error("The measured difference is negative."))?,
        ))
    }
    pub fn evaluate_less_than(
        &self,
        reply: &[u8],
        input_hash: &PhysicsHash,
    ) -> Result<(Ps, Ps), PathError> {
        if self.kind != BoundKind::LessThan {
            return Err(error("The measure is not an inequality."));
        }
        let v = self.values(reply, input_hash)?;
        Ok((v[self.indices[0]], v[self.indices[1]]))
    }
    pub fn evaluate_order(
        &self,
        reply: &[u8],
        input_hash: &PhysicsHash,
    ) -> Result<Vec<String>, PathError> {
        if self.kind != BoundKind::Order {
            return Err(error("The measure is not an order."));
        }
        let values = self.values(reply, input_hash)?;
        let mut rows: Vec<_> = self
            .indices
            .iter()
            .copied()
            .zip(&self.steps)
            .map(|(i, s)| (values[i], s))
            .collect();
        rows.sort_unstable_by_key(|r| r.0);
        if rows.windows(2).any(|p| p[0].0 == p[1].0) {
            return Err(error("A measured order cannot have tied times."));
        }
        Ok(rows.into_iter().map(|(_, s)| s.clone()).collect())
    }
}
#[derive(Deserialize)]
struct Reply {
    result: ResultBody,
}
#[derive(Deserialize)]
struct ResultBody {
    identity: Identity,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Identity {
    schema: u32,
    model: String,
    input_hash: PhysicsHash,
    path_set_id: PathId,
    complete: bool,
    pass: bool,
    totals: Totals,
    #[serde(deserialize_with = "messages")]
    messages: Vec<Message>,
}
fn messages<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<Message>, D::Error> {
    struct Bounded;
    impl<'de> serde::de::Visitor<'de> for Bounded {
        type Value = Vec<Message>;
        fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("at most six message records")
        }
        fn visit_seq<A: serde::de::SeqAccess<'de>>(
            self,
            mut seq: A,
        ) -> Result<Self::Value, A::Error> {
            let mut rows = Vec::with_capacity(6);
            while let Some(row) = seq.next_element()? {
                if rows.len() == 6 {
                    return Err(serde::de::Error::custom(
                        "Too many measured message records.",
                    ));
                }
                rows.push(row);
            }
            Ok(rows)
        }
    }
    d.deserialize_seq(Bounded)
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Totals {
    scheduled_messages: Count64,
    released_messages: Count64,
    completed_messages: Count64,
    failed_messages: Count64,
    pending_messages: Count64,
    not_released_messages: Count64,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Message {
    path_set_id: PathId,
    message_index: u32,
    release_ps: Ps,
    terminal_ps: Option<Ps>,
    latency_ps: Option<Ps>,
    outcome: String,
}
