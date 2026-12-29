//! Spec sheet facts of a host (`zone.host` props).
//!
//! A host zone carries a fact only when its props name it, so a board with
//! no such prop makes no state here and changes no result. No random draw.
//!
//! Laws (each part inside the host):
//! - `ppsLimit`: the part sends and receives at most this many packets per
//!   second. A request takes `ceil(reqBytes / 1460) + ceil(respBytes / 1460)`
//!   packets.
//! - `diskReadUs`: a read at a data part (database, search, object or file
//!   store) waits this many microseconds more for the virtual disk.
//! - `virtNetUs`: each link that enters or leaves the host adds this many
//!   microseconds (the virtual network path).
//! - `transferTb`: the host includes this many TB of response bytes per
//!   month: the responses of its parts that have a caller outside the host.
//!   With the billed item `transfer.overage`, the bill adds the price per GB
//!   above the quota, at the monthly rate of the run.
use cogore_content::{BehaviourKind, BoardSnapshot, TrafficClass};

use crate::{board_check::host_index, report::CostLine, resources::Resources};

const MONTH_SECONDS: f64 = 30.0 * 24.0 * 3600.0;
const PACKET_BYTES: f64 = 1460.0;

#[derive(Clone, Debug, Default)]
pub(crate) struct Hosting {
    enabled: bool,
    /// Per part: the host zone index.
    host: Vec<Option<usize>>,
    /// Per part: packet capacity in packets per second (0: none).
    pps: Vec<f64>,
    /// Per part: extra ms for each data read.
    disk_read_ms: Vec<f64>,
    /// Per part: extra ms on each link that crosses its host edge.
    virt_ms: Vec<f64>,
    /// Per host zone: included TB per month (negative: none).
    quota_tb: Vec<f64>,
    /// Per class: packets for one request.
    packets: Vec<f64>,
    /// Per part: its responses leave the host (a caller outside the host).
    egress: Vec<bool>,
}

fn fact(props: &cogore_content::Properties, key: &str) -> Option<f64> {
    props
        .get(key)
        .and_then(|value| value.number())
        .filter(|value| value.is_finite() && *value >= 0.0)
}

impl Hosting {
    pub fn new(board: &BoardSnapshot, classes: &[TrafficClass], data: &Resources) -> Self {
        let keys = ["ppsLimit", "diskReadUs", "virtNetUs", "transferTb"];
        if !board
            .zones
            .iter()
            .any(|zone| keys.iter().any(|key| fact(&zone.props, key).is_some()))
        {
            return Self::default();
        }
        let host: Vec<_> = board
            .parts
            .iter()
            .map(|part| host_index(board, part))
            .collect();
        let zone_fact = |index: Option<usize>, key: &str| {
            index.and_then(|index| fact(&board.zones[index].props, key))
        };
        let disk_read_ms = board
            .parts
            .iter()
            .zip(&host)
            .map(|(part, index)| {
                let storage = matches!(
                    data.catalog.parts[&part.part_type].behaviour,
                    BehaviourKind::SqlDb
                        | BehaviourKind::KvDb
                        | BehaviourKind::Search
                        | BehaviourKind::ObjectStore
                        | BehaviourKind::Olap
                ) || part.part_type.starts_with("store.");
                if storage {
                    zone_fact(*index, "diskReadUs").unwrap_or(0.0) / 1000.0
                } else {
                    0.0
                }
            })
            .collect();
        let egress = (0..board.parts.len())
            .map(|index| {
                host[index].is_some()
                    && board.connections.iter().any(|link| {
                        link.to.node == board.parts[index].id
                            && board
                                .parts
                                .iter()
                                .position(|part| part.id == link.from.node)
                                .is_some_and(|from| host[from] != host[index])
                    })
            })
            .collect();
        Self {
            enabled: true,
            egress,
            pps: host
                .iter()
                .map(|index| zone_fact(*index, "ppsLimit").unwrap_or(0.0))
                .collect(),
            disk_read_ms,
            virt_ms: host
                .iter()
                .map(|index| zone_fact(*index, "virtNetUs").unwrap_or(0.0) / 1000.0)
                .collect(),
            quota_tb: board
                .zones
                .iter()
                .map(|zone| fact(&zone.props, "transferTb").unwrap_or(-1.0))
                .collect(),
            packets: classes
                .iter()
                .map(|class| {
                    libm::ceil(class.req_bytes.max(1) as f64 / PACKET_BYTES)
                        + libm::ceil(class.resp_bytes.max(1) as f64 / PACKET_BYTES)
                })
                .collect(),
            host,
        }
    }

    pub fn enabled(&self) -> bool {
        self.enabled
    }

    /// Requests per second that the packet limit allows, for a class mix
    /// with these weights. f64::MAX with no limit.
    pub fn packet_capacity(&self, part: usize, weights: impl Fn(usize) -> f64) -> f64 {
        let limit = self.pps.get(part).copied().unwrap_or(0.0);
        if limit <= 0.0 {
            return f64::MAX;
        }
        let packets: f64 = (0..self.packets.len())
            .map(|class| weights(class) * self.packets[class])
            .sum();
        if packets > 0.0 {
            limit / packets
        } else {
            f64::MAX
        }
    }

    pub fn disk_read_ms(&self, part: usize) -> f64 {
        self.disk_read_ms.get(part).copied().unwrap_or(0.0)
    }

    /// Extra ms of a link from one part to another.
    pub fn link_ms(&self, from: usize, to: usize) -> f64 {
        if self.host[from] == self.host[to] {
            return 0.0;
        }
        self.virt_ms[from] + self.virt_ms[to]
    }

    /// Monthly TB above the quota of each host, with the response bytes that
    /// each part served so far.
    fn overage_tb(&self, response_bytes: impl Fn(usize) -> f64, seconds: f64) -> Vec<(usize, f64)> {
        let month = MONTH_SECONDS / seconds.max(0.000_001);
        let mut used = vec![0.0; self.quota_tb.len()];
        for (part, host) in self.host.iter().enumerate() {
            if let Some(host) = host
                && self.egress[part]
            {
                used[*host] += response_bytes(part) * month / 1e12;
            }
        }
        self.quota_tb
            .iter()
            .enumerate()
            .filter(|(_, quota)| **quota >= 0.0)
            .map(|(host, quota)| (host, (used[host] - quota).max(0.0)))
            .collect()
    }

    pub fn lines(
        &self,
        board: &BoardSnapshot,
        data: &Resources,
        response_bytes: impl Fn(usize) -> f64,
        seconds: f64,
    ) -> Vec<CostLine> {
        self.overage_tb(response_bytes, seconds)
            .into_iter()
            .map(|(host, tb)| {
                crate::billing::line(
                    &data.prices,
                    "transfer.overage",
                    &board.zones[host].id,
                    tb * 1000.0,
                    "GB",
                )
            })
            .collect()
    }

    pub fn cost(
        &self,
        data: &Resources,
        response_bytes: impl Fn(usize) -> f64,
        seconds: f64,
    ) -> f64 {
        let price = data
            .prices
            .items
            .get("transfer.overage")
            .map_or(0.0, |item| item.usd);
        self.overage_tb(response_bytes, seconds)
            .iter()
            .map(|(_, tb)| tb * 1000.0 * price)
            .sum()
    }
}
