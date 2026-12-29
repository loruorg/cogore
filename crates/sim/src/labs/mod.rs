//! Deterministic discrete labs. Replay states contain measured model state.
pub mod checked_queue;
pub mod clock;
pub mod path;
pub mod raft;
pub mod tx;
pub mod work_queue;
pub mod work_queue_v2;

use crate::{
    LabAnomaly, LabAnomalyKind, LabKind, LabMetrics, LabResult, LabStep, LabValue, SimError,
};
use cogore_content::{Event, LabSpec, Metric};
use std::collections::BTreeMap;

pub fn run(spec: &LabSpec, seed: u64, events: &[Event]) -> Result<LabResult, SimError> {
    run_with_authored(spec, None, seed, events)
}

/// Scored Raft settings cannot move the authored work outside its fault window.
pub(crate) fn run_scored(
    authored: &LabSpec,
    selected: &LabSpec,
    seed: u64,
    events: &[Event],
) -> Result<LabResult, SimError> {
    run_with_authored(selected, Some(authored), seed, events)
}

fn run_with_authored(
    spec: &LabSpec,
    authored: Option<&LabSpec>,
    seed: u64,
    events: &[Event],
) -> Result<LabResult, SimError> {
    cogore_content::validate::validate_lab(spec)
        .map_err(|error| SimError::Invalid(error.to_string()))?;
    if events
        .iter()
        .any(|event| !event.at().is_finite() || event.at() < 0.0)
    {
        return Err(SimError::Invalid("Lab event time is invalid".into()));
    }
    match spec {
        LabSpec::Path { .. } => Err(SimError::Invalid(
            "The Path model requires a checked Path pack session.".into(),
        )),
        LabSpec::WorkQueue { .. } | LabSpec::WorkQueueV2 { .. } => Err(SimError::Invalid(
            "The work queue model requires a checked board session.".into(),
        )),
        LabSpec::Tx { .. } => {
            if !events.is_empty() {
                return Err(SimError::Invalid(
                    "Transaction labs use the operation schedule, not timed events".into(),
                ));
            }
            tx::run(spec, seed)
        }
        LabSpec::Raft { .. } => {
            raft::run_with_workload(spec, authored.unwrap_or(spec), seed, events)
        }
        LabSpec::Clock { .. } => clock::run(spec, events),
    }
}

/// Return only metrics that the lab measures. Other targets need the main engine.
pub fn metric(result: &LabResult, metric: Metric) -> Option<f64> {
    let anomaly = match metric {
        Metric::DirtyReads => Some(LabAnomalyKind::DirtyRead),
        Metric::NonRepeatableReads => Some(LabAnomalyKind::NonRepeatableRead),
        Metric::LostUpdates => Some(LabAnomalyKind::LostUpdate),
        Metric::WriteSkew => Some(LabAnomalyKind::WriteSkew),
        Metric::Phantoms => Some(LabAnomalyKind::Phantom),
        _ => None,
    };
    if let Some(kind) = anomaly {
        return Some(
            result
                .anomalies
                .iter()
                .filter(|item| item.kind == kind)
                .count() as f64,
        );
    }
    match metric {
        Metric::LostWrites => Some(f64::from(
            result.metrics.lost_writes + result.metrics.lost_entries,
        )),
        Metric::SplitBrainWrites => Some(f64::from(result.metrics.stale_leader_writes)),
        Metric::DataMismatches => Some(
            f64::from(result.metrics.conflicts)
                + result
                    .anomalies
                    .iter()
                    .filter(|anomaly| anomaly.kind == LabAnomalyKind::InvariantViolation)
                    .count() as f64,
        ),
        // Public timing targets use seconds; lab replay timestamps stay in milliseconds.
        Metric::Rto => result
            .metrics
            .election_time_ms
            .map(|ms| ms / 1_000.0)
            .or_else(|| {
                // No completed election is a measured lower bound, not an unsupported metric.
                // The incomplete Raft result still fails the run.
                (result.kind == LabKind::Raft).then(|| {
                    result
                        .steps
                        .last()
                        .map_or(0.0, |step| step.time_ms / 1_000.0)
                })
            }),
        Metric::CompletionTime => Some(
            result
                .steps
                .last()
                .map_or(0.0, |step| step.time_ms / 1_000.0),
        ),
        _ => None,
    }
}

/// Step through a deterministic run. The next state is the state after one model action.
pub struct Replay {
    result: LabResult,
    cursor: usize,
}
impl Replay {
    pub fn new(spec: &LabSpec, seed: u64, events: &[Event]) -> Result<Self, SimError> {
        Ok(Self {
            result: run(spec, seed, events)?,
            cursor: 0,
        })
    }
    pub fn step(&mut self) -> Option<&LabStep> {
        let step = self.result.steps.get(self.cursor)?;
        self.cursor += 1;
        Some(step)
    }
    pub fn position(&self) -> usize {
        self.cursor
    }
    pub fn complete(&self) -> bool {
        self.cursor == self.result.steps.len()
    }
    pub fn result(&self) -> Option<&LabResult> {
        self.complete().then_some(&self.result)
    }
    pub fn reset(&mut self) {
        self.cursor = 0;
    }
}

pub(crate) fn empty(kind: LabKind) -> LabResult {
    LabResult {
        kind,
        steps: vec![],
        anomalies: vec![],
        metrics: LabMetrics::default(),
        complete: false,
        pass: false,
    }
}
pub(crate) fn step(
    result: &mut LabResult,
    time_ms: f64,
    actor: &str,
    action: &str,
    state: BTreeMap<String, LabValue>,
) {
    result.steps.push(LabStep {
        step: result.steps.len() as u32,
        time_ms,
        actor: actor.into(),
        action: action.into(),
        text_key: format!(
            "lab.{}.{}",
            match result.kind {
                LabKind::WorkQueue => "workQueue",
                LabKind::Tx => "tx",
                LabKind::Raft => "raft",
                LabKind::Clock => "clock",
            },
            action
        ),
        state,
    });
}
pub(crate) fn anomaly(
    result: &mut LabResult,
    kind: LabAnomalyKind,
    actors: Vec<String>,
    key: &str,
) {
    let mut actors = actors;
    actors.sort();
    actors.dedup();
    if !result
        .anomalies
        .iter()
        .any(|item| item.kind == kind && item.actors == actors)
    {
        result.anomalies.push(LabAnomaly {
            kind,
            step: result.steps.len() as u32,
            actors,
            text_key: key.into(),
        });
    }
}

pub fn connection_id(a: &str, b: &str) -> String {
    if a < b {
        format!("{a}->{b}")
    } else {
        format!("{b}->{a}")
    }
}

pub(crate) fn alive(id: &str, initial: bool, now: f64, events: &[Event]) -> bool {
    let recovered = events
        .iter()
        .filter_map(|event| match event {
            Event::Recover {
                at,
                part: Some(part),
                ..
            } if part == id && *at <= now => Some(*at),
            _ => None,
        })
        .max_by(f64::total_cmp);
    let base = initial || recovered.is_some();
    base&&!events.iter().any(|event|matches!(event,Event::Fail {at,part:Some(part),duration,..} if part==id&&*at<=now&&recovered.is_none_or(|recovery|*at>recovery)&&duration.is_none_or(|duration|now<*at+duration)))
}
pub(crate) fn connected(a: &str, b: &str, now: f64, events: &[Event]) -> bool {
    if a == b {
        return true;
    }
    let id = connection_id(a, b);
    let healed = events
        .iter()
        .filter_map(|event| match event {
            Event::Heal { at, connection } if connection == &id && *at <= now => Some(*at),
            _ => None,
        })
        .max_by(f64::total_cmp);
    !events.iter().any(|event| match event {
        Event::Partition {
            at,
            a: left,
            b: right,
            duration,
        } => {
            *at <= now
                && now < *at + duration
                && ((left == a && right == b) || (left == b && right == a))
        }
        Event::Cut {
            at,
            connection,
            duration,
        } => {
            connection == &id
                && *at <= now
                && healed.is_none_or(|heal| *at > heal)
                && duration.is_none_or(|duration| now < *at + duration)
        }
        _ => false,
    })
}

pub(crate) fn validate_events(
    ids: &[String],
    events: &[Event],
    clock: bool,
) -> Result<(), SimError> {
    for event in events {
        let valid = match event {
            Event::Fail {
                part: Some(id),
                zone: None,
                duration,
                ..
            } => {
                ids.contains(id)
                    && duration.is_none_or(|duration| duration.is_finite() && duration > 0.0)
            }
            Event::Recover {
                part: Some(id),
                zone: None,
                ..
            } => ids.contains(id),
            Event::Partition { a, b, duration, .. } => {
                ids.contains(a)
                    && ids.contains(b)
                    && a != b
                    && duration.is_finite()
                    && *duration > 0.0
            }
            Event::Cut {
                connection,
                duration,
                ..
            } => {
                ids.iter().any(|a| {
                    ids.iter()
                        .any(|b| a != b && connection_id(a, b) == *connection)
                }) && duration.is_none_or(|duration| duration.is_finite() && duration > 0.0)
            }
            Event::Heal { connection, .. } => ids.iter().any(|a| {
                ids.iter()
                    .any(|b| a != b && connection_id(a, b) == *connection)
            }),
            Event::ClockSkew { part, ms, .. } => clock && ids.contains(part) && ms.is_finite(),
            Event::ConfigChange { part, props, .. } => {
                !clock
                    && ids.contains(part)
                    && props.keys().all(|key| {
                        matches!(
                            key.as_str(),
                            "heartbeatMs" | "electionMinMs" | "electionMaxMs"
                        )
                    })
            }
            _ => false,
        };
        if !valid {
            return Err(SimError::Invalid(
                "Lab event has an unknown actor, link, or unsupported action".into(),
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod authored_timing_tests {
    use super::*;
    use cogore_content::RaftNode;

    #[test]
    fn scored_timers_do_not_move_work_or_extend_the_observation_window() {
        let authored = LabSpec::Raft {
            nodes: (0..3)
                .map(|i| RaftNode {
                    id: format!("n{i}"),
                    alive: true,
                })
                .collect(),
            heartbeat_ms: 50.0,
            election_min_ms: 150.0,
            election_max_ms: 300.0,
            fencing: false,
            entries: (0..12).map(|i| format!("change-{i}")).collect(),
        };
        let events: Vec<_> = ["n0", "n2"]
            .into_iter()
            .map(|other| Event::Partition {
                at: 0.8,
                a: "n1".into(),
                b: other.into(),
                duration: 1.0,
            })
            .collect();
        let mut selected = authored.clone();
        let LabSpec::Raft {
            election_max_ms, ..
        } = &mut selected
        else {
            panic!("raft")
        };
        *election_max_ms = 10_000.0;
        let explicit = run(&selected, 17, &events).unwrap();
        let scored = run_scored(&authored, &selected, 17, &events).unwrap();
        assert!(
            explicit
                .steps
                .iter()
                .find(|s| s.action == "clientWrite")
                .unwrap()
                .time_ms
                >= 20_000.0
        );
        assert!(explicit.steps.last().unwrap().time_ms > 60_000.0);
        assert!(scored.steps.last().unwrap().time_ms < 4_000.0);
        assert!(
            scored
                .steps
                .iter()
                .find(|s| s.action == "clientWrite")
                .unwrap()
                .time_ms
                < 800.0
        );
        let raw = run(&authored, 17, &events).unwrap();
        let unchanged = run_scored(&authored, &authored, 17, &events).unwrap();
        assert_eq!(
            serde_json::to_value(raw).unwrap(),
            serde_json::to_value(unchanged).unwrap()
        );
    }
}
