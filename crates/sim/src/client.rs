//! Client devices and end-to-end keys (`TrafficClass.client`,
//! `TrafficClass.e2e`).
//!
//! A level with none of these makes no state here and changes no result.
//! The module makes no random draw.
//!
//! Laws (client):
//! - Per-user link: the request takes `reqBytes x 8 / uplinkMbps` and the
//!   response `bytes x 8 / downlinkMbps` on the user's own link. The bytes
//!   are the response after the compression of the first part, its
//!   `payloadFactor` and an image resize. This time adds to latency.
//! - Device time: `deviceMsPerMb` for each MB of response before compression.
//! - `payloadFactor` of a service part scales the response bytes of a client
//!   class on the links into that part.
//! - Image resize: an `edge.cdn` with `imageResize` sends `resizeFactor` of the
//!   response bytes to the client and bills its egress from those bytes. A
//!   cache miss at that CDN adds 40 ms per original MB to resize the image.
//! - Feed scroll: a SQL database with `pagination: offset` shows each reader
//!   the items that moved down while the reader read a page:
//!   min(pageSize, insertsPerS x pageSeconds) duplicates for each page.
//!   Keyset pagination shows none.
//! - Conflation: a `svc.ws-gateway` with `batchRequests` sends at most one
//!   update for each key and subscriber in each `intervalS`. Dropped updates
//!   count as superseded. Each sent update waits half an interval on average.
//!
//! Laws (keys):
//! - Prekeys: a security part (`sec.*`) on the path is the prekey store. Each
//!   device (the class keys) holds `burst` one-time prekeys and uploads
//!   `refillPerHour`. A session to a device with no prekey falls back.
//!   Popular devices (Zipf keys) run out first.
//! - Key holders: the `sec.kms` and `sec.secrets` parts that serve a private
//!   class hold keys that read its data.
//! - Signed links: a `store.object` with `signedUrls` rejects the requests of
//!   a class with `unsigned` (no valid link).
use cogore_content::{BehaviourKind, BoardSnapshot, LevelSpec, Metric, TrafficClass};

use crate::{
    SimError,
    board_check::{flag, number, text},
    resources::Resources,
};

const RESIZE_MS_PER_MB: f64 = 40.0;
/// Rank bands of a Zipf key population for the prekey pools.
const BANDS: usize = 48;

pub(crate) fn is_client(metric: Metric) -> bool {
    matches!(
        metric,
        Metric::PrekeyExhaustion | Metric::KeyHolders | Metric::SupersededUpdates
    )
}

/// Response bytes of a client class on a link into `target`: payloadFactor
/// of a service and the resize of a CDN. Other classes keep the old bytes.
pub(crate) fn response_factor(
    target: &cogore_content::Part,
    kind: BehaviourKind,
    class: &TrafficClass,
) -> f64 {
    let Some(client) = &class.client else {
        return 1.0;
    };
    match kind {
        BehaviourKind::Service | BehaviourKind::Lb | BehaviourKind::EdgeFn => {
            number(&target.props, "payloadFactor", 1.0).max(0.0)
        }
        BehaviourKind::Cdn if flag(&target.props, "imageResize", false) => client.resize_factor,
        _ => 1.0,
    }
}

#[derive(Clone, Debug, Default)]
struct Pool {
    /// Keys in each band and the share of sessions of one key in the band.
    keys: Vec<f64>,
    share: Vec<f64>,
    level: Vec<f64>,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Client {
    enabled: bool,
    classes: usize,
    specs: Vec<Option<cogore_content::ClientSpec>>,
    /// Per class: response bytes from the first part after the source, after
    /// its compression and before it (device work).
    first_bytes: Vec<f64>,
    raw_bytes: Vec<f64>,
    /// Per part: an edge.cdn with imageResize.
    resize: Vec<bool>,
    /// Per part and class: link forward factor of a conflating gateway.
    forward: Vec<f64>,
    conflate_wait_ms: Vec<f64>,
    superseded: f64,
    /// Per part: SQL database with offset pagination and its page size.
    offset_page: Vec<f64>,
    duplicates: f64,
    // Keys.
    prekey_store: Vec<bool>,
    pools: Vec<Option<Pool>>,
    refill: Vec<f64>,
    sessions: Vec<f64>,
    misses: Vec<f64>,
    private: Vec<bool>,
    key_part: Vec<bool>,
    holders: Vec<Vec<bool>>,
    /// Per part and class: a store with signed links rejects an unsigned class.
    reject: Vec<f64>,
    // Scratch of one sample.
    sample_resize: bool,
    sample_conflated: bool,
}

impl Client {
    pub fn new(
        level: &LevelSpec,
        board: &BoardSnapshot,
        data: &Resources,
    ) -> Result<Self, SimError> {
        let traffic = &level.traffic.classes;
        for class in traffic {
            check_class(class)?;
        }
        if traffic
            .iter()
            .all(|class| class.client.is_none() && class.e2e.is_none())
        {
            return Ok(Self::default());
        }
        if !crate::ext::ON {
            return Err(crate::ext::needed());
        }
        let classes = traffic.len();
        let parts = board.parts.len();
        let behaviour = |index: usize| data.catalog.parts[&board.parts[index].part_type].behaviour;
        let first: Vec<Option<usize>> = traffic
            .iter()
            .map(|class| {
                board
                    .connections
                    .iter()
                    .filter(|link| link.from.node == class.from)
                    .min_by(|a, b| a.id.cmp(&b.id))
                    .and_then(|link| board.parts.iter().position(|part| part.id == link.to.node))
            })
            .collect();
        let mut first_bytes = vec![0.0; classes];
        let mut raw_bytes = vec![0.0; classes];
        for (class, traffic) in traffic.iter().enumerate() {
            if let Some(target) = first[class] {
                let part = &board.parts[target];
                let factor = response_factor(part, behaviour(target), traffic);
                let factor = if behaviour(target) == BehaviourKind::Cdn {
                    1.0
                } else {
                    factor
                };
                raw_bytes[class] = traffic.resp_bytes as f64 * factor;
                first_bytes[class] = raw_bytes[class]
                    * crate::network::compression_factor(number(
                        &part.props,
                        "compressionLevel",
                        0.0,
                    ));
            }
        }
        let resize = board
            .parts
            .iter()
            .enumerate()
            .map(|(index, part)| {
                behaviour(index) == BehaviourKind::Cdn && flag(&part.props, "imageResize", false)
            })
            .collect();
        let mut forward = vec![1.0; parts * classes];
        let mut conflate_wait_ms = vec![0.0; parts * classes];
        for (index, part) in board.parts.iter().enumerate() {
            if part.part_type != "svc.ws-gateway" || !flag(&part.props, "batchRequests", false) {
                continue;
            }
            for (class, traffic) in traffic.iter().enumerate() {
                let Some(conflation) = traffic
                    .client
                    .as_ref()
                    .and_then(|client| client.conflation.as_ref())
                else {
                    continue;
                };
                let keys = conflation
                    .keys
                    .or(traffic.keys.as_ref().map(|keys| keys.count))
                    .unwrap_or(1)
                    .max(1) as f64;
                let zipf = traffic.keys.as_ref().map_or(0.0, |keys| keys.zipf);
                let interval = conflation.interval_s.max(0.001);
                let rate = traffic.rate.base.max(0.0);
                forward[index * classes + class] = sent_share(rate, keys, zipf, interval);
                conflate_wait_ms[index * classes + class] = interval * 500.0;
            }
        }
        let offset_page = board
            .parts
            .iter()
            .enumerate()
            .map(|(index, part)| {
                if behaviour(index) == BehaviourKind::SqlDb
                    && text(&part.props, "pagination", "offset") == "offset"
                {
                    number(&part.props, "pageSize", 50.0).max(1.0)
                } else {
                    0.0
                }
            })
            .collect();
        let prekey_store: Vec<bool> = board
            .parts
            .iter()
            .enumerate()
            .map(|(index, part)| {
                behaviour(index) == BehaviourKind::Security && part.part_type.starts_with("sec.")
            })
            .collect();
        let pools = traffic
            .iter()
            .map(|class| {
                class.e2e.as_ref()?.prekeys.as_ref()?;
                let (count, zipf) = class.keys.as_ref().map_or((10_000.0, 0.0), |keys| {
                    (keys.count.max(1) as f64, keys.zipf)
                });
                Some(bands(count, zipf))
            })
            .collect();
        Ok(Self {
            enabled: true,
            classes,
            specs: traffic.iter().map(|class| class.client.clone()).collect(),
            first_bytes,
            raw_bytes,
            resize,
            forward,
            conflate_wait_ms,
            superseded: 0.0,
            offset_page,
            duplicates: 0.0,
            prekey_store,
            pools,
            refill: traffic
                .iter()
                .map(|class| {
                    class
                        .e2e
                        .as_ref()
                        .and_then(|e2e| e2e.prekeys.as_ref())
                        .map_or(0.0, |prekeys| prekeys.refill_per_hour / 3600.0)
                })
                .collect(),
            sessions: vec![0.0; classes],
            misses: vec![0.0; classes],
            private: traffic
                .iter()
                .map(|class| class.e2e.as_ref().is_some_and(|e2e| e2e.private))
                .collect(),
            key_part: board
                .parts
                .iter()
                .map(|part| matches!(part.part_type.as_str(), "sec.kms" | "sec.secrets"))
                .collect(),
            holders: vec![vec![false; parts]; classes],
            reject: board
                .parts
                .iter()
                .flat_map(|part| {
                    let signed = part.part_type.starts_with("store.object")
                        && flag(&part.props, "signedUrls", false);
                    traffic.iter().map(move |class| {
                        f64::from(signed && class.e2e.as_ref().is_some_and(|e2e| e2e.unsigned))
                    })
                })
                .collect(),
            sample_resize: false,
            sample_conflated: false,
        })
    }

    pub fn enabled(&self) -> bool {
        crate::ext::ON && self.enabled
    }

    /// Share of requests that a part rejects: a store with signed links and
    /// a class with no valid link.
    pub fn reject(&self, part: usize, class: usize) -> f64 {
        if self.enabled() {
            self.reject[part * self.classes + class]
        } else {
            0.0
        }
    }

    /// Link rate factor of a conflating gateway for a class.
    pub fn forward(&self, part: usize, class: usize) -> f64 {
        if self.enabled() {
            self.forward[part * self.classes + class]
        } else {
            1.0
        }
    }

    /// Egress bytes factor of a part for a class (a resizing CDN).
    pub fn egress_factor(&self, part: usize, class: usize) -> f64 {
        if self.enabled() && self.resize[part] {
            self.specs[class]
                .as_ref()
                .map_or(1.0, |client| client.resize_factor)
        } else {
            1.0
        }
    }

    pub fn begin_sample(&mut self) {
        self.sample_resize = false;
        self.sample_conflated = false;
    }

    /// A sample reached a part. Returns extra ms for this part.
    pub fn on_part(&mut self, part: usize, class: usize) -> f64 {
        if self.specs[class].is_none() {
            return 0.0;
        }
        self.sample_resize |= self.resize[part];
        let cell = part * self.classes + class;
        if self.conflate_wait_ms[cell] > 0.0 && !self.sample_conflated {
            self.sample_conflated = true;
            return self.conflate_wait_ms[cell];
        }
        0.0
    }

    /// The sample left a resizing CDN on a link: a miss resizes the image.
    pub fn on_miss(&self, part: usize, class: usize, resp_bytes: u64) -> f64 {
        if self.specs[class].is_some() && self.resize[part] {
            resp_bytes as f64 / 1e6 * RESIZE_MS_PER_MB
        } else {
            0.0
        }
    }

    /// Time on the user's own link and device for one completed request.
    pub fn device_ms(&self, class: usize, req_bytes: u64) -> f64 {
        let Some(client) = &self.specs[class] else {
            return 0.0;
        };
        let resize = if self.sample_resize {
            client.resize_factor
        } else {
            1.0
        };
        let down = self.first_bytes[class] * resize;
        let raw = self.raw_bytes[class] * resize;
        let up_ms = client
            .uplink_mbps
            .map_or(0.0, |mbps| req_bytes as f64 * 8.0 / (mbps * 1000.0));
        let down_ms = client
            .downlink_mbps
            .map_or(0.0, |mbps| down * 8.0 / (mbps * 1000.0));
        up_ms + down_ms + client.device_ms_per_mb * raw / 1e6
    }

    /// After the parts serve: duplicates, superseded updates, prekeys and key holders.
    /// `served(part, class)` gives (served rate, read share).
    pub fn after_serve(
        &mut self,
        traffic: &[TrafficClass],
        fanout: impl Fn(usize) -> f64,
        served: impl Fn(usize, usize) -> (f64, f64),
        dt: f64,
    ) -> f64 {
        if !self.enabled() {
            return 0.0;
        }
        let mut duplicates = 0.0;
        for part in 0..self.resize.len() {
            for class in 0..self.classes {
                let (rate, read) = served(part, class);
                if rate <= 0.0 {
                    continue;
                }
                let cell = part * self.classes + class;
                if let Some(scroll) = self.specs[class]
                    .as_ref()
                    .and_then(|client| client.scroll.as_ref())
                    && self.offset_page[part] > 0.0
                {
                    duplicates += rate
                        * read
                        * dt
                        * (scroll.inserts_per_s * scroll.page_seconds).min(self.offset_page[part]);
                }
                if self.forward[cell] < 1.0 {
                    // Updates for all subscribers with no conflation.
                    let all = fanout(part) * rate;
                    self.superseded += all * (1.0 - self.forward[cell]) * dt;
                }
                if self.prekey_store[part] && self.pools[class].is_some() {
                    let refill = self.refill[class] * dt;
                    let sessions = rate * dt;
                    let pool = self.pools[class].as_mut().unwrap();
                    self.sessions[class] += sessions;
                    for band in 0..pool.keys.len() {
                        let per_key = sessions * pool.share[band];
                        let level = pool.level[band];
                        let used = per_key.min(level);
                        self.misses[class] += (per_key - used) * pool.keys[band];
                        pool.level[band] = level - used + refill;
                    }
                }
                if self.private[class] && self.key_part[part] {
                    self.holders[class][part] = true;
                }
            }
        }
        let _ = traffic;
        self.duplicates += duplicates;
        duplicates
    }

    /// Caps each prekey pool at the store's burst before a tick.
    pub fn cap_pools(&mut self, burst: impl Fn(usize) -> Option<f64>) {
        if !self.enabled() {
            return;
        }
        let cap = (0..self.prekey_store.len())
            .filter(|part| self.prekey_store[*part])
            .filter_map(&burst)
            .fold(f64::INFINITY, f64::min);
        let cap = if cap.is_finite() { cap } else { 0.0 };
        for pool in self.pools.iter_mut().flatten() {
            for level in &mut pool.level {
                if *level < 0.0 {
                    // A new pool starts full.
                    *level = cap;
                }
                *level = level.min(cap);
            }
        }
    }

    pub fn metric(&self, metric: Metric, class: Option<usize>) -> f64 {
        if !self.enabled() {
            return 0.0;
        }
        let classes =
            || (0..self.classes).filter(move |index| class.is_none_or(|class| class == *index));
        match metric {
            Metric::PrekeyExhaustion => {
                let sessions: f64 = classes().map(|class| self.sessions[class]).sum();
                let misses: f64 = classes().map(|class| self.misses[class]).sum();
                if sessions > 0.0 {
                    (misses / sessions).clamp(0.0, 1.0)
                } else {
                    0.0
                }
            }
            Metric::KeyHolders => {
                let mut held = vec![false; self.key_part.len()];
                for class in classes() {
                    for (slot, holds) in held.iter_mut().zip(&self.holders[class]) {
                        *slot |= *holds;
                    }
                }
                held.iter().filter(|holds| **holds).count() as f64
            }
            Metric::SupersededUpdates => self.superseded,
            _ => 0.0,
        }
    }

    /// A postmortem stage for a failed client or key target.
    pub fn cause(&self, metric: Metric) -> Option<(Option<usize>, &'static str)> {
        if !self.enabled() {
            return None;
        }
        match metric {
            Metric::PrekeyExhaustion => {
                Some((self.prekey_store.iter().position(|store| *store), "prekeys"))
            }
            Metric::KeyHolders => Some((
                (0..self.key_part.len()).find(|part| self.holders.iter().any(|class| class[*part])),
                "keyHolder",
            )),
            Metric::SupersededUpdates => Some((None, "conflation")),
            Metric::Duplicates if self.duplicates > 0.0 => Some((
                self.offset_page.iter().position(|page| *page > 0.0),
                "offsetPages",
            )),
            _ => None,
        }
    }

    pub fn carry_from(&mut self, old: &Self) {
        if !self.enabled() || !old.enabled() {
            return;
        }
        self.superseded = old.superseded;
        self.duplicates = old.duplicates;
        self.sessions.clone_from(&old.sessions);
        self.misses.clone_from(&old.misses);
        if self.pools.len() == old.pools.len() {
            for (pool, previous) in self.pools.iter_mut().zip(&old.pools) {
                if let (Some(pool), Some(previous)) = (pool, previous) {
                    pool.level.clone_from(&previous.level);
                }
            }
        }
    }
}

/// Share of updates that a conflating gateway sends for one subscriber.
fn sent_share(rate: f64, keys: f64, zipf: f64, interval: f64) -> f64 {
    if rate <= 0.0 {
        return 1.0;
    }
    let pool = bands(keys, zipf);
    let cap = 1.0 / interval;
    let sent: f64 = pool
        .keys
        .iter()
        .zip(&pool.share)
        .map(|(keys, share)| keys * (rate * share).min(cap))
        .sum();
    (sent / rate).clamp(0.0, 1.0)
}

/// Rank bands of a Zipf population: keys per band and the share of one key.
fn bands(count: f64, zipf: f64) -> Pool {
    let count = count.max(1.0);
    let weight = |rank: f64| libm::pow(rank, -zipf.max(0.0));
    // Sum of weights by bands of ranks with geometric bounds.
    let mut keys = Vec::with_capacity(BANDS);
    let mut mass = Vec::with_capacity(BANDS);
    let mut start = 1.0;
    let ratio = libm::pow(count, 1.0 / BANDS as f64).max(1.000_001);
    while start <= count && keys.len() < BANDS {
        let end = if keys.len() + 1 == BANDS {
            count
        } else {
            libm::floor(start * ratio).max(start).min(count)
        };
        let size = end - start + 1.0;
        let middle = (start + end) / 2.0;
        keys.push(size);
        mass.push(size * weight(middle));
        start = end + 1.0;
    }
    let total: f64 = mass.iter().sum::<f64>().max(1e-300);
    let share = mass
        .iter()
        .zip(&keys)
        .map(|(mass, size)| mass / total / size)
        .collect();
    let level = vec![-1.0; keys.len()];
    Pool { keys, share, level }
}

fn check_class(class: &TrafficClass) -> Result<(), SimError> {
    let positive = |value: f64| value.is_finite() && value >= 0.0;
    let mut valid = true;
    if let Some(client) = &class.client {
        valid &= client
            .downlink_mbps
            .is_none_or(|mbps| mbps.is_finite() && mbps > 0.0)
            && client
                .uplink_mbps
                .is_none_or(|mbps| mbps.is_finite() && mbps > 0.0)
            && positive(client.device_ms_per_mb)
            && client.resize_factor.is_finite()
            && client.resize_factor > 0.0
            && client.resize_factor <= 1.0
            && client.scroll.as_ref().is_none_or(|scroll| {
                scroll.page_seconds.is_finite()
                    && scroll.page_seconds > 0.0
                    && positive(scroll.inserts_per_s)
            })
            && client.conflation.as_ref().is_none_or(|conflation| {
                conflation.interval_s.is_finite() && conflation.interval_s > 0.0
            });
    }
    if let Some(prekeys) = class.e2e.as_ref().and_then(|e2e| e2e.prekeys.as_ref()) {
        valid &= positive(prekeys.refill_per_hour);
    }
    if valid {
        Ok(())
    } else {
        Err(SimError::Invalid(format!(
            "Client or key facts on traffic class {} have a value out of range",
            class.id
        )))
    }
}

#[cfg(feature = "replay-state")]
mod replay {
    use super::Client;
    use crate::replay_codec::{CodecError, Reader, Result, Writer};
    use crate::replay_fields::State;

    fn finite(value: f64) -> Result<()> {
        if value.is_finite() {
            Ok(())
        } else {
            Err(CodecError::InvalidValue)
        }
    }

    /// A level with no client or key facts writes no bytes.
    impl State for Client {
        fn save(&self, out: &mut Writer<'_>) -> Result<()> {
            if !self.enabled() {
                return Ok(());
            }
            out.f64(self.superseded)?;
            out.f64(self.duplicates)?;
            for value in self.sessions.iter().chain(&self.misses) {
                out.f64(*value)?;
            }
            for pool in self.pools.iter().flatten() {
                for value in &pool.level {
                    out.f64(*value)?;
                }
            }
            for class in &self.holders {
                for held in class {
                    out.boolean(*held)?;
                }
            }
            Ok(())
        }
        fn validate(&self, input: &mut Reader<'_>) -> Result<()> {
            if !self.enabled() {
                return Ok(());
            }
            let levels: usize = self
                .pools
                .iter()
                .flatten()
                .map(|pool| pool.level.len())
                .sum();
            for _ in 0..2 + self.sessions.len() + self.misses.len() + levels {
                finite(input.f64()?)?;
            }
            for class in &self.holders {
                for _ in class {
                    input.boolean()?;
                }
            }
            Ok(())
        }
        fn apply(&mut self, input: &mut Reader<'_>) -> Result<()> {
            if !self.enabled() {
                return Ok(());
            }
            self.superseded = input.f64()?;
            self.duplicates = input.f64()?;
            for value in self.sessions.iter_mut().chain(self.misses.iter_mut()) {
                *value = input.f64()?;
            }
            for pool in self.pools.iter_mut().flatten() {
                for value in &mut pool.level {
                    *value = input.f64()?;
                }
            }
            for class in &mut self.holders {
                for held in class.iter_mut() {
                    *held = input.boolean()?;
                }
            }
            Ok(())
        }
    }
}
