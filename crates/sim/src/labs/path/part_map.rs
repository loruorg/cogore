//! Private trusted hardware map. No public loader or Path runtime uses this stage.
use cogore_content::{
    BoardSnapshot, HardwareProfile, PartCatalog, PartSpec, PhysicsCatalog, PortDirection,
    Properties, PropertySpec, PropertyValue, path::*,
};
use serde::{Deserialize, Deserializer, Serialize, de};
use sha2::{Digest, Sha256};
use std::{collections::BTreeSet, fmt, marker::PhantomData};

pub(super) const MAX_ALTITUDE_MM: u64 = 1_000_000_000_000;

pub(super) fn check(ok: bool, path: &str, message: &str) -> Result<(), PathError> {
    if ok {
        Ok(())
    } else {
        Err(PathError::at(path, message))
    }
}

fn uint<'de, D: Deserializer<'de>, const MIN: u64, const MAX: u64>(d: D) -> Result<u64, D::Error> {
    let number = serde_json::Number::deserialize(d)?;
    let value = number
        .as_f64()
        .ok_or_else(|| de::Error::custom("Invalid integer."))?;
    if value.is_finite()
        && !value.is_sign_negative()
        && value.fract() == 0.0
        && value >= MIN as f64
        && value <= MAX as f64
        && value <= 9_007_199_254_740_991.0
    {
        Ok(value as u64)
    } else {
        Err(de::Error::custom("The integer is outside its bounds."))
    }
}

fn limited<'de, D: Deserializer<'de>, T: Deserialize<'de>, const MAX: usize>(
    d: D,
) -> Result<Vec<T>, D::Error> {
    struct Items<T, const MAX: usize>(PhantomData<T>);
    impl<'de, T: Deserialize<'de>, const MAX: usize> de::Visitor<'de> for Items<T, MAX> {
        type Value = Vec<T>;
        fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            write!(f, "at most {MAX} entries")
        }
        fn visit_seq<A: de::SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
            let mut result = Vec::with_capacity(seq.size_hint().unwrap_or(0).min(MAX));
            while result.len() < MAX {
                let Some(value) = seq.next_element()? else {
                    return Ok(result);
                };
                result.push(value);
            }
            if seq.next_element::<de::IgnoredAny>()?.is_some() {
                return Err(de::Error::custom("The array exceeds its bound."));
            }
            Ok(result)
        }
    }
    d.deserialize_seq(Items::<T, MAX>(PhantomData))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) enum Availability {
    Shared,
    PathOnly,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) enum DeviceKind {
    Endpoint,
    Switch,
    Nic,
    Stack,
    Bus,
    City,
    Landing,
    Ground,
    Satellite,
    Tower,
    Gpu,
}
impl DeviceKind {
    pub fn of(device: &NodeDevice) -> Self {
        match device {
            NodeDevice::Endpoint {} => Self::Endpoint,
            NodeDevice::Switch {} => Self::Switch,
            NodeDevice::Nic {} => Self::Nic,
            NodeDevice::Stack {} => Self::Stack,
            NodeDevice::Bus {} => Self::Bus,
            NodeDevice::City {} => Self::City,
            NodeDevice::Landing {} => Self::Landing,
            NodeDevice::Ground {} => Self::Ground,
            NodeDevice::Satellite {} => Self::Satellite,
            NodeDevice::Tower {} => Self::Tower,
            NodeDevice::Gpu { .. } => Self::Gpu,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) enum Framing {
    Ethernet,
    Raw,
    Pcie,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct PathPartMap {
    #[serde(deserialize_with = "uint::<_, 1, 1>")]
    pub schema: u64,
    pub version: PhysicsVersion,
    pub part_catalog: PhysicsBinding,
    pub physics: PhysicsBinding,
    #[serde(deserialize_with = "limited::<_, _, 256>")]
    pub parts: Vec<PartMapping>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct PartMapping {
    pub part_type: ProfileId,
    pub availability: Availability,
    pub device_kind: DeviceKind,
    pub configuration: ConfigurationSource,
    pub altitude: AltitudeSource,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub(super) enum ConfigurationSource {
    Fixed {
        value: PartConfiguration,
    },
    Property {
        key: PathId,
        #[serde(deserialize_with = "limited::<_, _, 64>")]
        cases: Vec<ConfigurationCase>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct ConfigurationCase {
    pub value: String,
    pub configuration: PartConfiguration,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct PartConfiguration {
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "cogore_content::link_physics::present"
    )]
    pub gpu_profile_id: Option<ProfileId>,
    #[serde(deserialize_with = "limited::<_, _, 64>")]
    pub ports: Vec<PortBinding>,
    #[serde(deserialize_with = "limited::<_, _, 64>")]
    pub delays: Vec<DelayBinding>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct PortBinding {
    pub port_id: PathId,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "cogore_content::link_physics::present"
    )]
    pub receive: Option<Framing>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "cogore_content::link_physics::present"
    )]
    pub egress: Option<EgressBinding>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub(super) enum EgressBinding {
    Ethernet {
        profile_id: ProfileId,
        #[serde(deserialize_with = "uint::<_, 46, 9000>")]
        mtu_payload_bytes: u64,
        queue: QueueLimit,
    },
    Raw {
        profile_id: ProfileId,
        queue: QueueLimit,
    },
    Pcie {
        profile_id: ProfileId,
        #[serde(deserialize_with = "uint::<_, 1, 16>")]
        lanes: u64,
        queue: QueueLimit,
    },
}
impl EgressBinding {
    pub fn framing(&self) -> Framing {
        match self {
            Self::Ethernet { .. } => Framing::Ethernet,
            Self::Raw { .. } => Framing::Raw,
            Self::Pcie { .. } => Framing::Pcie,
        }
    }
    pub fn profile_id(&self) -> &ProfileId {
        match self {
            Self::Ethernet { profile_id, .. }
            | Self::Raw { profile_id, .. }
            | Self::Pcie { profile_id, .. } => profile_id,
        }
    }
    pub fn from_resource(resource: &PathResource) -> Self {
        match resource {
            PathResource::EthernetEgress {
                profile_id,
                mtu_payload_bytes,
                queue,
                ..
            } => Self::Ethernet {
                profile_id: profile_id.clone(),
                mtu_payload_bytes: *mtu_payload_bytes,
                queue: queue.clone(),
            },
            PathResource::RawEgress {
                profile_id, queue, ..
            } => Self::Raw {
                profile_id: profile_id.clone(),
                queue: queue.clone(),
            },
            PathResource::PcieEgress {
                profile_id,
                lanes,
                queue,
                ..
            } => Self::Pcie {
                profile_id: profile_id.clone(),
                lanes: *lanes,
                queue: queue.clone(),
            },
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct DelayBinding {
    pub slot_id: PathId,
    pub action: DelayAction,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub(super) enum AltitudeSource {
    Fixed {
        #[serde(deserialize_with = "uint::<_, 0, 1000000000000>")]
        altitude_mm: u64,
    },
    Property {
        key: PathId,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) enum LengthPolicy {
    Explicit,
    Geometry,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) enum FixedPolicyKind {
    FixedTopology,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct FixedBoardPolicy {
    #[serde(deserialize_with = "uint::<_, 1, 1>")]
    pub schema: u64,
    pub kind: FixedPolicyKind,
    pub baseline: BoardSnapshot,
    #[serde(deserialize_with = "limited::<_, _, 256>")]
    pub delay_owners: Vec<DelayOwner>,
    #[serde(deserialize_with = "limited::<_, _, 1024>")]
    pub connections: Vec<ConnectionBinding>,
    #[serde(deserialize_with = "limited::<_, _, 16>")]
    pub control_mirrors: Vec<ControlMirror>,
    /// Knob properties that a Build choice board can change (round C1).
    /// Built only by the trusted reduction. Never read from a policy file.
    #[serde(skip)]
    pub free_props: Vec<(PathId, String)>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct DelayOwner {
    pub segment_id: PathId,
    pub part_id: PathId,
    pub slot_id: PathId,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct ConnectionBinding {
    pub connection_id: PathId,
    pub segment_id: PathId,
    pub length: LengthPolicy,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub(super) enum ControlMirror {
    Configuration {
        control_id: PathId,
        #[serde(deserialize_with = "limited::<_, _, 128>")]
        part_ids: Vec<PathId>,
    },
    Length {
        control_id: PathId,
        #[serde(deserialize_with = "limited::<_, _, 256>")]
        connection_ids: Vec<PathId>,
    },
}

pub(super) fn canonical_bytes<T: Serialize>(value: &T) -> Result<Vec<u8>, PathError> {
    fn write(value: &serde_json::Value, out: &mut Vec<u8>) -> serde_json::Result<()> {
        match value {
            serde_json::Value::Object(values) => {
                out.push(b'{');
                let mut entries: Vec<_> = values.iter().collect();
                entries.sort_unstable_by(|a, b| a.0.as_bytes().cmp(b.0.as_bytes()));
                for (at, (key, value)) in entries.into_iter().enumerate() {
                    if at > 0 {
                        out.push(b',');
                    }
                    serde_json::to_writer(&mut *out, key)?;
                    out.push(b':');
                    write(value, out)?;
                }
                out.push(b'}');
            }
            serde_json::Value::Array(values) => {
                out.push(b'[');
                for (at, value) in values.iter().enumerate() {
                    if at > 0 {
                        out.push(b',');
                    }
                    write(value, out)?;
                }
                out.push(b']');
            }
            _ => serde_json::to_writer(&mut *out, value)?,
        }
        Ok(())
    }
    let error = |e: serde_json::Error| PathError::at("binding", e.to_string());
    let value = serde_json::to_value(value).map_err(error)?;
    let mut out = Vec::new();
    write(&value, &mut out).map_err(error)?;
    Ok(out)
}

pub(super) fn digest<T: Serialize>(domain: &[u8], value: &T) -> Result<String, PathError> {
    let mut hash = Sha256::new();
    hash.update(domain);
    hash.update(canonical_bytes(value)?);
    Ok(hash
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect())
}

pub(super) fn strict_altitude(value: f64, path: &str) -> Result<u64, PathError> {
    check(
        value.is_finite()
            && !value.is_sign_negative()
            && value.fract() == 0.0
            && value <= MAX_ALTITUDE_MM as f64,
        path,
        "Altitude needs a nonnegative integer of at most 1000000000000 mm.",
    )?;
    Ok(value as u64)
}

impl PathPartMap {
    pub fn parse_json(input: &[u8]) -> Result<Self, PathError> {
        let result: Self = decode_path_integer_json(input)?;
        result.check_bounds()?;
        Ok(result)
    }
    fn check_bounds(&self) -> Result<(), PathError> {
        check(
            self.parts.len() <= 256,
            "partMap.parts",
            "The map exceeds 256 parts.",
        )?;
        let mut configurations = 0_usize;
        let mut rows = 0_usize;
        for mapping in &self.parts {
            let count = match &mapping.configuration {
                ConfigurationSource::Fixed { .. } => 1,
                ConfigurationSource::Property { cases, .. } => {
                    check(
                        !cases.is_empty() && cases.len() <= 64,
                        "partMap.configuration.cases",
                        "Use 1 to 64 configuration cases.",
                    )?;
                    cases.len()
                }
            };
            configurations = configurations
                .checked_add(count)
                .ok_or_else(|| PathError::at("partMap", "Configuration count overflow."))?;
            check(
                configurations <= 1024,
                "partMap",
                "The map exceeds 1024 configurations.",
            )?;
            for config in mapping.configurations() {
                check(
                    config.ports.len() <= 64 && config.delays.len() <= 64,
                    "partMap.configuration",
                    "A configuration exceeds its port or delay bound.",
                )?;
                rows = rows
                    .checked_add(config.ports.len())
                    .and_then(|count| count.checked_add(config.delays.len()))
                    .ok_or_else(|| PathError::at("partMap", "Configuration row count overflow."))?;
                check(
                    rows <= 8192,
                    "partMap",
                    "The map exceeds 8192 port and delay rows.",
                )?;
            }
        }
        Ok(())
    }
}

#[derive(Clone, Debug)]
pub(super) struct ValidatedPathPartMap {
    map: PathPartMap,
    parts: PartCatalog,
    physics: PhysicsCatalog,
    map_sha256: String,
    _catalog_sha256: String,
}
impl ValidatedPathPartMap {
    pub fn map(&self) -> &PathPartMap {
        &self.map
    }
    pub fn parts(&self) -> &PartCatalog {
        &self.parts
    }
    pub fn physics(&self) -> &PhysicsCatalog {
        &self.physics
    }
    pub fn map_sha256(&self) -> &str {
        &self.map_sha256
    }
    #[cfg(test)]
    #[allow(dead_code, reason = "Used by external Path source tests.")]
    pub fn catalog_sha256(&self) -> &str {
        &self._catalog_sha256
    }
    pub fn mapping(&self, part_type: &str) -> Result<&PartMapping, PathError> {
        self.map
            .parts
            .iter()
            .find(|entry| entry.part_type.as_str() == part_type)
            .ok_or_else(|| PathError::at("part.type", "The part has no trusted Path mapping."))
    }
}

impl PartMapping {
    pub fn configurations(&self) -> impl Iterator<Item = &PartConfiguration> {
        let (fixed, cases): (Option<&PartConfiguration>, &[ConfigurationCase]) =
            match &self.configuration {
                ConfigurationSource::Fixed { value } => (Some(value), &[]),
                ConfigurationSource::Property { cases, .. } => (None, cases),
            };
        fixed
            .into_iter()
            .chain(cases.iter().map(|case| &case.configuration))
    }
    pub fn configuration<'a>(
        &'a self,
        props: &Properties,
        path: &str,
    ) -> Result<&'a PartConfiguration, PathError> {
        match &self.configuration {
            ConfigurationSource::Fixed { value } => Ok(value),
            ConfigurationSource::Property { key, cases } => {
                let value = props
                    .get(key.as_str())
                    .and_then(PropertyValue::text)
                    .ok_or_else(|| {
                        PathError::at(path, "The configuration property needs a string.")
                    })?;
                cases
                    .iter()
                    .find(|case| case.value == value)
                    .map(|case| &case.configuration)
                    .ok_or_else(|| PathError::at(path, "The configuration value is not mapped."))
            }
        }
    }
    pub fn altitude(&self, props: &Properties, path: &str) -> Result<u64, PathError> {
        match &self.altitude {
            AltitudeSource::Fixed { altitude_mm } => Ok(*altitude_mm),
            AltitudeSource::Property { key } => strict_altitude(
                props
                    .get(key.as_str())
                    .and_then(PropertyValue::number)
                    .ok_or_else(|| PathError::at(path, "The altitude property needs a number."))?,
                path,
            ),
        }
    }
}

fn profile<'a>(
    physics: &'a PhysicsCatalog,
    id: &ProfileId,
    path: &str,
) -> Result<&'a HardwareProfile, PathError> {
    physics
        .profiles
        .iter()
        .find(|profile| profile.id() == id.as_str())
        .ok_or_else(|| PathError::at(path, "The hardware profile does not exist."))
}

fn validate_configuration(
    config: &PartConfiguration,
    mapping: &PartMapping,
    part: &PartSpec,
    physics: &PhysicsCatalog,
    path: &str,
) -> Result<(), PathError> {
    let gpu = match (&config.gpu_profile_id, mapping.device_kind) {
        (Some(id), DeviceKind::Gpu) => match profile(physics, id, path)? {
            value @ HardwareProfile::Gpu { .. } => Some(value),
            _ => {
                return Err(PathError::at(
                    path,
                    "A GPU configuration needs a GPU profile.",
                ));
            }
        },
        (None, DeviceKind::Gpu) | (Some(_), _) => {
            return Err(PathError::at(
                path,
                "Only GPU configurations must have a GPU profile.",
            ));
        }
        (None, _) => None,
    };
    let mut ports = BTreeSet::new();
    for (at, binding) in config.ports.iter().enumerate() {
        let path = format!("{path}.ports[{at}]");
        check(
            ports.insert(&binding.port_id),
            &path,
            "The port ID is repeated.",
        )?;
        let declared = part
            .ports
            .iter()
            .find(|port| port.id == binding.port_id.as_str())
            .ok_or_else(|| PathError::at(&path, "The declared part port does not exist."))?;
        check(
            binding.receive.is_some() || binding.egress.is_some(),
            &path,
            "A port needs receive or egress capability.",
        )?;
        check(
            binding.receive.is_none() || declared.dir != PortDirection::Out,
            &path,
            "Receive requires an input port.",
        )?;
        check(
            binding.egress.is_none() || declared.dir != PortDirection::In,
            &path,
            "Egress requires an output port.",
        )?;
        if let Some(egress) = &binding.egress {
            let service = profile(physics, egress.profile_id(), &path)?;
            check(
                matches!(
                    (egress, service),
                    (
                        EgressBinding::Ethernet { .. },
                        HardwareProfile::EthernetPort { .. }
                    ) | (EgressBinding::Raw { .. }, HardwareProfile::RawPort { .. })
                        | (EgressBinding::Pcie { .. }, HardwareProfile::Pcie { .. })
                ),
                &path,
                "The egress profile kind does not match.",
            )?;
            if let EgressBinding::Pcie { lanes, .. } = egress {
                check(
                    matches!(lanes, 1 | 2 | 4 | 8 | 16),
                    &path,
                    "PCIe needs 1, 2, 4, 8 or 16 lanes.",
                )?;
            }
            if let (
                Some(HardwareProfile::Gpu {
                    peer_bytes_per_second,
                    transfer_fixed_ps,
                    ..
                }),
                HardwareProfile::RawPort {
                    rate_bps, fixed_ps, ..
                },
            ) = (gpu, service)
            {
                check(
                    peer_bytes_per_second.checked_mul(8) == Some(*rate_bps)
                        && transfer_fixed_ps == fixed_ps,
                    &path,
                    "GPU peer egress must match the one-direction rate and fixed cost.",
                )?;
            }
        }
    }
    let mut slots = BTreeSet::new();
    for (at, slot) in config.delays.iter().enumerate() {
        let path = format!("{path}.delays[{at}]");
        check(
            slots.insert(&slot.slot_id),
            &path,
            "The delay slot is repeated.",
        )?;
        let (id, kind) = match &slot.action {
            DelayAction::Stack { profile_id, .. } => (profile_id, 0),
            DelayAction::NicReceive { profile_id } => (profile_id, 1),
            DelayAction::Device { profile_id } => (profile_id, 2),
        };
        check(
            matches!(
                (kind, profile(physics, id, &path)?),
                (0, HardwareProfile::Stack { .. })
                    | (1, HardwareProfile::NicReceive { .. })
                    | (2, HardwareProfile::DeviceDelay { .. })
            ),
            &path,
            "The delay profile kind does not match.",
        )?;
    }
    Ok(())
}

// The typed catalog has only plain f64 fields. Keep every field explicit so a
// shared type change must update this check before it can compile.
fn catalog_numbers_finite(catalog: &PartCatalog) -> bool {
    let PartCatalog { version: _, parts } = catalog;
    parts.values().all(|part| {
        let PartSpec {
            id: _,
            family: _,
            behaviour: _,
            tier: _,
            glyph: _,
            ports: _,
            props,
            capacity,
            latency,
            memory,
            price_item: _,
            failure,
            unlock_world: _,
        } = part;
        let cogore_content::Capacity {
            vcpu,
            ram_gb,
            disk_gb,
            nic_mbps,
            disk_iops,
            disk_mb_s,
            ops_per_second,
        } = capacity;
        let cogore_content::Latency { median, p99 } = latency;
        let cogore_content::Memory {
            base_mb,
            per_request_kb,
            per_connection_kb,
        } = memory;
        let cogore_content::FailureModel {
            mtbf_hours,
            recovery_s,
        } = failure;
        [
            vcpu,
            ram_gb,
            disk_gb,
            nic_mbps,
            disk_iops,
            disk_mb_s,
            ops_per_second,
            median,
            p99,
            base_mb,
            per_request_kb,
            per_connection_kb,
            mtbf_hours,
            recovery_s,
        ]
        .into_iter()
        .all(|value| value.is_finite())
            && props.values().all(|property| match property {
                PropertySpec::Number {
                    default,
                    min,
                    max,
                    integer: _,
                    editable: _,
                    unit: _,
                } => default.is_finite() && min.is_finite() && max.is_finite(),
                PropertySpec::Boolean {
                    default: _,
                    editable: _,
                }
                | PropertySpec::String {
                    default: _,
                    values: _,
                    editable: _,
                }
                | PropertySpec::List {
                    default: _,
                    editable: _,
                } => true,
            })
    })
}

fn validate_catalog(catalog: &PartCatalog, path: &str) -> Result<(), PathError> {
    check(
        catalog_numbers_finite(catalog),
        path,
        "A catalog number must be finite.",
    )?;
    PhysicsVersion::new(&catalog.version).map_err(|e| PathError::at(path, e))?;
    for (id, part) in &catalog.parts {
        ProfileId::new(id).map_err(|e| PathError::at(path, e))?;
        check(id == &part.id, path, "The catalog key and part ID differ.")?;
        let mut ports = BTreeSet::new();
        for port in &part.ports {
            PathId::new(&port.id).map_err(|e| PathError::at(path, e))?;
            check(
                ports.insert(&port.id),
                path,
                "The catalog port ID is repeated.",
            )?;
        }
        let mut defaults = Properties::new();
        part.fill_and_validate(&mut defaults)
            .map_err(|e| PathError::at(format!("{path}.{}", e.path), e.message))?;
    }
    Ok(())
}

/// Inputs are selected by the trusted loader. A player-supplied merged catalog is not authority.
pub(super) fn validate_path_part_map(
    map: &PathPartMap,
    base: &PartCatalog,
    extension: &PartCatalog,
    effective_version: &PhysicsVersion,
    physics: &PhysicsCatalog,
) -> Result<ValidatedPathPartMap, PathError> {
    map.check_bounds()?;
    let bytes = serde_json::to_vec(map).map_err(|e| PathError::at("partMap", e.to_string()))?;
    serde_json::from_slice::<PathPartMap>(&bytes)
        .map_err(|e| PathError::at("partMap", e.to_string()))?;
    validate_catalog(base, "baseCatalog")?;
    validate_catalog(extension, "extensionCatalog")?;
    let physics_hash = physics_catalog_hash(physics)?;
    check(
        map.physics.version.as_str() == physics.version
            && map.physics.sha256.as_str() == physics_hash,
        "partMap.physics",
        "The physics identity does not match.",
    )?;
    for id in extension.parts.keys() {
        check(
            !base.parts.contains_key(id),
            "extensionCatalog",
            "An extension cannot replace a base part.",
        )?;
    }
    let mut parts = base.clone();
    parts.version = effective_version.as_str().into();
    parts.parts.extend(extension.parts.clone());
    let catalog_hash = digest(b"cogore/path/parts/v1\0", &parts)?;
    check(
        map.part_catalog.version == *effective_version
            && map.part_catalog.sha256.as_str() == catalog_hash,
        "partMap.partCatalog",
        "The effective catalog identity does not match.",
    )?;
    let mut unique = BTreeSet::new();
    for (at, mapping) in map.parts.iter().enumerate() {
        let path = format!("partMap.parts[{at}]");
        check(
            unique.insert(&mapping.part_type),
            &path,
            "The part type is repeated.",
        )?;
        let source = match mapping.availability {
            Availability::Shared => base,
            Availability::PathOnly => extension,
        };
        let part = source
            .parts
            .get(mapping.part_type.as_str())
            .ok_or_else(|| {
                PathError::at(
                    &path,
                    "The part does not have the required catalog provenance.",
                )
            })?;
        if let AltitudeSource::Property { key } = &mapping.altitude {
            match part.props.get(key.as_str()) {
                Some(PropertySpec::Number {
                    default,
                    min,
                    max,
                    integer: true,
                    ..
                }) => {
                    strict_altitude(*default, &format!("{path}.altitude.default"))?;
                    strict_altitude(*min, &format!("{path}.altitude.min"))?;
                    strict_altitude(*max, &format!("{path}.altitude.max"))?;
                    check(
                        min <= default && default <= max,
                        &path,
                        "The altitude default is outside its bounds.",
                    )?;
                }
                _ => {
                    return Err(PathError::at(
                        &path,
                        "Altitude needs a declared integer number property.",
                    ));
                }
            }
        }
        match &mapping.configuration {
            ConfigurationSource::Fixed { value } => validate_configuration(
                value,
                mapping,
                part,
                physics,
                &format!("{path}.configuration.value"),
            )?,
            ConfigurationSource::Property { key, cases } => {
                let Some(PropertySpec::String {
                    default, values, ..
                }) = part.props.get(key.as_str())
                else {
                    return Err(PathError::at(
                        &path,
                        "Configuration needs a declared string property.",
                    ));
                };
                let declared: BTreeSet<_> = values.iter().collect();
                let selected: BTreeSet<_> = cases.iter().map(|case| &case.value).collect();
                check(
                    !values.is_empty()
                        && declared.len() == values.len()
                        && declared.contains(default)
                        && selected.len() == cases.len()
                        && selected == declared,
                    &path,
                    "Cases must match every distinct property value and its default.",
                )?;
                for (case_at, case) in cases.iter().enumerate() {
                    validate_configuration(
                        &case.configuration,
                        mapping,
                        part,
                        physics,
                        &format!("{path}.configuration.cases[{case_at}]"),
                    )?;
                }
            }
        }
    }
    Ok(ValidatedPathPartMap {
        map: map.clone(),
        parts,
        physics: physics.clone(),
        map_sha256: digest(b"cogore/path/part-map/v1\0", map)?,
        _catalog_sha256: catalog_hash,
    })
}

#[cfg(test)]
mod finite_catalog_tests {
    use super::*;
    #[test]
    fn exhaustive_numeric_fields_match_the_prior_typed_round_trip() {
        let base = crate::resources::Resources::builtin();
        let mut catalog = base.catalog.clone();
        let key = catalog.parts.keys().next().unwrap().clone();
        let part = catalog.parts.remove(&key).unwrap();
        catalog.parts.clear();
        catalog.parts.insert(key.clone(), part);
        catalog.parts.get_mut(&key).unwrap().props.insert(
            "finite-probe".into(),
            PropertySpec::Number {
                default: 0.0,
                min: 0.0,
                max: 1.0,
                integer: false,
                editable: false,
                unit: None,
            },
        );
        for index in 0..17 {
            for number in [
                f64::NAN,
                f64::INFINITY,
                f64::NEG_INFINITY,
                f64::MAX,
                f64::MIN,
                f64::MIN_POSITIVE,
                -0.0,
                0.125,
                9_007_199_254_740_991.0,
            ] {
                let mut candidate = catalog.clone();
                let part = candidate.parts.get_mut(&key).unwrap();
                let field = match index {
                    0 => &mut part.capacity.vcpu,
                    1 => &mut part.capacity.ram_gb,
                    2 => &mut part.capacity.disk_gb,
                    3 => &mut part.capacity.nic_mbps,
                    4 => &mut part.capacity.disk_iops,
                    5 => &mut part.capacity.disk_mb_s,
                    6 => &mut part.capacity.ops_per_second,
                    7 => &mut part.latency.median,
                    8 => &mut part.latency.p99,
                    9 => &mut part.memory.base_mb,
                    10 => &mut part.memory.per_request_kb,
                    11 => &mut part.memory.per_connection_kb,
                    12 => &mut part.failure.mtbf_hours,
                    13 => &mut part.failure.recovery_s,
                    index => {
                        let PropertySpec::Number {
                            default, min, max, ..
                        } = part.props.get_mut("finite-probe").unwrap()
                        else {
                            panic!("number field");
                        };
                        match index {
                            14 => default,
                            15 => min,
                            16 => max,
                            _ => unreachable!(),
                        }
                    }
                };
                *field = number;
                let before = serde_json::to_value(&candidate).unwrap();
                let old = serde_json::from_value::<PartCatalog>(before.clone()).is_ok();
                assert_eq!(
                    catalog_numbers_finite(&candidate),
                    old,
                    "field {index}, {number}"
                );
                assert_eq!(serde_json::to_value(&candidate).unwrap(), before);
            }
        }
        assert!(catalog_numbers_finite(&base.catalog));
    }
}
