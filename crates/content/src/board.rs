use crate::catalog::{PartCatalog, Protocol};
use crate::validate::ValidationError;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use ts_rs::TS;

pub const BOARD_SCHEMA: u32 = 1;

/// Board entity IDs are ASCII and stay unchanged during canonicalization.
pub fn is_valid_board_id(id: &str) -> bool {
    (1..=32).contains(&id.len())
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'))
}

pub fn board_id_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
    // The final assertion also rejects a final newline in ECMAScript validators.
    schemars::json_schema!({
        "type": "string", "minLength": 1, "maxLength": 32,
        "pattern": "^[A-Za-z0-9_-]{1,32}$(?![\\s\\S])"
    })
}

pub fn optional_board_id_schema(generator: &mut schemars::SchemaGenerator) -> schemars::Schema {
    schemars::json_schema!({"anyOf": [board_id_schema(generator), {"type": "null"}]})
}

fn check_board_id(id: &str) -> Result<(), ValidationError> {
    if is_valid_board_id(id) {
        Ok(())
    } else {
        Err(ValidationError::at(
            "board.id",
            "Board IDs need 1 to 32 ASCII letters, digits, underscores, or hyphens",
        ))
    }
}
pub fn schema_version() -> u32 {
    BOARD_SCHEMA
}
pub fn catalog_version() -> String {
    "1".into()
}
pub fn price_version() -> String {
    "2026-10".into()
}
pub fn one() -> f64 {
    1.0
}
pub fn yes() -> bool {
    true
}

#[derive(Clone, Debug, Serialize, JsonSchema, TS, PartialEq)]
#[serde(untagged)]
pub enum PropertyValue {
    Bool(bool),
    Number(f64),
    Text(String),
    TextList(Vec<String>),
}
impl PropertyValue {
    pub fn number(&self) -> Option<f64> {
        if let Self::Number(v) = self {
            Some(*v)
        } else {
            None
        }
    }
    pub fn boolean(&self) -> Option<bool> {
        if let Self::Bool(v) = self {
            Some(*v)
        } else {
            None
        }
    }
    pub fn text(&self) -> Option<&str> {
        if let Self::Text(v) = self {
            Some(v)
        } else {
            None
        }
    }
}
pub type Properties = BTreeMap<String, PropertyValue>;

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, TS, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BoardSnapshot {
    #[serde(default = "schema_version")]
    #[schemars(range(min = 1, max = 1))]
    pub schema: u32,
    #[serde(default = "catalog_version")]
    pub catalog_version: String,
    #[serde(default = "price_version")]
    pub price_table: String,
    #[serde(default)]
    pub parts: Vec<Part>,
    #[serde(default)]
    pub connections: Vec<Connection>,
    #[serde(default)]
    pub zones: Vec<Zone>,
}
impl Default for BoardSnapshot {
    fn default() -> Self {
        Self {
            schema: BOARD_SCHEMA,
            catalog_version: catalog_version(),
            price_table: price_version(),
            parts: vec![],
            connections: vec![],
            zones: vec![],
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, JsonSchema, TS, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Part {
    #[schemars(schema_with = "board_id_schema")]
    pub id: String,
    #[serde(rename = "type")]
    pub part_type: String,
    #[serde(default)]
    pub x: f64,
    #[serde(default)]
    pub y: f64,
    #[serde(default)]
    #[schemars(schema_with = "optional_board_id_schema")]
    pub parent: Option<String>,
    #[serde(
        default,
        deserialize_with = "crate::link_physics::deserialize_properties"
    )]
    #[schemars(schema_with = "crate::link_physics::properties_schema")]
    pub props: Properties,
    #[serde(default)]
    pub locked: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, TS, PartialEq, Eq, Default)]
pub enum ZoneType {
    #[serde(rename = "zone.die")]
    Die,
    #[serde(rename = "zone.core")]
    Core,
    #[serde(rename = "zone.numa")]
    Numa,
    #[serde(rename = "zone.datacenter")]
    Datacenter,
    #[serde(rename = "zone.row")]
    Row,
    #[serde(rename = "zone.rack")]
    Rack,
    #[serde(rename = "zone.power")]
    Power,
    #[serde(rename = "zone.region")]
    Region,
    #[serde(rename = "zone.az")]
    Az,
    #[serde(rename = "zone.vpc")]
    Vpc,
    #[default]
    #[serde(rename = "zone.host")]
    Host,
}
impl ZoneType {
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::Die => "zone.die",
            Self::Core => "zone.core",
            Self::Numa => "zone.numa",
            Self::Datacenter => "zone.datacenter",
            Self::Row => "zone.row",
            Self::Rack => "zone.rack",
            Self::Power => "zone.power",
            Self::Region => "zone.region",
            Self::Az => "zone.az",
            Self::Vpc => "zone.vpc",
            Self::Host => "zone.host",
        }
    }
}
#[derive(Clone, Debug, Default, Serialize, Deserialize, JsonSchema, TS, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Zone {
    #[schemars(schema_with = "board_id_schema")]
    pub id: String,
    #[serde(rename = "type")]
    pub zone_type: ZoneType,
    #[serde(default)]
    pub x: f64,
    #[serde(default)]
    pub y: f64,
    pub w: f64,
    pub h: f64,
    #[serde(default)]
    #[schemars(schema_with = "optional_board_id_schema")]
    pub parent: Option<String>,
    #[serde(
        default,
        deserialize_with = "crate::link_physics::deserialize_properties"
    )]
    #[schemars(schema_with = "crate::link_physics::properties_schema")]
    pub props: Properties,
    #[serde(default)]
    pub locked: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, JsonSchema, TS, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Endpoint {
    #[schemars(schema_with = "board_id_schema")]
    pub node: String,
    pub port: String,
}

#[derive(Clone, Debug, Serialize, JsonSchema, TS, PartialEq)]
#[serde(untagged)]
pub enum AutoOrNumber {
    Auto(Auto),
    Number(f64),
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema, TS, PartialEq, Eq)]
pub enum Auto {
    #[serde(rename = "auto")]
    Auto,
}
impl Default for AutoOrNumber {
    fn default() -> Self {
        Self::Auto(Auto::Auto)
    }
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, JsonSchema, TS, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum BackoffKind {
    None,
    Fixed,
    Linear,
    #[default]
    Exponential,
}
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, TS, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Backoff {
    pub kind: BackoffKind,
    pub base_ms: f64,
    pub max_ms: f64,
}
impl Default for Backoff {
    fn default() -> Self {
        Self {
            kind: BackoffKind::Exponential,
            base_ms: 100.0,
            max_ms: 30_000.0,
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, TS, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConnectionPool {
    pub max_connections: u32,
    pub idle_timeout_ms: f64,
    pub keep_alive: bool,
}
impl Default for ConnectionPool {
    fn default() -> Self {
        Self {
            max_connections: 6,
            idle_timeout_ms: 30_000.0,
            keep_alive: true,
        }
    }
}
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, JsonSchema, TS, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Direction {
    One,
    #[default]
    Both,
}
pub fn timeout_ms() -> f64 {
    10_000.0
}
pub fn jitter() -> f64 {
    0.2
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, TS, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Connection {
    #[schemars(schema_with = "board_id_schema")]
    pub id: String,
    pub from: Endpoint,
    pub to: Endpoint,
    pub protocol: Protocol,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "crate::link_physics::present"
    )]
    #[schemars(with = "crate::Medium")]
    #[ts(optional)]
    pub medium: Option<crate::Medium>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "crate::link_physics::deserialize_length"
    )]
    #[schemars(schema_with = "crate::link_physics::length_schema")]
    #[ts(optional)]
    pub length_m: Option<f64>,
    #[serde(default)]
    pub bandwidth: AutoOrNumber,
    #[serde(default)]
    pub latency: AutoOrNumber,
    #[serde(default = "yes")]
    pub tls: bool,
    #[serde(default)]
    pub loss: f64,
    #[serde(default = "timeout_ms")]
    pub timeout_ms: f64,
    #[serde(default)]
    pub retries: u32,
    #[serde(default)]
    pub backoff: Backoff,
    #[serde(default = "jitter")]
    pub jitter: f64,
    #[serde(default)]
    pub pool: ConnectionPool,
    #[serde(default)]
    pub dir: Direction,
    #[serde(default)]
    pub cut: bool,
    /// Mutual TLS: both ends prove their service identity with a certificate.
    /// False keeps every existing result.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub mtls: bool,
    /// Database rights of the calls on this link. Absent: full rights, as before.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub grant: Option<Grant>,
}
/// Database rights of a link.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, JsonSchema, TS, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Grant {
    /// Reads only.
    Read,
    /// Reads, writes and deletes of rows.
    Write,
    /// All rights.
    Admin,
}
impl Default for Connection {
    fn default() -> Self {
        Self {
            id: String::new(),
            from: Endpoint::default(),
            to: Endpoint::default(),
            protocol: Protocol::Http2,
            medium: None,
            length_m: None,
            bandwidth: AutoOrNumber::default(),
            latency: AutoOrNumber::default(),
            tls: true,
            loss: 0.0,
            timeout_ms: timeout_ms(),
            retries: 0,
            backoff: Backoff::default(),
            jitter: jitter(),
            pool: ConnectionPool::default(),
            dir: Direction::Both,
            cut: false,
            mtls: false,
            grant: None,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SimBoardFile {
    pub schema: u32,
    pub catalog_version: String,
    pub snapshot: BoardSnapshot,
}

/// Coordinates are retained so a saved board has one stable wire representation.
pub fn canonicalize(
    board: &BoardSnapshot,
    catalog: &PartCatalog,
) -> Result<BoardSnapshot, ValidationError> {
    if board.schema != BOARD_SCHEMA {
        return Err(ValidationError::at(
            "board.schema",
            "unsupported board schema",
        ));
    }
    let mut out = board.clone();
    crate::placement::validate_placement(&out)?;
    out.parts.sort_by(|a, b| a.id.cmp(&b.id));
    out.connections.sort_by(|a, b| a.id.cmp(&b.id));
    out.zones.sort_by(|a, b| a.id.cmp(&b.id));
    let mut all_ids = BTreeSet::new();
    for id in out
        .parts
        .iter()
        .map(|p| &p.id)
        .chain(out.zones.iter().map(|p| &p.id))
        .chain(out.connections.iter().map(|p| &p.id))
    {
        check_board_id(id)?;
        if !all_ids.insert(id.clone()) {
            return Err(ValidationError::at("board.id", "duplicate board ID"));
        }
    }
    for parent in out
        .parts
        .iter()
        .filter_map(|part| part.parent.as_deref())
        .chain(out.zones.iter().filter_map(|zone| zone.parent.as_deref()))
    {
        check_board_id(parent)?;
    }
    for link in &out.connections {
        check_board_id(&link.from.node)?;
        check_board_id(&link.to.node)?;
    }
    let zone_ids: BTreeSet<_> = out.zones.iter().map(|z| z.id.clone()).collect();
    for part in &mut out.parts {
        let entry = catalog
            .parts
            .get(&part.part_type)
            .ok_or_else(|| ValidationError::at(&part.id, "unknown part type"))?;
        entry.fill_and_validate(&mut part.props)?;
        part.x = canonical_float(part.x)?;
        part.y = canonical_float(part.y)?;
        if part
            .parent
            .as_ref()
            .is_some_and(|id| !zone_ids.contains(id))
        {
            return Err(ValidationError::at(&part.id, "parent zone does not exist"));
        }
    }
    for zone in &mut out.zones {
        zone.x = canonical_float(zone.x)?;
        zone.y = canonical_float(zone.y)?;
        zone.w = canonical_float(zone.w)?;
        zone.h = canonical_float(zone.h)?;
        if zone.w <= 0.0 || zone.h <= 0.0 {
            return Err(ValidationError::at(
                &zone.id,
                "zone dimensions must be positive",
            ));
        }
        if zone
            .parent
            .as_ref()
            .is_some_and(|id| !zone_ids.contains(id))
        {
            return Err(ValidationError::at(&zone.id, "parent zone does not exist"));
        }
        for value in zone.props.values_mut() {
            if let PropertyValue::Number(n) = value {
                *n = canonical_float(*n)?;
            }
        }
    }
    for zone in &out.zones {
        let mut visited = BTreeSet::new();
        let mut current = Some(zone.id.as_str());
        while let Some(id) = current {
            if !visited.insert(id) {
                return Err(ValidationError::at(id, "zone containment cycle"));
            }
            current = out
                .zones
                .iter()
                .find(|z| z.id == id)
                .and_then(|z| z.parent.as_deref());
        }
    }
    let mut port_counts: BTreeMap<(String, String), usize> = BTreeMap::new();
    for link in &mut out.connections {
        if let Some(length) = link.length_m {
            link.length_m = Some(crate::link_physics::length_m(length)?);
        }
        for (endpoint, source) in [(&link.from, true), (&link.to, false)] {
            let part = out
                .parts
                .iter()
                .find(|p| p.id == endpoint.node)
                .ok_or_else(|| ValidationError::at(&link.id, "connection node does not exist"))?;
            let entry = &catalog.parts[&part.part_type];
            let port = entry
                .ports
                .iter()
                .find(|p| p.id == endpoint.port)
                .ok_or_else(|| ValidationError::at(&link.id, "connection port does not exist"))?;
            if !port.protocols.contains(&link.protocol) || !port.dir.accepts(source) {
                return Err(ValidationError::at(
                    &link.id,
                    "port direction or protocol is incompatible",
                ));
            }
            let count = port_counts
                .entry((endpoint.node.clone(), endpoint.port.clone()))
                .or_default();
            *count += 1;
            if *count > port.max_links as usize {
                return Err(ValidationError::at(&link.id, "port link limit exceeded"));
            }
        }
        for value in [&mut link.bandwidth, &mut link.latency] {
            if let AutoOrNumber::Number(n) = value {
                *n = canonical_float(*n)?;
                if *n < 0.0 {
                    return Err(ValidationError::at(&link.id, "negative network value"));
                }
            }
        }
        link.loss = canonical_float(link.loss)?;
        link.jitter = canonical_float(link.jitter)?;
        link.timeout_ms = canonical_float(link.timeout_ms)?;
        link.backoff.base_ms = canonical_float(link.backoff.base_ms)?;
        link.backoff.max_ms = canonical_float(link.backoff.max_ms)?;
        link.pool.idle_timeout_ms = canonical_float(link.pool.idle_timeout_ms)?;
        if !(0.0..=1.0).contains(&link.loss)
            || !(0.0..=1.0).contains(&link.jitter)
            || link.timeout_ms <= 0.0
            || link.pool.max_connections == 0
            || link.pool.idle_timeout_ms < 0.0
            || link.backoff.base_ms < 0.0
            || link.backoff.max_ms < link.backoff.base_ms
        {
            return Err(ValidationError::at(&link.id, "invalid connection limits"));
        }
    }
    Ok(out)
}

pub fn canonical_float(value: f64) -> Result<f64, ValidationError> {
    if !value.is_finite() || value.abs() > 1e12 {
        return Err(ValidationError::at(
            "number",
            "number must be finite and at most 1e12 in magnitude",
        ));
    }
    // floor(x + 0.5) matches Math.round, including negative half values.
    let rounded = (value * 1_000_000.0 + 0.5).floor() / 1_000_000.0;
    Ok(if rounded == 0.0 { 0.0 } else { rounded })
}

pub fn canonical_json(
    board: &BoardSnapshot,
    catalog: &PartCatalog,
) -> Result<String, ValidationError> {
    let value = serde_json::to_value(canonicalize(board, catalog)?)
        .map_err(|e| ValidationError::at("board", &e.to_string()))?;
    fn write(value: &serde_json::Value, out: &mut String) {
        match value {
            serde_json::Value::Number(n) => {
                out.push_str(&n.as_f64().expect("JSON number").to_string())
            }
            serde_json::Value::Array(items) => {
                out.push('[');
                for (i, item) in items.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    write(item, out);
                }
                out.push(']');
            }
            serde_json::Value::Object(items) => {
                out.push('{');
                for (i, (key, item)) in items.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    out.push_str(&serde_json::to_string(key).expect("JSON string"));
                    out.push(':');
                    write(item, out);
                }
                out.push('}');
            }
            _ => out.push_str(&serde_json::to_string(value).expect("JSON scalar")),
        }
    }
    let mut out = String::new();
    write(&value, &mut out);
    Ok(out)
}
