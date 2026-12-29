#[cfg(feature = "replay-state")]
#[path = "replay_state/network.rs"]
mod replay_state;
use cogore_content::{
    AutoOrNumber, BehaviourKind, BoardSnapshot, Connection, Part, Protocol, ProtocolSpec,
    RegionRtt, TrafficClass, Transport,
};

use crate::{
    board_check::{flag, host_index, number, text},
    resources::Resources,
};

#[derive(Debug, Clone)]
pub(crate) struct LinkModel {
    pub from: usize,
    pub to: usize,
    pub protocol: ProtocolSpec,
    pub latency_ms: f64,
    pub class_latency_ms: Vec<f64>,
    pub bandwidth_mbps: f64,
    pub physical_bandwidth_mbps: f64,
    pub bytes: Vec<f64>,
    pub new_connection_ratio: f64,
    pub handshake_rtt: f64,
    pub clients: f64,
    pub connections: f64,
    pub idle_seconds: f64,
    pub cut: bool,
    pub loss: f64,
}

impl LinkModel {
    pub fn new(
        link: &Connection,
        board: &BoardSnapshot,
        data: &Resources,
        classes: &[TrafficClass],
        rtt: &[RegionRtt],
    ) -> Self {
        let from = board
            .parts
            .iter()
            .position(|part| part.id == link.from.node)
            .expect("validated source");
        let to = board
            .parts
            .iter()
            .position(|part| part.id == link.to.node)
            .expect("validated target");
        let a = &board.parts[from];
        let b = &board.parts[to];
        let mut protocol = data
            .protocols
            .protocols
            .iter()
            .find(|entry| entry.id == link.protocol)
            .expect("validated protocol")
            .clone();
        if protocol.id == Protocol::Mqtt {
            protocol.ack_round_trips = number(&b.props, "qos", 0.0) as u8;
        }
        let latency_ms = match link.latency {
            AutoOrNumber::Number(value) => value,
            AutoOrNumber::Auto(_) => {
                if data.catalog.parts[&b.part_type].behaviour == BehaviourKind::Dns {
                    0.0
                } else {
                    placement_rtt(a, b, board, data, rtt)
                }
            }
        };
        let class_latency_ms = classes
            .iter()
            .map(|class| {
                if matches!(link.latency, AutoOrNumber::Auto(_))
                    && data.catalog.parts[&a.part_type].behaviour == BehaviourKind::Dns
                {
                    board
                        .parts
                        .iter()
                        .find(|part| part.id == class.from)
                        .map_or(latency_ms, |client| {
                            placement_rtt(client, b, board, data, rtt)
                        })
                } else {
                    latency_ms
                }
            })
            .collect();
        let bandwidth_mbps = match link.bandwidth {
            AutoOrNumber::Number(value) => value,
            AutoOrNumber::Auto(_) => nic(a, data).min(nic_capacity(b, data, false)),
        };
        let b_kind = data.catalog.parts[&b.part_type].behaviour;
        let bytes = classes
            .iter()
            .map(|class| {
                (class.req_bytes as f64
                    + class.resp_bytes as f64
                        * compression_factor(number(&b.props, "compressionLevel", 0.0))
                        * crate::client::response_factor(b, b_kind, class))
                    * protocol.payload_factor
                    + protocol.header_bytes as f64 * 2.0
            })
            .collect();
        let new_connection_ratio = if !link.pool.keep_alive || !flag(&a.props, "keepAlive", true) {
            1.0
        } else {
            number(&a.props, "newConnectionRatio", 0.01).clamp(0.0, 1.0)
        };
        let clients = if data.catalog.parts[&a.part_type].behaviour == BehaviourKind::Client {
            number(&a.props, "connections", 1.0).max(1.0)
        } else {
            1.0
        };
        let connections = link
            .pool
            .max_connections
            .min(protocol.connections_per_origin.unwrap_or(u32::MAX))
            .max(1) as f64
            * clients;
        let mut handshake_rtt =
            if protocol.transport == Transport::Quic && flag(&a.props, "zeroRtt", false) {
                protocol.resumed_rtt
            } else {
                protocol.handshake_rtt
            };
        if !link.tls
            && matches!(
                protocol.transport,
                Transport::TcpTls | Transport::Http2 | Transport::Https
            )
        {
            handshake_rtt = (handshake_rtt - 1.0).max(0.0);
        }
        Self {
            from,
            to,
            protocol,
            latency_ms,
            class_latency_ms,
            bandwidth_mbps,
            physical_bandwidth_mbps: bandwidth_mbps,
            bytes,
            new_connection_ratio,
            handshake_rtt,
            clients,
            connections,
            idle_seconds: link.pool.idle_timeout_ms / 1000.0,
            cut: link.cut,
            loss: 1.0 - (1.0 - link.loss) * (1.0 - number(&a.props, "packetLoss", 0.0)),
        }
    }

    pub fn connection_ratio(&self, rate: f64) -> f64 {
        // A Poisson arrival sees an expired idle connection with this probability.
        let expired = libm::exp(-rate * self.idle_seconds / self.clients);
        self.new_connection_ratio + (1.0 - self.new_connection_ratio) * expired
    }

    pub fn pool_capacity(&self, rate: f64, bytes: f64) -> f64 {
        if !matches!(
            self.protocol.id,
            Protocol::Http1 | Protocol::Longpoll | Protocol::Sql | Protocol::S3
        ) {
            return f64::MAX;
        }
        let occupied_ms = self.latency_ms
            * (1.0 + self.handshake_rtt * self.connection_ratio(rate))
            + bytes * 8.0 / (self.bandwidth_mbps * 1000.0).max(0.000_001);
        self.connections * 1000.0 / occupied_ms.max(0.000_001)
    }

    pub fn usable_bandwidth(&self) -> f64 {
        if self.cut || self.loss >= 1.0 {
            return 0.0;
        }
        if self.loss <= 0.0 || !self.protocol.head_of_line {
            return self.bandwidth_mbps;
        }
        let mathis = 1460.0 * 8.0 * self.connections
            / ((self.latency_ms / 1000.0).max(0.000_001) * libm::sqrt(self.loss))
            / 1e6;
        self.bandwidth_mbps.min(mathis)
    }
}

pub(crate) fn nic(part: &Part, data: &Resources) -> f64 {
    nic_capacity(part, data, true)
}
fn nic_capacity(part: &Part, data: &Resources, outgoing: bool) -> f64 {
    let base = number(
        &part.props,
        "nicMbps",
        data.catalog.parts[&part.part_type].capacity.nic_mbps,
    );
    let per_instance = if outgoing {
        number(&part.props, "uplinkMbps", base)
    } else {
        base
    };
    per_instance
        * if data.catalog.parts[&part.part_type].behaviour == BehaviourKind::Client {
            number(&part.props, "connections", 1.0).max(1.0)
        } else {
            number(&part.props, "replicas", 1.0).max(1.0)
        }
}

fn placement_rtt(
    a: &Part,
    b: &Part,
    board: &BoardSnapshot,
    data: &Resources,
    rtt: &[RegionRtt],
) -> f64 {
    let a_host = host_index(board, a);
    let b_host = host_index(board, b);
    if a_host.is_some() && a_host == b_host {
        return data.network.same_host_ms;
    }
    let client_ms = if data.catalog.parts[&a.part_type].behaviour == BehaviourKind::Client {
        data.network
            .client_rtt_ms
            .get(text(
                &a.props,
                "networkType",
                match a.part_type.as_str() {
                    "client.mobile" => "mobile4g",
                    "client.iot" => "iot",
                    "client.partner" => "partner",
                    _ => "web",
                },
            ))
            .map_or(25.0, |range| (range.min + range.max) / 2.0)
    } else {
        0.0
    };
    let a_region = placement_property(a, board, "region", "eu-central");
    let b_region = placement_property(b, board, "region", "eu-central");
    if a_region == b_region {
        if client_ms > 0.0 {
            return client_ms;
        }
        if placement_property(a, board, "az", "a") == placement_property(b, board, "az", "a") {
            data.network.same_az_ms
        } else {
            data.network.cross_az_ms
        }
    } else if let Some(pair) = rtt.iter().find(|pair| {
        let (x, y) = (pair.a.as_str(), pair.b.as_str());
        (x == a_region && y == b_region) || (x == b_region && y == a_region)
    }) {
        // A level fact for this region pair replaces the continent range.
        client_ms + pair.ms
    } else {
        let first = data
            .network
            .regions
            .iter()
            .find(|region| region.id.as_str() == a_region);
        let second = data
            .network
            .regions
            .iter()
            .find(|region| region.id.as_str() == b_region);
        let range = if first
            .zip(second)
            .is_some_and(|(first, second)| first.continent == second.continent)
        {
            &data.network.same_continent_ms
        } else {
            &data.network.cross_continent_ms
        };
        client_ms + (range.min + range.max) / 2.0
    }
}

fn placement_property<'a>(
    part: &'a Part,
    board: &'a BoardSnapshot,
    key: &str,
    fallback: &'a str,
) -> &'a str {
    // The nearest containing zone defines physical placement.
    let mut parent = part.parent.as_deref();
    for _ in 0..board.zones.len() {
        let Some(zone) = board
            .zones
            .iter()
            .find(|zone| Some(zone.id.as_str()) == parent)
        else {
            break;
        };
        if let Some(value) = zone
            .props
            .get(key)
            .and_then(cogore_content::PropertyValue::text)
        {
            return value;
        }
        parent = zone.parent.as_deref();
    }
    text(&part.props, key, fallback)
}

/// Compression has diminishing byte savings. CPU work is charged by the service model.
pub(crate) fn compression_factor(level: f64) -> f64 {
    0.25 + 0.75 * libm::exp(-0.35 * level.clamp(0.0, 9.0))
}
