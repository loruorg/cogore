//! Chain facts (`TrafficClass.chain`): chain node reads, the fee market,
//! reorgs, wallet custody and price feeds.
//!
//! A level with no chain facts makes no state here and changes no result.
//! The module makes no random draw.
//!
//! Laws:
//! - Reads on a chain node cost `readCpuMs` and take `readMs`. A write
//!   (transaction) costs the same node CPU to submit and then needs block
//!   space: `blockCapacity` per `blockTimeS`, which does not grow with node
//!   vCPU or replicas. A write waits `blockTimeS x (confirmations - 0.5)`.
//! - Fee market: other users want `demandTxS` of block space with fee bids
//!   around `medianFee` (lognormal, `feeSigma`). A transaction with the bid
//!   `feeBid` gets the space that higher bids leave free. Writes above the
//!   free space wait in the mempool: wait = backlog / free space. A backlog
//!   above `mempoolSize` drops the extra writes.
//! - gasCost: USD per day of the fees of completed writes. A multisig wallet
//!   (wallet.hot or wallet.cold with approvalQuorum k above 1) on the path
//!   adds `signatureShare` of the fee for each extra signature.
//! - Reorg: at `at` the chain drops its `depth` newest blocks. Deposits that
//!   a node already credited (at its `confirmations`) in those blocks count
//!   as double spends: rate x blockTimeS x max(0, depth - confirmations + 1).
//! - Custody: each wallet.hot part holds `hotFraction` of `fundsUsd` at the
//!   start. Withdrawals take `amountUsd` each. A hot wallet rejects a
//!   withdrawal above its `withdrawalLimitUsd` and rejects withdrawals that
//!   it cannot pay. Under half of its target, it asks cold storage for a
//!   refill that comes after `refillSeconds`.
//! - theftRisk: yearly expected loss as a share of the funds. A hot wallet
//!   risks its mean balance; the rest of the funds sit in the safest
//!   non-hot wallet part. One key has a yearly compromise chance by part
//!   type; k approvals (approvalQuorum) need k keys (chance^k), except an
//!   HSM, which holds a whole key in one device.
//! - Price feeds: the true price moves `driftPerS` each second. A feed part
//!   (a part with no outgoing link) publishes the true price, off by its
//!   bias fault. A stopped or failed feed keeps its last value. A part with
//!   two or more outgoing links and fanout at least their count reads all of
//!   them and serves the median of the values that are not older than
//!   `maxAgeS` (all values when none is fresh). Other reads get the value of
//!   the one feed that they reach.
use cogore_content::{BehaviourKind, BoardSnapshot, ChainSpec, LevelSpec, Metric, TrafficClass};

use crate::{SimError, board_check::number, resources::Resources};

const DAY_SECONDS: f64 = 86_400.0;
const BASE_PRICE: f64 = 100.0;
/// The smallest share of block space that a low bid still gets.
const MIN_SPACE: f64 = 0.02;

pub(crate) fn is_chain(metric: Metric) -> bool {
    matches!(
        metric,
        Metric::GasCost | Metric::TheftRisk | Metric::PriceError | Metric::PriceAge
    )
}

/// CPU and latency of reads and writes on a chain node for a chain class.
pub(crate) struct NodeLaw {
    pub read_cpu_ms: f64,
    pub write_cpu_ms: f64,
    pub read_ms: f64,
    pub write_ms: f64,
}

/// `vcpu` is the part vCPU times replicas. Block space is a separate limit
/// (see `Chain`), so node CPU only submits a write.
pub(crate) fn node_law(part: &cogore_content::Part, class: &TrafficClass, vcpu: f64) -> NodeLaw {
    let p = &part.props;
    let chain = class.chain.as_ref();
    let block = number(p, "blockTimeS", 12.0).max(0.001);
    let capacity = number(p, "blockCapacity", 1000.0).max(1.0);
    let _ = (capacity, vcpu);
    let submit = chain.map_or(0.3, |chain| chain.read_cpu_ms);
    NodeLaw {
        read_cpu_ms: submit,
        write_cpu_ms: submit,
        read_ms: chain.map_or(2.0, |chain| chain.read_ms),
        write_ms: block * (number(p, "confirmations", 1.0).max(1.0) - 0.5) * 1000.0,
    }
}

fn normal_cdf(x: f64) -> f64 {
    0.5 * (1.0 + libm::erf(x / core::f64::consts::SQRT_2))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    None,
    Node,
    Hot,
    Wallet,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Chain {
    enabled: bool,
    classes: usize,
    specs: Vec<Option<ChainSpec>>,
    kind: Vec<Kind>,
    part_ids: Vec<String>,
    /// Per part: yearly compromise chance of the wallet.
    risk: Vec<f64>,
    /// Per part: extra fee factor of a multisig wallet.
    multisig: Vec<f64>,
    /// Per chain node: share of block space that our bids get this tick,
    /// mempool backlog of our writes and its inclusion wait in ms.
    free: Vec<f64>,
    backlog: Vec<f64>,
    inclusion_ms: Vec<f64>,
    fee_usd: Vec<f64>,
    gas_usd: Vec<f64>,
    reorg_cursor: Vec<usize>,
    double_spends: f64,
    reorg_part: Option<usize>,
    funds: f64,
    refill_seconds: f64,
    target: Vec<f64>,
    balance: Vec<f64>,
    refill: Vec<f64>,
    refill_at: Vec<f64>,
    held: Vec<f64>,
    elapsed: f64,
    /// Per part and class: share of withdrawals that a hot wallet rejects.
    reject: Vec<f64>,
    /// Per part: outgoing part indexes, fanout and feed state.
    children: Vec<Vec<usize>>,
    aggregator: Vec<bool>,
    feed_value: Vec<f64>,
    feed_time: Vec<f64>,
    feed_seen: Vec<bool>,
    /// Per class: this tick's weighted error, age and weight; run peaks.
    tick_error: Vec<f64>,
    tick_age: Vec<f64>,
    tick_weight: Vec<f64>,
    peak_error: Vec<f64>,
    peak_age: Vec<f64>,
    worst_feed: Option<usize>,
    // Scratch of one sample.
    sample_quorum: f64,
    sample_node: Option<usize>,
    sample_price: Option<(f64, f64)>,
    now: f64,
}

impl Chain {
    pub fn new(
        level: &LevelSpec,
        board: &BoardSnapshot,
        data: &Resources,
    ) -> Result<Self, SimError> {
        let traffic = &level.traffic.classes;
        for class in traffic {
            check_class(class)?;
        }
        if traffic.iter().all(|class| class.chain.is_none()) {
            return Ok(Self::default());
        }
        if !crate::ext::ON {
            return Err(crate::ext::needed());
        }
        let classes = traffic.len();
        let parts = board.parts.len();
        let kind: Vec<Kind> = board
            .parts
            .iter()
            .map(|part| match data.catalog.parts[&part.part_type].behaviour {
                BehaviourKind::ChainNode => Kind::Node,
                BehaviourKind::Wallet if part.part_type == "wallet.hot" => Kind::Hot,
                BehaviourKind::Wallet => Kind::Wallet,
                _ => Kind::None,
            })
            .collect();
        let custody: Vec<_> = traffic
            .iter()
            .filter_map(|class| class.chain.as_ref()?.custody.as_ref())
            .collect();
        let funds = custody
            .iter()
            .map(|custody| custody.funds_usd)
            .fold(0.0, f64::max);
        let compromise = |part_type: &str| {
            custody
                .iter()
                .find_map(|custody| custody.compromise.get(part_type).copied())
                .unwrap_or(match part_type {
                    "wallet.hot" => 0.05,
                    "wallet.hsm" => 0.01,
                    "wallet.mpc" => 0.005,
                    _ => 0.002,
                })
        };
        let risk = board
            .parts
            .iter()
            .zip(&kind)
            .map(|(part, kind)| {
                if !matches!(kind, Kind::Hot | Kind::Wallet) {
                    return 0.0;
                }
                let base = compromise(&part.part_type).clamp(0.0, 1.0);
                if part.part_type == "wallet.hsm" {
                    base
                } else {
                    libm::pow(base, number(&part.props, "approvalQuorum", 1.0).max(1.0))
                }
            })
            .collect();
        let multisig = board
            .parts
            .iter()
            .map(|part| {
                if matches!(part.part_type.as_str(), "wallet.hot" | "wallet.cold") {
                    number(&part.props, "approvalQuorum", 1.0).max(1.0)
                } else {
                    1.0
                }
            })
            .collect();
        let target: Vec<f64> = board
            .parts
            .iter()
            .zip(&kind)
            .map(|(part, kind)| {
                if *kind == Kind::Hot {
                    number(&part.props, "hotFraction", 0.1).clamp(0.0, 1.0) * funds
                } else {
                    0.0
                }
            })
            .collect();
        let children: Vec<Vec<usize>> = board
            .parts
            .iter()
            .map(|part| {
                board
                    .connections
                    .iter()
                    .filter(|link| link.from.node == part.id && link.from.port != "backup")
                    .filter_map(|link| board.parts.iter().position(|next| next.id == link.to.node))
                    .filter(|next| {
                        data.catalog.parts[&board.parts[*next].part_type].behaviour
                            != BehaviourKind::Client
                    })
                    .collect()
            })
            .collect();
        let aggregator = board
            .parts
            .iter()
            .zip(&children)
            .map(|(part, children)| {
                children.len() >= 2 && number(&part.props, "fanout", 1.0) >= children.len() as f64
            })
            .collect();
        Ok(Self {
            enabled: true,
            classes,
            specs: traffic.iter().map(|class| class.chain.clone()).collect(),
            part_ids: board.parts.iter().map(|part| part.id.clone()).collect(),
            risk,
            multisig,
            free: vec![1.0; parts],
            backlog: vec![0.0; parts],
            inclusion_ms: vec![0.0; parts],
            fee_usd: traffic
                .iter()
                .map(|class| {
                    class
                        .chain
                        .as_ref()
                        .and_then(|chain| chain.market.as_ref())
                        .map_or(1.0, |market| market.fee_usd)
                })
                .collect(),
            gas_usd: vec![0.0; classes],
            reorg_cursor: vec![0; classes],
            double_spends: 0.0,
            reorg_part: None,
            funds,
            refill_seconds: custody
                .iter()
                .map(|custody| custody.refill_seconds)
                .fold(0.0, f64::max),
            balance: target.clone(),
            target,
            refill: vec![0.0; parts],
            refill_at: vec![-1.0; parts],
            held: vec![0.0; parts],
            elapsed: 0.0,
            reject: vec![0.0; parts * classes],
            aggregator,
            children,
            feed_value: vec![BASE_PRICE; parts],
            feed_time: vec![0.0; parts],
            feed_seen: vec![false; parts],
            tick_error: vec![0.0; classes],
            tick_age: vec![0.0; classes],
            tick_weight: vec![0.0; classes],
            peak_error: vec![0.0; classes],
            peak_age: vec![0.0; classes],
            worst_feed: None,
            sample_quorum: 1.0,
            sample_node: None,
            sample_price: None,
            now: 0.0,
            kind,
        })
    }

    pub fn enabled(&self) -> bool {
        crate::ext::ON && self.enabled
    }

    fn true_price(&self, class: usize, at: f64) -> f64 {
        let drift = self.specs[class]
            .as_ref()
            .and_then(|chain| chain.price_feed.as_ref())
            .map_or(0.0, |feed| feed.drift_per_s);
        BASE_PRICE * (1.0 + drift * at)
    }

    /// Updates the fee market, feed values and refills before the parts serve.
    pub fn before_tick(
        &mut self,
        board: &BoardSnapshot,
        now: f64,
        unavailable: impl Fn(usize) -> bool,
    ) {
        if !self.enabled() {
            return;
        }
        self.now = now;
        for part in 0..self.kind.len() {
            if self.kind[part] == Kind::Node {
                let props = &board.parts[part].props;
                let block = number(props, "blockTimeS", 12.0).max(0.001);
                let space = number(props, "blockCapacity", 1000.0).max(1.0) / block;
                let bid = number(props, "feeBid", 1.0).max(0.0);
                self.free[part] = 1.0;
                for class in 0..self.classes {
                    let Some(market) = self.specs[class]
                        .as_ref()
                        .and_then(|chain| chain.market.as_ref())
                    else {
                        continue;
                    };
                    let point = market
                        .points
                        .iter()
                        .rev()
                        .find(|point| point.at <= now + 1e-9)
                        .or(market.points.first());
                    let (demand, median) =
                        point.map_or((0.0, 0.0), |point| (point.demand_tx_s, point.median_fee));
                    let higher = if median <= 0.0 {
                        0.0
                    } else if bid <= 0.0 {
                        1.0
                    } else {
                        1.0 - normal_cdf(libm::log(bid / median) / market.fee_sigma.max(0.01))
                    };
                    let free = (1.0 - demand * higher / space).clamp(MIN_SPACE, 1.0);
                    self.free[part] = self.free[part].min(free);
                }
            }
            if self.kind[part] == Kind::Hot
                && self.refill_at[part] >= 0.0
                && now + 1e-9 >= self.refill_at[part]
            {
                self.balance[part] += self.refill[part];
                self.refill[part] = 0.0;
                self.refill_at[part] = -1.0;
            }
        }
        // Feeds: a running feed publishes now; a stopped one keeps its value.
        for part in 0..self.kind.len() {
            if !self.children[part].is_empty() {
                continue;
            }
            let mut stopped = unavailable(part);
            let mut bias = 0.0;
            let mut class_with_feed = None;
            for class in 0..self.classes {
                let Some(feed) = self.specs[class]
                    .as_ref()
                    .and_then(|chain| chain.price_feed.as_ref())
                else {
                    continue;
                };
                class_with_feed = Some(class);
                for fault in &feed.faults {
                    let active = fault.at <= now + 1e-9
                        && fault
                            .duration
                            .is_none_or(|duration| now < fault.at + duration - 1e-9);
                    if active && fault.part == board.parts[part].id {
                        stopped |= fault.stop;
                        bias += fault.bias;
                    }
                }
            }
            let Some(class) = class_with_feed else {
                continue;
            };
            if !stopped || !self.feed_seen[part] {
                self.feed_value[part] = self.true_price(class, now) * (1.0 + bias);
                self.feed_time[part] = now;
                self.feed_seen[part] = true;
            }
        }
    }

    /// Mempool wait of a write at a chain node, in ms.
    pub fn inclusion_ms(&self, part: usize, class: usize) -> f64 {
        if self.enabled() && self.specs[class].is_some() && self.kind[part] == Kind::Node {
            self.inclusion_ms[part]
        } else {
            0.0
        }
    }

    /// Share of requests that a hot wallet rejects (limit or no funds), or
    /// that a full mempool drops.
    pub fn reject(&self, part: usize, class: usize) -> f64 {
        if self.enabled() {
            self.reject[part * self.classes + class]
        } else {
            0.0
        }
    }

    /// After the parts serve: custody outflow, refills, reorgs.
    /// `served(part, class)` gives (served rate, offered rate, read share).
    pub fn after_serve(
        &mut self,
        board: &BoardSnapshot,
        traffic: &[TrafficClass],
        now: f64,
        dt: f64,
        served: impl Fn(usize, usize) -> (f64, f64, f64),
    ) -> f64 {
        if !self.enabled() {
            return 0.0;
        }
        self.elapsed = now + dt;
        for part in 0..self.kind.len() {
            if self.kind[part] != Kind::Hot {
                continue;
            }
            let props = &board.parts[part].props;
            let limit = number(props, "withdrawalLimitUsd", 10_000.0);
            let mut paid = 0.0;
            let mut asked = 0.0;
            for class in 0..self.classes {
                let Some(custody) = self.specs[class]
                    .as_ref()
                    .and_then(|chain| chain.custody.as_ref())
                else {
                    continue;
                };
                let cell = part * self.classes + class;
                let (rate, offered, _) = served(part, class);
                paid += rate * (1.0 - self.reject[cell]) * dt * custody.amount_usd;
                if custody.amount_usd <= limit {
                    asked += offered * dt * custody.amount_usd;
                }
            }
            self.balance[part] = (self.balance[part] - paid).max(0.0);
            if self.balance[part] < 0.5 * self.target[part] && self.refill_at[part] < 0.0 {
                self.refill[part] = self.target[part] - self.balance[part];
                self.refill_at[part] = now + dt + self.refill_seconds;
            }
            self.held[part] += self.balance[part] * dt;
            let pay_share = if asked > 0.0 {
                (self.balance[part] / asked).clamp(0.0, 1.0)
            } else {
                1.0
            };
            for class in 0..self.classes {
                let Some(custody) = self.specs[class]
                    .as_ref()
                    .and_then(|chain| chain.custody.as_ref())
                else {
                    continue;
                };
                self.reject[part * self.classes + class] = if custody.amount_usd > limit {
                    1.0
                } else {
                    1.0 - pay_share
                };
            }
        }
        // Block space: our writes above the free space wait in the mempool.
        for part in 0..self.kind.len() {
            if self.kind[part] != Kind::Node {
                continue;
            }
            let props = &board.parts[part].props;
            let block = number(props, "blockTimeS", 12.0).max(0.001);
            let space = number(props, "blockCapacity", 1000.0).max(1.0) / block * self.free[part];
            let mut writes = 0.0;
            for class in 0..self.classes {
                if self.specs[class].is_some() {
                    let (rate, _, read) = served(part, class);
                    writes +=
                        rate * (1.0 - self.reject[part * self.classes + class]) * (1.0 - read);
                }
            }
            self.backlog[part] = (self.backlog[part] + (writes - space) * dt).max(0.0);
            let mempool = number(props, "mempoolSize", 100_000.0).max(0.0);
            let overflow = (self.backlog[part] - mempool).max(0.0);
            self.backlog[part] -= overflow;
            let drop = if writes > 0.0 {
                (overflow / (writes * dt)).clamp(0.0, 1.0)
            } else {
                0.0
            };
            for class in 0..self.classes {
                if self.specs[class].is_some() {
                    // Only the writes of a class need block space.
                    let (_, _, read) = served(part, class);
                    self.reject[part * self.classes + class] = drop * (1.0 - read);
                }
            }
            self.inclusion_ms[part] = self.backlog[part] / space.max(1e-9) * 1000.0;
        }
        // Reorgs: each class counts the deposits that its crediting node lost.
        let mut added = 0.0;
        for class in 0..self.classes {
            let Some(chain) = &self.specs[class] else {
                continue;
            };
            while let Some(reorg) = chain.reorgs.get(self.reorg_cursor[class]) {
                if reorg.at > now + 1e-9 {
                    break;
                }
                self.reorg_cursor[class] += 1;
                // The node that credits: the most confirmations on the class path.
                let mut best: Option<(usize, f64, f64)> = None;
                for part in 0..self.kind.len() {
                    if self.kind[part] != Kind::Node {
                        continue;
                    }
                    let (rate, _, read) = served(part, class);
                    let writes =
                        rate * (1.0 - read) * (1.0 - self.reject[part * self.classes + class]);
                    if writes <= 0.0 {
                        continue;
                    }
                    let confirmations =
                        number(&board.parts[part].props, "confirmations", 1.0).max(1.0);
                    if best.is_none_or(|(_, old, _)| confirmations > old) {
                        best = Some((part, confirmations, writes));
                    }
                }
                if let Some((part, confirmations, writes)) = best {
                    let block = number(&board.parts[part].props, "blockTimeS", 12.0);
                    let lost = writes * block * (reorg.depth as f64 - confirmations + 1.0).max(0.0);
                    if lost > 0.0 {
                        added += lost;
                        self.reorg_part.get_or_insert(part);
                    }
                }
            }
        }
        let _ = traffic;
        self.double_spends += added;
        added
    }

    pub fn begin_sample(&mut self) {
        self.sample_quorum = 1.0;
        self.sample_node = None;
        self.sample_price = None;
    }

    /// A sample reached a part.
    pub fn on_part(&mut self, part: usize, class: usize) {
        let Some(chain) = &self.specs[class] else {
            return;
        };
        match self.kind[part] {
            Kind::Hot | Kind::Wallet => {
                self.sample_quorum = self.sample_quorum.max(self.multisig[part])
            }
            Kind::Node => {
                self.sample_node.get_or_insert(part);
            }
            Kind::None => {}
        }
        if self.sample_price.is_none()
            && let Some(feed) = &chain.price_feed
            && (self.aggregator[part] || self.children[part].is_empty())
        {
            self.sample_price = Some(self.value(part, feed.max_age_s, 0));
        }
    }

    /// Value and age of the price behind a part.
    fn value(&self, part: usize, max_age: f64, depth: usize) -> (f64, f64) {
        if self.children[part].is_empty() || depth > 8 {
            return (
                self.feed_value[part],
                (self.now - self.feed_time[part]).max(0.0),
            );
        }
        if !self.aggregator[part] {
            return self.value(self.children[part][0], max_age, depth + 1);
        }
        let mut values = [(0.0, 0.0); 16];
        let mut count = 0;
        for child in self.children[part].iter().take(16) {
            values[count] = self.value(*child, max_age, depth + 1);
            count += 1;
        }
        let fresh = values[..count]
            .iter()
            .filter(|(_, age)| *age <= max_age + 1e-9)
            .count();
        let mut used = [(0.0, 0.0); 16];
        let mut size = 0;
        for value in &values[..count] {
            if fresh == 0 || value.1 <= max_age + 1e-9 {
                used[size] = *value;
                size += 1;
            }
        }
        let used = &mut used[..size];
        used.sort_by(|a, b| a.0.total_cmp(&b.0));
        let price = if size % 2 == 1 {
            used[size / 2].0
        } else {
            (used[size / 2 - 1].0 + used[size / 2].0) / 2.0
        };
        let mut ages = [0.0; 16];
        for (slot, value) in ages.iter_mut().zip(used.iter()) {
            *slot = value.1;
        }
        let ages = &mut ages[..size];
        ages.sort_by(f64::total_cmp);
        let age = if size % 2 == 1 {
            ages[size / 2]
        } else {
            (ages[size / 2 - 1] + ages[size / 2]) / 2.0
        };
        (price, age)
    }

    /// Records one finished sample that represents `weight` requests.
    pub fn finish_sample(
        &mut self,
        board: &BoardSnapshot,
        class: usize,
        read: bool,
        success: bool,
        weight: f64,
    ) {
        if !success || self.specs[class].is_none() {
            return;
        }
        if !read && let Some(node) = self.sample_node {
            let bid = number(&board.parts[node].props, "feeBid", 1.0);
            let share = self.specs[class]
                .as_ref()
                .map_or(0.0, |chain| chain.signature_share);
            self.gas_usd[class] +=
                weight * bid * self.fee_usd[class] * (1.0 + share * (self.sample_quorum - 1.0));
        }
        if let Some((value, age)) = self.sample_price {
            let truth = self.true_price(class, self.now);
            self.tick_error[class] += weight * (value - truth).abs() / truth.max(1e-12);
            self.tick_age[class] += weight * age;
            self.tick_weight[class] += weight;
        }
    }

    /// Ends a tick: keeps the worst served price error and age.
    pub fn end_tick(&mut self) {
        if !self.enabled() {
            return;
        }
        for class in 0..self.classes {
            if self.tick_weight[class] > 0.0 {
                let error = self.tick_error[class] / self.tick_weight[class];
                if error > self.peak_error[class] + 1e-12 {
                    self.worst_feed = (0..self.kind.len())
                        .filter(|part| self.children[*part].is_empty())
                        .max_by(|a, b| {
                            let truth = self.true_price(class, self.now);
                            (self.feed_value[*a] - truth)
                                .abs()
                                .total_cmp(&(self.feed_value[*b] - truth).abs())
                                .then(b.cmp(a))
                        });
                }
                self.peak_error[class] = self.peak_error[class].max(error);
                self.peak_age[class] =
                    self.peak_age[class].max(self.tick_age[class] / self.tick_weight[class]);
            }
            self.tick_error[class] = 0.0;
            self.tick_age[class] = 0.0;
            self.tick_weight[class] = 0.0;
        }
    }

    pub fn metric(&self, metric: Metric, class: Option<usize>) -> f64 {
        if !self.enabled() {
            return 0.0;
        }
        let classes =
            || (0..self.classes).filter(move |index| class.is_none_or(|class| class == *index));
        match metric {
            Metric::GasCost => {
                classes().map(|class| self.gas_usd[class]).sum::<f64>() / self.elapsed.max(1e-9)
                    * DAY_SECONDS
            }
            Metric::TheftRisk => self.theft_risk(),
            Metric::PriceError => classes()
                .map(|class| self.peak_error[class])
                .fold(0.0, f64::max),
            Metric::PriceAge => classes()
                .map(|class| self.peak_age[class])
                .fold(0.0, f64::max),
            _ => 0.0,
        }
    }

    fn theft_risk(&self) -> f64 {
        if self.funds <= 0.0 {
            return 0.0;
        }
        let elapsed = self.elapsed.max(1e-9);
        let mut hot = 0.0;
        let mut risk = 0.0;
        for part in 0..self.kind.len() {
            if self.kind[part] == Kind::Hot {
                let mean = if self.elapsed > 0.0 {
                    self.held[part] / elapsed
                } else {
                    self.balance[part]
                };
                hot += mean;
                risk += mean * self.risk[part];
            }
        }
        let cold = (0..self.kind.len())
            .filter(|part| self.kind[*part] == Kind::Wallet)
            .map(|part| self.risk[part])
            .fold(f64::INFINITY, f64::min);
        let cold = if cold.is_finite() { cold } else { 0.05 };
        (risk + (self.funds - hot).max(0.0) * cold) / self.funds
    }

    /// A postmortem stage for a failed chain target.
    pub fn cause(&self, metric: Metric) -> Option<(Option<usize>, &'static str)> {
        if !self.enabled() {
            return None;
        }
        match metric {
            Metric::TheftRisk => {
                let part = (0..self.kind.len())
                    .filter(|part| self.kind[*part] == Kind::Hot)
                    .max_by(|a, b| self.held[*a].total_cmp(&self.held[*b]).then(b.cmp(a)));
                Some((part, "hotFunds"))
            }
            Metric::GasCost => Some((
                (0..self.kind.len()).find(|part| self.kind[*part] == Kind::Node),
                "gasCost",
            )),
            Metric::DoubleSpends => self.reorg_part.map(|part| (Some(part), "reorg")),
            Metric::PriceError | Metric::PriceAge => Some((self.worst_feed, "priceFeed")),
            _ => None,
        }
    }

    pub fn carry_from(&mut self, old: &Self) {
        if !self.enabled() || !old.enabled() {
            return;
        }
        self.gas_usd.clone_from(&old.gas_usd);
        self.reorg_cursor.clone_from(&old.reorg_cursor);
        self.double_spends = old.double_spends;
        self.elapsed = old.elapsed;
        self.peak_error.clone_from(&old.peak_error);
        self.peak_age.clone_from(&old.peak_age);
        for (part, id) in self.part_ids.iter().enumerate() {
            if let Some(previous) = old.part_ids.iter().position(|old| old == id) {
                self.balance[part] = old.balance[previous];
                self.backlog[part] = old.backlog[previous];
                self.refill[part] = old.refill[previous];
                self.refill_at[part] = old.refill_at[previous];
                self.held[part] = old.held[previous];
                self.feed_value[part] = old.feed_value[previous];
                self.feed_time[part] = old.feed_time[previous];
                self.feed_seen[part] = old.feed_seen[previous];
            }
        }
    }
}

fn check_class(class: &TrafficClass) -> Result<(), SimError> {
    let Some(chain) = &class.chain else {
        return Ok(());
    };
    let positive = |value: f64| value.is_finite() && value >= 0.0;
    let mut valid = chain.read_cpu_ms.is_finite()
        && chain.read_cpu_ms > 0.0
        && positive(chain.read_ms)
        && positive(chain.signature_share)
        && chain
            .reorgs
            .iter()
            .all(|reorg| positive(reorg.at) && reorg.depth >= 1);
    if let Some(market) = &chain.market {
        valid &= !market.points.is_empty()
            && market.fee_sigma.is_finite()
            && market.fee_sigma > 0.0
            && positive(market.fee_usd)
            && market.points.iter().all(|point| {
                positive(point.at) && positive(point.demand_tx_s) && positive(point.median_fee)
            });
    }
    if let Some(custody) = &chain.custody {
        valid &= positive(custody.funds_usd)
            && positive(custody.amount_usd)
            && positive(custody.refill_seconds)
            && custody
                .compromise
                .values()
                .all(|value| (0.0..=1.0).contains(value));
    }
    if let Some(feed) = &chain.price_feed {
        valid &= positive(feed.drift_per_s)
            && positive(feed.max_age_s)
            && feed.faults.iter().all(|fault| {
                positive(fault.at)
                    && fault.duration.is_none_or(positive)
                    && fault.bias.is_finite()
                    && fault.bias > -1.0
            });
    }
    if valid {
        Ok(())
    } else {
        Err(SimError::Invalid(format!(
            "Chain facts on traffic class {} have a value out of range",
            class.id
        )))
    }
}

#[cfg(feature = "replay-state")]
mod replay {
    use super::Chain;
    use crate::replay_codec::{CodecError, Reader, Result, Writer};
    use crate::replay_fields::State;

    fn finite(value: f64) -> Result<()> {
        if value.is_finite() {
            Ok(())
        } else {
            Err(CodecError::InvalidValue)
        }
    }

    fn values(this: &Chain) -> [&Vec<f64>; 18] {
        [
            &this.free,
            &this.backlog,
            &this.inclusion_ms,
            &this.gas_usd,
            &this.balance,
            &this.refill,
            &this.refill_at,
            &this.held,
            &this.reject,
            &this.feed_value,
            &this.feed_time,
            &this.tick_error,
            &this.tick_age,
            &this.tick_weight,
            &this.peak_error,
            &this.peak_age,
            &this.risk,
            &this.multisig,
        ]
    }

    /// A level with no chain facts writes no bytes.
    impl State for Chain {
        fn save(&self, out: &mut Writer<'_>) -> Result<()> {
            if !self.enabled() {
                return Ok(());
            }
            for list in values(self) {
                for value in list {
                    out.f64(*value)?;
                }
            }
            for cursor in &self.reorg_cursor {
                out.u32(*cursor as u32)?;
            }
            for seen in &self.feed_seen {
                out.boolean(*seen)?;
            }
            out.f64(self.double_spends)?;
            out.f64(self.elapsed)?;
            out.f64(self.now)?;
            out.boolean(self.reorg_part.is_some())?;
            out.u32(self.reorg_part.unwrap_or(0) as u32)?;
            out.boolean(self.worst_feed.is_some())?;
            out.u32(self.worst_feed.unwrap_or(0) as u32)
        }
        fn validate(&self, input: &mut Reader<'_>) -> Result<()> {
            if !self.enabled() {
                return Ok(());
            }
            for list in values(self) {
                for _ in list {
                    finite(input.f64()?)?;
                }
            }
            for _ in &self.reorg_cursor {
                input.u32()?;
            }
            for _ in &self.feed_seen {
                input.boolean()?;
            }
            for _ in 0..3 {
                finite(input.f64()?)?;
            }
            for _ in 0..2 {
                input.boolean()?;
                if input.u32()? as usize >= self.kind.len().max(1) {
                    return Err(CodecError::InvalidValue);
                }
            }
            Ok(())
        }
        fn apply(&mut self, input: &mut Reader<'_>) -> Result<()> {
            if !self.enabled() {
                return Ok(());
            }
            for list in [
                &mut self.free,
                &mut self.backlog,
                &mut self.inclusion_ms,
                &mut self.gas_usd,
                &mut self.balance,
                &mut self.refill,
                &mut self.refill_at,
                &mut self.held,
                &mut self.reject,
                &mut self.feed_value,
                &mut self.feed_time,
                &mut self.tick_error,
                &mut self.tick_age,
                &mut self.tick_weight,
                &mut self.peak_error,
                &mut self.peak_age,
                &mut self.risk,
                &mut self.multisig,
            ] {
                for value in list.iter_mut() {
                    *value = input.f64()?;
                }
            }
            for cursor in &mut self.reorg_cursor {
                *cursor = input.u32()? as usize;
            }
            for seen in &mut self.feed_seen {
                *seen = input.boolean()?;
            }
            self.double_spends = input.f64()?;
            self.elapsed = input.f64()?;
            self.now = input.f64()?;
            let has = input.boolean()?;
            let part = input.u32()? as usize;
            self.reorg_part = has.then_some(part);
            let has = input.boolean()?;
            let part = input.u32()? as usize;
            self.worst_feed = has.then_some(part);
            Ok(())
        }
    }
}
