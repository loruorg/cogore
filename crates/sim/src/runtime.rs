//! Fixed part settings. Read once when a board is compiled, not each tick.
use cogore_content::{Part, PartSpec};

use crate::{
    board_check::{flag, number},
    resources::Resources,
};

#[derive(Clone, Copy, Debug)]
pub(crate) struct Settings {
    pub autoscale: bool,
    pub circuit_breaker: bool,
    pub timeout_ms: f64,
    pub hot_row_share: f64,
    pub counter_shards: f64,
    pub log_bytes: f64,
    pub retention_s: f64,
    pub ship_logs: bool,
    pub disk_used_gb: f64,
    pub disk_gb: f64,
    pub error_rate: f64,
    pub max_connections: f64,
    pub nic_mbps: f64,
    pub mtbf_hours: f64,
    pub recovery_s: f64,
    pub local_hot_keys: bool,
    pub personalize_header: bool,
}

impl Settings {
    pub(crate) fn new(part: &Part, spec: &PartSpec, data: &Resources) -> Self {
        let props = &part.props;
        Self {
            autoscale: flag(props, "autoscale", false),
            circuit_breaker: flag(props, "circuitBreaker", false),
            timeout_ms: number(props, "timeoutMs", 10_000.0),
            hot_row_share: number(props, "hotRowShare", 0.0),
            counter_shards: if flag(props, "shardedCounter", false) {
                number(props, "partitions", 1.0)
            } else {
                1.0
            },
            log_bytes: number(props, "logBytesPerRequest", 0.0),
            retention_s: number(props, "logRetentionS", 86_400.0),
            ship_logs: flag(props, "shipLogs", false),
            disk_used_gb: number(props, "diskUsedGb", 0.0),
            disk_gb: number(props, "diskGb", 10.0),
            error_rate: number(props, "errorRate", 0.0),
            max_connections: number(props, "maxConnections", 200.0),
            nic_mbps: crate::network::nic(part, data),
            mtbf_hours: spec.failure.mtbf_hours,
            recovery_s: spec.failure.recovery_s,
            local_hot_keys: flag(props, "localHotKeys", false),
            personalize_header: flag(props, "personalizeHeader", false),
        }
    }
}
