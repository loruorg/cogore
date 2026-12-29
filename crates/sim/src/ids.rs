//! Id generation (`TrafficClass.ids`) and unique handle claims
//! (`TrafficClass.claims`).
//!
//! A level with no id or claim facts makes no state here and changes no
//! result. Only the stop of an id request at its minter draws a random number.
//!
//! Id laws. The minter of a request is the first part on its path with the
//! prop `idScheme`:
//! - `random`: the minter makes the id alone. Ids are unique but have no
//!   time order: an id can sort before any older id (`idDisorder` = the run
//!   time so far).
//! - `counter`: the request goes on to the counter store, the first database
//!   on the minter path (or the minter itself, with no database). Each counter
//!   store counts on its own, so with k counter stores `minted x (k - 1) / k`
//!   ids are duplicates. One counter store keeps the order.
//! - `timeNode`: time, node bits and a sequence. Ids are unique. The order
//!   error is the largest clock offset (`skewMs`) between two minters.
//! - `blockLease`: the minter leases `blockSize` ids from the counter store,
//!   so `1 / blockSize` of the requests go on to it. Unique with one counter
//!   store; the order error is the time that one block lasts at a minter.
//! - Minters with different schemes make ids that do not sort together.
//!
//! Claim laws (a class with `claims` writes to the databases on its path):
//! - A database with `conditionalWrites` rejects a second claim of a handle.
//!   With no conditional writes, two claims inside the race window (two
//!   times the slowest link into the database) both win.
//! - Two classes that send the same handle to different databases can both
//!   win it. Classes that use the same set of databases split the handles in
//!   the same way. For classes i and j the share of handles that go to
//!   different databases is `1 - shared / (count_i x count_j)`. The databases
//!   copy claims to each other after `replicaLagS`, or after the end of a
//!   partition between them. Duplicates per second:
//!   `rate_i x rate_j x share x window / handles`.
use cogore_content::{BehaviourKind, BoardSnapshot, IdSpec, LevelSpec, TrafficClass};

use crate::{
    SimError,
    board_check::{flag, number, text},
    resources::Resources,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Scheme {
    Random,
    Counter,
    TimeNode,
    BlockLease,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Ids {
    enabled: bool,
    classes: usize,
    id_spec: Vec<Option<IdSpec>>,
    /// Per part: the id scheme of a part with the prop.
    scheme: Vec<Option<Scheme>>,
    /// Per part and class: the part mints the ids of the class.
    minter: Vec<bool>,
    /// Per part: its counter store.
    counter: Vec<usize>,
    duplicates: f64,
    disorder_ms: f64,
    id_part: Option<usize>,
    disorder_part: Option<usize>,
    // Claims.
    handles: Vec<Option<f64>>,
    /// Per class: the first databases on its paths (from the board links).
    claim_stores: Vec<Vec<usize>>,
    store: Vec<bool>,
    conditional: Vec<bool>,
    lag_s: Vec<f64>,
    race_s: Vec<f64>,
    /// Active partitions: start, end and the two sides (part flags).
    partitions: Vec<(f64, f64, Vec<bool>, Vec<bool>)>,
    claim_duplicates: f64,
    claim_part: Option<usize>,
}

impl Ids {
    /// `edges` lists the request links: source, target and latency in ms.
    pub fn new(
        level: &LevelSpec,
        board: &BoardSnapshot,
        data: &Resources,
        edges: &[(usize, usize, f64)],
        sources: &[Option<usize>],
    ) -> Result<Self, SimError> {
        let traffic = &level.traffic.classes;
        for class in traffic {
            check_class(class)?;
        }
        if traffic
            .iter()
            .all(|class| class.ids.is_none() && class.claims.is_none())
        {
            return Ok(Self::default());
        }
        if !crate::ext::ON {
            return Err(crate::ext::needed());
        }
        let parts = board.parts.len();
        let classes = traffic.len();
        let kind = |part: usize| data.catalog.parts[&board.parts[part].part_type].behaviour;
        let store: Vec<bool> = (0..parts)
            .map(|part| matches!(kind(part), BehaviourKind::SqlDb | BehaviourKind::KvDb))
            .collect();
        let scheme: Vec<Option<Scheme>> = board
            .parts
            .iter()
            .map(|part| {
                data.catalog.parts[&part.part_type]
                    .props
                    .contains_key("idScheme")
                    .then(|| match text(&part.props, "idScheme", "random") {
                        "counter" => Scheme::Counter,
                        "timeNode" => Scheme::TimeNode,
                        "blockLease" => Scheme::BlockLease,
                        _ => Scheme::Random,
                    })
            })
            .collect();
        let next = |part: usize| edges.iter().filter(move |edge| edge.0 == part);
        // The first part with a scheme on each path from the class source.
        let mut minter = vec![false; parts * classes];
        for (class, traffic) in traffic.iter().enumerate() {
            let (Some(_), Some(source)) = (&traffic.ids, sources[class]) else {
                continue;
            };
            let mut seen = vec![false; parts];
            let mut queue = vec![source];
            seen[source] = true;
            while let Some(part) = queue.pop() {
                if scheme[part].is_some() {
                    minter[part * classes + class] = true;
                    continue;
                }
                for edge in next(part) {
                    if !seen[edge.1] {
                        seen[edge.1] = true;
                        queue.push(edge.1);
                    }
                }
            }
        }
        // The counter store: the first database reachable from a minter.
        let counter = (0..parts)
            .map(|part| {
                let mut seen = vec![false; parts];
                let mut queue = std::collections::VecDeque::from([part]);
                seen[part] = true;
                while let Some(at) = queue.pop_front() {
                    if store[at] && at != part {
                        return at;
                    }
                    for edge in next(at) {
                        if !seen[edge.1] {
                            seen[edge.1] = true;
                            queue.push_back(edge.1);
                        }
                    }
                }
                part
            })
            .collect();
        // The first databases on the paths of each claim class. A cut link
        // does not change the handles that a class sends to each database.
        let claim_stores = traffic
            .iter()
            .enumerate()
            .map(|(class, traffic)| {
                let (Some(_), Some(source)) = (&traffic.claims, sources[class]) else {
                    return vec![];
                };
                let mut seen = vec![false; parts];
                let mut queue = vec![source];
                let mut found = vec![];
                seen[source] = true;
                while let Some(part) = queue.pop() {
                    if store[part] {
                        found.push(part);
                        continue;
                    }
                    for edge in next(part) {
                        if !seen[edge.1] {
                            seen[edge.1] = true;
                            queue.push(edge.1);
                        }
                    }
                }
                found.sort_unstable();
                found
            })
            .collect();
        let race_s = (0..parts)
            .map(|part| {
                2.0 * edges
                    .iter()
                    .filter(|edge| edge.1 == part)
                    .map(|edge| edge.2)
                    .fold(0.0, f64::max)
                    / 1000.0
            })
            .collect();
        Ok(Self {
            enabled: true,
            classes,
            id_spec: traffic.iter().map(|class| class.ids.clone()).collect(),
            scheme,
            minter,
            counter,
            duplicates: 0.0,
            disorder_ms: 0.0,
            id_part: None,
            disorder_part: None,
            handles: traffic
                .iter()
                .map(|class| class.claims.as_ref().map(|claims| claims.handles))
                .collect(),
            conditional: board
                .parts
                .iter()
                .map(|part| flag(&part.props, "conditionalWrites", false))
                .collect(),
            lag_s: board
                .parts
                .iter()
                .map(|part| number(&part.props, "replicaLagS", 0.1).max(0.0))
                .collect(),
            store,
            claim_stores,
            race_s,
            partitions: vec![],
            claim_duplicates: 0.0,
            claim_part: None,
        })
    }

    pub fn enabled(&self) -> bool {
        crate::ext::ON && self.enabled
    }

    pub fn carry_from(&mut self, old: &Self) {
        if !self.enabled() || !old.enabled() {
            return;
        }
        self.duplicates = old.duplicates;
        self.disorder_ms = old.disorder_ms;
        self.claim_duplicates = old.claim_duplicates;
        self.partitions.clone_from(&old.partitions);
        if self
            .partitions
            .iter()
            .any(|(_, _, a, _)| a.len() != self.store.len())
        {
            self.partitions.clear();
        }
    }

    /// Share of the id requests of a class that go on past this part.
    pub fn forward(&self, part: usize, class: usize) -> f64 {
        if !self.enabled() || !self.minter[part * self.classes + class] {
            return 1.0;
        }
        match self.scheme[part] {
            Some(Scheme::Counter) | None => 1.0,
            Some(Scheme::BlockLease) => {
                1.0 / self.id_spec[class]
                    .as_ref()
                    .map_or(1000.0, |spec| spec.block_size)
                    .max(1.0)
            }
            Some(Scheme::TimeNode | Scheme::Random) => 0.0,
        }
    }

    pub fn partition(&mut self, start: f64, end: f64, a: Vec<bool>, b: Vec<bool>) {
        if self.enabled() && self.handles.iter().any(Option::is_some) {
            self.partitions.push((start, end, a, b));
        }
    }

    /// After the parts serve. `served(part, class)` gives requests per second.
    pub fn advance(&mut self, now: f64, dt: f64, served: impl Fn(usize, usize) -> f64) {
        if !self.enabled() {
            return;
        }
        self.advance_ids(now, dt, &served);
        self.advance_claims(now, dt, &served);
    }

    fn advance_ids(&mut self, now: f64, dt: f64, served: &impl Fn(usize, usize) -> f64) {
        let parts = self.scheme.len();
        // (part, scheme, skew, minted per second)
        let mut minters: Vec<(usize, Scheme, f64, f64)> = vec![];
        for part in 0..parts {
            let Some(scheme) = self.scheme[part] else {
                continue;
            };
            let mut minted = 0.0;
            let mut skew: Option<f64> = None;
            for class in 0..self.classes {
                if self.minter[part * self.classes + class] {
                    let rate = served(part, class);
                    if rate > 0.0 {
                        minted += rate;
                        let offset = self.id_spec[class].as_ref().map_or(0.0, |s| s.skew_ms);
                        skew = Some(skew.map_or(offset, |old: f64| old.max(offset)));
                    }
                }
            }
            if let Some(skew) = skew {
                minters.push((part, scheme, skew, minted));
            }
        }
        let Some(&(first, scheme, ..)) = minters.first() else {
            return;
        };
        let counted = |scheme: Scheme| matches!(scheme, Scheme::Counter | Scheme::BlockLease);
        let mut stores: Vec<usize> = minters
            .iter()
            .filter(|minter| counted(minter.1))
            .map(|minter| self.counter[minter.0])
            .collect();
        stores.sort_unstable();
        stores.dedup();
        if stores.len() > 1 {
            let minted: f64 = minters
                .iter()
                .filter(|minter| counted(minter.1))
                .map(|minter| minter.3)
                .sum();
            let count = stores.len() as f64;
            self.duplicates += minted * dt * (count - 1.0) / count;
            self.id_part = Some(stores[1]);
        }
        let elapsed = (now + dt) * 1000.0;
        let (disorder, part) = if let Some(random) = minters
            .iter()
            .find(|minter| minter.1 == Scheme::Random || minter.1 != scheme)
        {
            (elapsed, random.0)
        } else {
            match scheme {
                Scheme::TimeNode => {
                    let high = minters
                        .iter()
                        .max_by(|a, b| a.2.total_cmp(&b.2))
                        .expect("a minter");
                    let low = minters
                        .iter()
                        .map(|minter| minter.2)
                        .fold(f64::MAX, f64::min);
                    (high.2 - low, high.0)
                }
                _ if stores.len() > 1 => (elapsed, first),
                Scheme::BlockLease => minters
                    .iter()
                    .map(|minter| {
                        let block = self
                            .id_spec
                            .iter()
                            .flatten()
                            .map(|spec| spec.block_size)
                            .fold(1.0, f64::max);
                        (block / minter.3.max(1e-9) * 1000.0, minter.0)
                    })
                    .max_by(|a, b| a.0.total_cmp(&b.0))
                    .expect("a minter"),
                _ => (0.0, first),
            }
        };
        if disorder > self.disorder_ms {
            self.disorder_ms = disorder.min(elapsed);
            self.disorder_part = Some(part);
        }
    }

    fn advance_claims(&mut self, now: f64, dt: f64, served: &impl Fn(usize, usize) -> f64) {
        let parts = self.store.len();
        let claim_classes: Vec<usize> = (0..self.classes)
            .filter(|class| self.handles[*class].is_some())
            .collect();
        if claim_classes.is_empty() {
            return;
        }
        self.partitions.retain(|(_, end, ..)| *end > now);
        // Per class: its stores and its claim rate.
        let sets: Vec<(&Vec<usize>, f64)> = claim_classes
            .iter()
            .map(|class| {
                let stores = &self.claim_stores[*class];
                let claims = stores.iter().map(|part| served(*part, *class)).sum();
                (stores, claims)
            })
            .collect();
        let mut added = 0.0;
        let mut cause = None;
        for i in 0..claim_classes.len() {
            for j in i + 1..claim_classes.len() {
                let ((a, rate_a), (b, rate_b)) = (&sets[i], &sets[j]);
                if *rate_a <= 0.0 || *rate_b <= 0.0 || a == b {
                    continue;
                }
                let shared = a.iter().filter(|part| b.contains(part)).count() as f64;
                let share = 1.0 - shared / (a.len() * b.len()) as f64;
                let mut window = a
                    .iter()
                    .chain(b.iter())
                    .map(|part| self.lag_s[*part])
                    .fold(0.0, f64::max);
                for (start, _, side_a, side_b) in &self.partitions {
                    let split = a.iter().any(|x| {
                        b.iter().any(|y| {
                            x != y && ((side_a[*x] && side_b[*y]) || (side_b[*x] && side_a[*y]))
                        })
                    });
                    if split && *start <= now + 1e-9 {
                        window = window.max(now + dt - start);
                    }
                }
                let handles = self.handles[claim_classes[i]]
                    .unwrap_or(1.0)
                    .min(self.handles[claim_classes[j]].unwrap_or(1.0))
                    .max(1.0);
                let value = rate_a * rate_b * share * window / handles * dt;
                if value > 0.0 {
                    added += value;
                    cause = b.iter().find(|part| !a.contains(part)).copied().or(cause);
                }
            }
        }
        for part in (0..parts).filter(|part| self.store[*part] && !self.conditional[*part]) {
            let mut claims = 0.0;
            let mut handles = f64::MAX;
            for class in &claim_classes {
                let value = served(part, *class);
                if value > 0.0 {
                    claims += value;
                    handles = handles.min(self.handles[*class].unwrap_or(1.0));
                }
            }
            if claims > 0.0 {
                let value =
                    claims * claims * (self.race_s[part] + 0.001) / (2.0 * handles.max(1.0)) * dt;
                added += value;
                cause = Some(part);
            }
        }
        if added > 0.0 {
            self.claim_duplicates += added;
            if self.claim_part.is_none() {
                self.claim_part = cause;
            }
        }
    }

    pub fn duplicate_ids(&self) -> f64 {
        self.duplicates
    }

    pub fn disorder_ms(&self) -> f64 {
        self.disorder_ms
    }

    pub fn claim_duplicates(&self) -> f64 {
        self.claim_duplicates
    }

    /// The part to name in the postmortem for an id or claim metric.
    pub fn cause(&self, metric: cogore_content::Metric) -> Option<usize> {
        match metric {
            cogore_content::Metric::DuplicateIds => self.id_part,
            cogore_content::Metric::IdDisorder => self.disorder_part,
            _ => self.claim_part,
        }
    }
}

fn check_class(class: &TrafficClass) -> Result<(), SimError> {
    let valid = class.ids.as_ref().is_none_or(|ids| {
        ids.skew_ms.is_finite() && ids.block_size.is_finite() && ids.block_size >= 1.0
    }) && class
        .claims
        .as_ref()
        .is_none_or(|claims| claims.handles.is_finite() && claims.handles >= 1.0);
    if valid {
        Ok(())
    } else {
        Err(SimError::Invalid(format!(
            "Id or claim facts on traffic class {} have a value out of range",
            class.id
        )))
    }
}

#[cfg(feature = "replay-state")]
mod replay {
    use super::Ids;
    use crate::replay_codec::{CodecError, Reader, Result, Writer};
    use crate::replay_fields::State;

    fn index(value: Option<usize>) -> f64 {
        value.map_or(-1.0, |value| value as f64)
    }
    fn read_index(value: f64) -> Option<usize> {
        (value >= 0.0).then_some(value as usize)
    }

    /// A level with no id or claim facts writes no bytes.
    impl State for Ids {
        fn save(&self, out: &mut Writer<'_>) -> Result<()> {
            if !self.enabled() {
                return Ok(());
            }
            for value in [
                self.duplicates,
                self.disorder_ms,
                self.claim_duplicates,
                index(self.id_part),
                index(self.disorder_part),
                index(self.claim_part),
            ] {
                out.f64(value)?;
            }
            out.f64(self.partitions.len() as f64)?;
            for (start, end, a, b) in &self.partitions {
                out.f64(*start)?;
                out.f64(*end)?;
                for flag in a.iter().chain(b) {
                    out.boolean(*flag)?;
                }
            }
            Ok(())
        }
        fn validate(&self, input: &mut Reader<'_>) -> Result<()> {
            if !self.enabled() {
                return Ok(());
            }
            for _ in 0..6 {
                if !input.f64()?.is_finite() {
                    return Err(CodecError::InvalidValue);
                }
            }
            let count = input.f64()?;
            if !(0.0..=1e6).contains(&count) {
                return Err(CodecError::InvalidValue);
            }
            for _ in 0..count as usize {
                input.f64()?;
                input.f64()?;
                for _ in 0..2 * self.store.len() {
                    input.boolean()?;
                }
            }
            Ok(())
        }
        fn apply(&mut self, input: &mut Reader<'_>) -> Result<()> {
            if !self.enabled() {
                return Ok(());
            }
            self.duplicates = input.f64()?;
            self.disorder_ms = input.f64()?;
            self.claim_duplicates = input.f64()?;
            self.id_part = read_index(input.f64()?);
            self.disorder_part = read_index(input.f64()?);
            self.claim_part = read_index(input.f64()?);
            let count = input.f64()? as usize;
            self.partitions.clear();
            for _ in 0..count {
                let start = input.f64()?;
                let end = input.f64()?;
                let mut a = vec![false; self.store.len()];
                let mut b = vec![false; self.store.len()];
                for flag in a.iter_mut().chain(b.iter_mut()) {
                    *flag = input.boolean()?;
                }
                self.partitions.push((start, end, a, b));
            }
            Ok(())
        }
    }
}
