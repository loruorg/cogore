//! Service identity (link `mtls`), database grants (link `grant`) and
//! compromised parts (`compromise` events).
//!
//! A level with no such link, event or target makes no state here and
//! changes no result. The module makes no random draw.
//!
//! Laws:
//! - Mutual TLS: each new connection on a link with `mtls` costs the target
//!   part `HANDSHAKE_MS` of CPU (certificate checks). The new connection share
//!   is the link law that also adds handshake round trips (pool keep-alive
//!   and idle timeout).
//! - `unauthenticatedCalls`: calls on links between services (the source is
//!   not a client and the target is not an outside API) with no mutual TLS.
//! - Grant `read`: a data part rejects the writes that arrive on the link.
//!   `write`, `admin` and no grant allow all calls.
//! - Compromise: from the event time, the part sends `rate` row changes per
//!   second (default 100) on each of its links to a data part. A read grant,
//!   a cut link or an unavailable target stops them. `compromisedRows`
//!   counts the changed rows.
use cogore_content::{
    BehaviourKind, BoardSnapshot, Event, Grant, LevelSpec, Metric, Stars, Target,
};

use crate::resources::Resources;

/// Server CPU for one mutual TLS handshake, in ms.
pub(crate) const HANDSHAKE_MS: f64 = 1.5;
const DEFAULT_RATE: f64 = 100.0;

#[derive(Clone, Debug, Default)]
pub(crate) struct Access {
    enabled: bool,
    classes: usize,
    /// Per link: mutual TLS, read grant, service link, data target, source part.
    mtls: Vec<bool>,
    read_grant: Vec<bool>,
    internal: Vec<bool>,
    data: Vec<bool>,
    from: Vec<usize>,
    to: Vec<usize>,
    /// Per part and class: handshake CPU ms x requests per second this tick.
    handshake: Vec<f64>,
    /// Per link: calls with no mutual TLS over the run.
    calls: Vec<f64>,
    /// Per link: writes that a read grant rejected over the run.
    rejected: Vec<f64>,
    /// Per part: compromise start (negative: not compromised) and rate.
    since: Vec<f64>,
    rate: Vec<f64>,
    /// Per link: rows that a compromised part changed.
    rows: Vec<f64>,
}

fn targets(level: &LevelSpec) -> impl Iterator<Item = Metric> + '_ {
    let Stars { third, .. } = &level.stars;
    level
        .targets
        .iter()
        .map(|Target { metric, .. }| *metric)
        .chain(std::iter::once(third.metric))
}

impl Access {
    pub fn new(level: &LevelSpec, board: &BoardSnapshot, data: &Resources) -> Self {
        let events = level.events.iter().chain(
            level
                .survive
                .iter()
                .flat_map(|survive| survive.waves.iter().flat_map(|wave| &wave.events)),
        );
        let used = board
            .connections
            .iter()
            .any(|link| link.mtls || link.grant.is_some())
            || events
                .into_iter()
                .any(|event| matches!(event, Event::Compromise { .. }))
            || targets(level).any(|metric| {
                matches!(
                    metric,
                    Metric::UnauthenticatedCalls | Metric::CompromisedRows
                )
            });
        if !used {
            return Self::default();
        }
        let index = |id: &str| {
            board
                .parts
                .iter()
                .position(|part| part.id == id)
                .expect("validated link end")
        };
        let kind = |part: usize| data.catalog.parts[&board.parts[part].part_type].behaviour;
        let from: Vec<usize> = board
            .connections
            .iter()
            .map(|link| index(&link.from.node))
            .collect();
        let to: Vec<usize> = board
            .connections
            .iter()
            .map(|link| index(&link.to.node))
            .collect();
        let links = board.connections.len();
        let classes = level.traffic.classes.len();
        Self {
            enabled: true,
            classes,
            // Mutual TLS needs TLS: with TLS off the link has no identity.
            mtls: board
                .connections
                .iter()
                .map(|link| link.mtls && link.tls)
                .collect(),
            read_grant: board
                .connections
                .iter()
                .map(|link| link.grant == Some(Grant::Read))
                .collect(),
            internal: (0..links)
                .map(|link| {
                    kind(from[link]) != BehaviourKind::Client
                        && !board.parts[to[link]].part_type.starts_with("ext.")
                        && board.connections[link].from.port != "backup"
                })
                .collect(),
            data: (0..links).map(|link| is_data(kind(to[link]))).collect(),
            from,
            to,
            handshake: vec![0.0; board.parts.len() * classes],
            calls: vec![0.0; links],
            rejected: vec![0.0; links],
            since: vec![-1.0; board.parts.len()],
            rate: vec![0.0; board.parts.len()],
            rows: vec![0.0; links],
        }
    }

    pub fn enabled(&self) -> bool {
        self.enabled
    }

    /// Keep run totals and compromised parts when a checkpoint changes the board.
    pub fn carry_from(
        &mut self,
        old: &Self,
        old_links: &[String],
        new_links: &[String],
        old_parts: &[String],
        new_parts: &[String],
    ) {
        if !self.enabled || !old.enabled {
            return;
        }
        for (new, id) in new_links.iter().enumerate() {
            if let Some(old_index) = old_links.iter().position(|old| old == id) {
                self.calls[new] = old.calls[old_index];
                self.rejected[new] = old.rejected[old_index];
                self.rows[new] = old.rows[old_index];
            }
        }
        // Totals of removed links stay in the run.
        let kept = |old_index: usize| new_links.contains(&old_links[old_index]);
        if let Some(first) = self.calls.first_mut() {
            for old_index in (0..old_links.len()).filter(|index| !kept(*index)) {
                *first += old.calls[old_index];
            }
        }
        if let Some(first) = self.rows.first_mut() {
            for old_index in (0..old_links.len()).filter(|index| !kept(*index)) {
                *first += old.rows[old_index];
            }
        }
        for (new, id) in new_parts.iter().enumerate() {
            if let Some(old_index) = old_parts.iter().position(|old| old == id) {
                self.since[new] = old.since[old_index];
                self.rate[new] = old.rate[old_index];
            }
        }
    }

    /// A link with a read grant into a data part: writes do not pass.
    pub fn blocks_writes(&self, link: usize) -> bool {
        self.enabled && self.read_grant[link] && self.data[link]
    }

    /// After a link serves. `delivered(class)` gives delivered requests per
    /// second, `writes` the rejected write rate and `ratio` the new
    /// connection share.
    pub fn on_link(
        &mut self,
        link: usize,
        delivered: impl Fn(usize) -> f64,
        rejected_writes: f64,
        ratio: f64,
        dt: f64,
    ) {
        if !self.enabled {
            return;
        }
        let total: f64 = (0..self.classes).map(&delivered).sum();
        if self.mtls[link] {
            let target = self.to[link] * self.classes;
            for class in 0..self.classes {
                self.handshake[target + class] += delivered(class) * ratio * HANDSHAKE_MS;
            }
        } else if self.internal[link] {
            self.calls[link] += total * dt;
        }
        self.rejected[link] += rejected_writes * dt;
    }

    /// Handshake CPU ms for each request of a class at a part this tick.
    /// It clears the part sum, so call it once for each part and class.
    pub fn take_handshake(&mut self, part: usize, class: usize, rate: f64) -> f64 {
        if !self.enabled {
            return 0.0;
        }
        let cell = part * self.classes + class;
        let work = std::mem::take(&mut self.handshake[cell]);
        if rate > 0.0 { work / rate } else { 0.0 }
    }

    pub fn compromise(&mut self, part: usize, now: f64, rate: Option<f64>) {
        if self.enabled && self.since[part] < 0.0 {
            self.since[part] = now;
            self.rate[part] = rate.unwrap_or(DEFAULT_RATE).max(0.0);
        }
    }

    /// Row changes of compromised parts this tick. `open(link)` tells if a
    /// link is not cut and its target is available.
    pub fn advance(&mut self, now: f64, dt: f64, open: impl Fn(usize) -> bool) {
        if !self.enabled {
            return;
        }
        for link in 0..self.rows.len() {
            let source = self.from[link];
            if self.since[source] >= 0.0
                && self.since[source] <= now + 1e-9
                && self.data[link]
                && !self.read_grant[link]
                && open(link)
            {
                self.rows[link] += self.rate[source] * dt;
            }
        }
    }

    pub fn unauthenticated_calls(&self) -> f64 {
        self.calls.iter().sum()
    }

    pub fn compromised_rows(&self) -> f64 {
        self.rows.iter().sum()
    }

    /// The link with the largest count for a metric, for the postmortem.
    pub fn cause(&self, metric: Metric) -> Option<(usize, usize, f64)> {
        let values = match metric {
            Metric::UnauthenticatedCalls => &self.calls,
            Metric::CompromisedRows => &self.rows,
            _ => &self.rejected,
        };
        values
            .iter()
            .enumerate()
            .filter(|(_, value)| **value > 0.0)
            .max_by(|a, b| a.1.total_cmp(b.1))
            .map(|(link, value)| {
                let part = if metric == Metric::CompromisedRows {
                    self.from[link]
                } else {
                    self.to[link]
                };
                (link, part, *value)
            })
    }
}

/// Parts that keep rows: databases, stores, search and analytics.
pub(crate) fn is_data(kind: BehaviourKind) -> bool {
    matches!(
        kind,
        BehaviourKind::SqlDb
            | BehaviourKind::KvDb
            | BehaviourKind::ObjectStore
            | BehaviourKind::Search
            | BehaviourKind::Olap
            | BehaviourKind::VectorDb
    )
}

#[cfg(feature = "replay-state")]
mod replay {
    use super::Access;
    use crate::replay_codec::{CodecError, Reader, Result, Writer};
    use crate::replay_fields::State;

    /// A level with no identity, grant or compromise facts writes no bytes.
    impl State for Access {
        fn save(&self, out: &mut Writer<'_>) -> Result<()> {
            if !self.enabled {
                return Ok(());
            }
            for value in self
                .handshake
                .iter()
                .chain(&self.calls)
                .chain(&self.rejected)
                .chain(&self.since)
                .chain(&self.rate)
                .chain(&self.rows)
            {
                out.f64(*value)?;
            }
            Ok(())
        }
        fn validate(&self, input: &mut Reader<'_>) -> Result<()> {
            if !self.enabled {
                return Ok(());
            }
            let count = self.handshake.len()
                + self.calls.len()
                + self.rejected.len()
                + self.since.len()
                + self.rate.len()
                + self.rows.len();
            for _ in 0..count {
                if !input.f64()?.is_finite() {
                    return Err(CodecError::InvalidValue);
                }
            }
            Ok(())
        }
        fn apply(&mut self, input: &mut Reader<'_>) -> Result<()> {
            if !self.enabled {
                return Ok(());
            }
            for value in self
                .handshake
                .iter_mut()
                .chain(self.calls.iter_mut())
                .chain(self.rejected.iter_mut())
                .chain(self.since.iter_mut())
                .chain(self.rate.iter_mut())
                .chain(self.rows.iter_mut())
            {
                *value = input.f64()?;
            }
            Ok(())
        }
    }
}
