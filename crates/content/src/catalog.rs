use crate::board::{Properties, PropertyValue, canonical_float};
use crate::validate::ValidationError;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use ts_rs::TS;

#[derive(
    Clone,
    Copy,
    Debug,
    Default,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Serialize,
    Deserialize,
    JsonSchema,
    TS,
)]
#[serde(rename_all = "lowercase")]
pub enum Protocol {
    Http1,
    #[default]
    Http2,
    Http3,
    Grpc,
    Graphql,
    Websocket,
    Sse,
    Longpoll,
    Tcp,
    Udp,
    Webrtc,
    Amqp,
    Kafka,
    Mqtt,
    Sql,
    Resp,
    S3,
    Dns,
    Gossip,
    Jsonrpc,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
pub enum BehaviourKind {
    Client,
    Zone,
    Service,
    Lb,
    Cache,
    SqlDb,
    KvDb,
    Log,
    Queue,
    ObjectStore,
    Cdn,
    Dns,
    Search,
    Olap,
    StreamProc,
    Batch,
    GpuInfer,
    CpuInfer,
    VectorDb,
    FeatureStore,
    LlmApi,
    Agent,
    Sandbox,
    ChainNode,
    Wallet,
    Matching,
    Security,
    Observability,
    EdgeFn,
    Path,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "lowercase")]
pub enum PortDirection {
    In,
    Out,
    Both,
}
impl PortDirection {
    pub fn accepts(self, source: bool) -> bool {
        self == Self::Both
            || if source {
                self == Self::Out
            } else {
                self == Self::In
            }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "lowercase")]
pub enum Side {
    Top,
    Right,
    Bottom,
    Left,
}
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PortSpec {
    pub id: String,
    pub dir: PortDirection,
    pub protocols: Vec<Protocol>,
    pub max_links: u32,
    pub default_side: Side,
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, TS)]
#[serde(tag = "type", rename_all = "lowercase", deny_unknown_fields)]
pub enum PropertySpec {
    Number {
        default: f64,
        min: f64,
        max: f64,
        #[serde(default)]
        integer: bool,
        editable: bool,
        #[serde(default)]
        unit: Option<String>,
    },
    Boolean {
        default: bool,
        editable: bool,
    },
    String {
        default: String,
        #[serde(default)]
        values: Vec<String>,
        editable: bool,
    },
    List {
        default: Vec<String>,
        editable: bool,
    },
}
impl PropertySpec {
    pub fn default_value(&self) -> PropertyValue {
        match self {
            Self::Number { default, .. } => PropertyValue::Number(*default),
            Self::Boolean { default, .. } => PropertyValue::Bool(*default),
            Self::String { default, .. } => PropertyValue::Text(default.clone()),
            Self::List { default, .. } => PropertyValue::TextList(default.clone()),
        }
    }
    pub fn editable(&self) -> bool {
        match self {
            Self::Number { editable, .. }
            | Self::Boolean { editable, .. }
            | Self::String { editable, .. }
            | Self::List { editable, .. } => *editable,
        }
    }
    pub fn validate(&self, name: &str, value: &mut PropertyValue) -> Result<(), ValidationError> {
        let valid = match (self, value) {
            (
                Self::Number {
                    min, max, integer, ..
                },
                PropertyValue::Number(n),
            ) => {
                *n = canonical_float(*n)?;
                *n >= *min && *n <= *max && (!integer || n.fract() == 0.0)
            }
            (Self::Boolean { .. }, PropertyValue::Bool(_)) => true,
            (Self::String { values, .. }, PropertyValue::Text(s)) => {
                values.is_empty() || values.contains(s)
            }
            (Self::List { .. }, PropertyValue::TextList(_)) => true,
            _ => false,
        };
        if valid {
            Ok(())
        } else {
            Err(ValidationError::at(
                name,
                "property type, range, or value is invalid",
            ))
        }
    }
}
#[derive(Clone, Debug, Default, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Capacity {
    pub vcpu: f64,
    pub ram_gb: f64,
    pub disk_gb: f64,
    pub nic_mbps: f64,
    pub disk_iops: f64,
    pub disk_mb_s: f64,
    pub ops_per_second: f64,
}
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
pub struct Latency {
    pub median: f64,
    pub p99: f64,
}
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Memory {
    pub base_mb: f64,
    pub per_request_kb: f64,
    pub per_connection_kb: f64,
}
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FailureModel {
    pub mtbf_hours: f64,
    pub recovery_s: f64,
}
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PartSpec {
    pub id: String,
    pub family: String,
    pub behaviour: BehaviourKind,
    pub tier: u8,
    pub glyph: String,
    pub ports: Vec<PortSpec>,
    pub props: BTreeMap<String, PropertySpec>,
    pub capacity: Capacity,
    pub latency: Latency,
    pub memory: Memory,
    pub price_item: String,
    pub failure: FailureModel,
    pub unlock_world: String,
}
impl PartSpec {
    pub fn fill_and_validate(&self, props: &mut Properties) -> Result<(), ValidationError> {
        crate::link_physics::validate_region(props)?;
        crate::canonical_coordinates(props)?;
        for name in props.keys() {
            if !matches!(name.as_str(), "lat" | "lon") && !self.props.contains_key(name) {
                return Err(ValidationError::at(
                    name,
                    "property is not in the part catalog",
                ));
            }
        }
        for (name, schema) in &self.props {
            // Shared placement fields have no inferred location or catalog default.
            if matches!(name.as_str(), "lat" | "lon") {
                continue;
            }
            schema.validate(
                name,
                props
                    .entry(name.clone())
                    .or_insert_with(|| schema.default_value()),
            )?;
        }
        crate::link_physics::validate_region(props)
    }
}
#[derive(Clone, Debug, Default, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PartCatalog {
    pub version: String,
    pub parts: BTreeMap<String, PartSpec>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
pub enum Transport {
    TcpTls,
    Tcp,
    Udp,
    Quic,
    UdpSrtp,
    Http,
    Http2,
    Https,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
pub enum PushModel {
    None,
    Both,
    OneWay,
    Pull,
    Subscription,
    Pseudo,
}
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProtocolSpec {
    pub id: Protocol,
    pub transport: Transport,
    pub handshake_rtt: f64,
    pub resumed_rtt: f64,
    pub header_bytes: u32,
    pub payload_factor: f64,
    pub cpu_factor: f64,
    pub multiplexed: bool,
    pub connections_per_origin: Option<u32>,
    pub head_of_line: bool,
    pub push: PushModel,
    pub ack_round_trips: u8,
    pub ram_per_connection_kb: f64,
}
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProtocolTable {
    pub version: String,
    pub protocols: Vec<ProtocolSpec>,
}
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Region {
    pub id: crate::RegionId,
    pub continent: String,
    #[serde(deserialize_with = "crate::link_physics::latitude")]
    #[schemars(range(min = -90, max = 90))]
    pub latitude: f64,
    #[serde(deserialize_with = "crate::link_physics::longitude")]
    #[schemars(range(min = -180, max = 180))]
    pub longitude: f64,
}
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LatencyRange {
    pub min: f64,
    pub max: f64,
}
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct NetworkDefaults {
    pub version: String,
    pub same_host_ms: f64,
    pub same_az_ms: f64,
    pub cross_az_ms: f64,
    pub same_continent_ms: LatencyRange,
    pub cross_continent_ms: LatencyRange,
    pub client_rtt_ms: BTreeMap<String, LatencyRange>,
    pub default_nic_mbps: f64,
    pub max_segment_bytes: u32,
    pub regions: Vec<Region>,
}
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PriceItem {
    pub unit: PriceUnit,
    pub usd: f64,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
pub enum PriceUnit {
    Month,
    Gb,
    GbMonth,
    MillionRequests,
    MillionInputTokens,
    MillionOutputTokens,
    ThousandRequests,
}
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PriceTable {
    pub version: String,
    pub currency: String,
    pub items: BTreeMap<String, PriceItem>,
}
