//! C-13 wire types. These declarations do not select a physical simulation law.
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

macro_rules! wire_enum {
    ($name:ident { $($variant:ident => $wire:literal,)+ }) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash,
            Serialize, Deserialize, JsonSchema, TS)]
        pub enum $name {
            $(#[serde(rename = $wire)] $variant,)+
        }
        impl $name {
            pub const ALL: &'static [Self] = &[$(Self::$variant,)+];
            pub const fn as_str(self) -> &'static str {
                match self { $(Self::$variant => $wire,)+ }
            }
            pub fn from_wire(value: &str) -> Option<Self> {
                match value { $($wire => Some(Self::$variant),)+ _ => None }
            }
        }
    };
}

wire_enum! {
    Medium {
        Dac => "dac", Smf => "smf", Mmf => "mmf",
        Hcf => "hcf", Air => "air", Vacuum => "vacuum",
    }
}
wire_enum! {
    RegionId {
        EuCentral => "eu-central", EuWest => "eu-west",
        UsEast => "us-east", UsWest => "us-west",
        ApNortheast => "ap-northeast", ApSoutheast => "ap-southeast",
        SaEast => "sa-east", AuEast => "au-east",
    }
}
wire_enum! {
    GeoMode { Distance => "distance", Buckets => "buckets", }
}

// Core inputs need only the three closed scalar enums above. Do not make the
// profile decoder or catalog data reachable from a core-only build.
#[cfg(feature = "lab-codec")]
mod full {
    use super::Medium;
    use crate::Ps;
    use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
    use serde::{Deserialize, Deserializer, Serialize, de};
    use std::{borrow::Cow, collections::BTreeSet, fmt, marker::PhantomData};
    use ts_rs::TS;

    const MAX_RATE: u64 = 1_000_000_000_000_000;
    const MAX_SAFE_INTEGER: u64 = 9_007_199_254_740_991;
    const MAX_CAPACITY: u64 = 1_099_511_627_776;
    const MAX_FIXED_PS: u64 = 3_600_000_000_000_000;

    #[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
    #[error("{path}: {message}")]
    pub struct PhysicsError {
        pub path: String,
        pub message: String,
    }

    fn check(condition: bool, path: &str, message: &str) -> Result<(), PhysicsError> {
        if condition {
            Ok(())
        } else {
            Err(PhysicsError {
                path: path.into(),
                message: message.into(),
            })
        }
    }

    fn version_schema(_: &mut SchemaGenerator) -> Schema {
        json_schema!({"type":"string","minLength":1,"maxLength":64,
            "pattern":"^[A-Za-z0-9][A-Za-z0-9._-]*$(?![\\s\\S])"})
    }
    fn catalog_id_schema(_: &mut SchemaGenerator) -> Schema {
        json_schema!({"type":"string","minLength":1,"maxLength":80,
            "pattern":"^[a-z0-9][a-z0-9._-]*$(?![\\s\\S])"})
    }
    fn fixed_ps_schema(_: &mut SchemaGenerator) -> Schema {
        json_schema!({"type":"string","minLength":1,"maxLength":16,
            "pattern":"^(?:0|[1-9][0-9]{0,14}|[12][0-9]{15}|3[0-5][0-9]{14}|3600000000000000)$(?![\\s\\S])"})
    }
    fn group_index_ppm(medium: Medium) -> u32 {
        match medium {
            Medium::Vacuum => 1_000_000,
            Medium::Air => 1_000_300,
            Medium::Hcf => 1_003_000,
            Medium::Smf => 1_468_200,
            Medium::Mmf => 1_480_000,
            Medium::Dac => 1_500_000,
        }
    }
    fn valid_id(value: &str, max: usize, uppercase: bool) -> bool {
        let letter = |b: u8| b.is_ascii_lowercase() || (uppercase && b.is_ascii_uppercase());
        !value.is_empty()
            && value.len() <= max
            && value
                .bytes()
                .next()
                .is_some_and(|b| letter(b) || b.is_ascii_digit())
            && value
                .bytes()
                .all(|b| letter(b) || b.is_ascii_digit() || b"._-".contains(&b))
    }

    // JSON Schema integers are numeric values, not a lexical number spelling.
    // Keep that same rule without accepting strings, unsafe values or -0.
    fn uint<'de, D, T>(deserializer: D) -> Result<T, D::Error>
    where
        D: Deserializer<'de>,
        T: TryFrom<u64>,
    {
        struct UInt;
        impl de::Visitor<'_> for UInt {
            type Value = u64;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a nonnegative safe integer Number, excluding negative zero")
            }
            fn visit_u64<E: de::Error>(self, value: u64) -> Result<u64, E> {
                if value <= MAX_SAFE_INTEGER {
                    Ok(value)
                } else {
                    Err(E::custom("The integer exceeds the safe Number bound."))
                }
            }
            fn visit_f64<E: de::Error>(self, value: f64) -> Result<u64, E> {
                if value.is_finite()
                    && !value.is_sign_negative()
                    && value.fract() == 0.0
                    && value <= MAX_SAFE_INTEGER as f64
                {
                    Ok(value as u64)
                } else {
                    Err(E::custom(
                        "Use a nonnegative safe integer Number, excluding negative zero.",
                    ))
                }
            }
        }
        let value = deserializer.deserialize_any(UInt)?;
        T::try_from(value).map_err(|_| de::Error::custom("The integer exceeds this field's bound."))
    }

    // Cap these vectors while parsing. Ignore only the first excess value to
    // detect the bound; do not allocate a profile from that excess value.
    fn limited<'de, D, T, const MAX: usize>(deserializer: D) -> Result<Vec<T>, D::Error>
    where
        D: Deserializer<'de>,
        T: Deserialize<'de>,
    {
        struct Items<T, const MAX: usize>(PhantomData<T>);
        impl<'de, T: Deserialize<'de>, const MAX: usize> de::Visitor<'de> for Items<T, MAX> {
            type Value = Vec<T>;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, "an array with at most {MAX} entries")
            }
            fn visit_seq<A: de::SeqAccess<'de>>(self, mut seq: A) -> Result<Vec<T>, A::Error> {
                let mut values = Vec::with_capacity(seq.size_hint().unwrap_or(0).min(MAX));
                while values.len() < MAX {
                    let Some(value) = seq.next_element()? else {
                        return Ok(values);
                    };
                    values.push(value);
                }
                if seq.next_element::<de::IgnoredAny>()?.is_some() {
                    return Err(de::Error::custom(
                        "The physics array exceeds its entry limit.",
                    ));
                }
                Ok(values)
            }
        }
        deserializer.deserialize_seq(Items::<T, MAX>(PhantomData))
    }
    fn media<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<MediumConstant>, D::Error> {
        limited::<D, MediumConstant, 6>(d)
    }
    fn profiles<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<HardwareProfile>, D::Error> {
        limited::<D, HardwareProfile, 512>(d)
    }
    fn precisions<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<PrecisionRate>, D::Error> {
        limited::<D, PrecisionRate, 5>(d)
    }

    #[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
    #[serde(rename_all = "camelCase", deny_unknown_fields)]
    pub struct PhysicsCatalog {
        #[schemars(range(min = 1, max = 1))]
        #[schemars(extend("x-rejectNegativeZero" = true))]
        #[serde(deserialize_with = "uint")]
        pub schema: u8,
        #[schemars(schema_with = "version_schema")]
        pub version: String,
        #[schemars(range(min = 299_792_458, max = 299_792_458))]
        #[schemars(extend("x-rejectNegativeZero" = true))]
        #[serde(deserialize_with = "uint")]
        pub light_speed_mps: u32,
        #[schemars(range(min = 6_371_000, max = 6_371_000))]
        #[schemars(extend("x-rejectNegativeZero" = true))]
        #[serde(deserialize_with = "uint")]
        pub sphere_radius_m: u32,
        #[schemars(range(min = 1_300_000, max = 1_300_000))]
        #[schemars(extend("x-rejectNegativeZero" = true))]
        #[serde(deserialize_with = "uint")]
        pub default_region_route_factor_ppm: u32,
        #[serde(deserialize_with = "media")]
        #[schemars(length(min = 6, max = 6), extend("uniqueItems" = true, "x-uniqueBy" = "medium"))]
        pub media: Vec<MediumConstant>,
        pub ethernet: EthernetConstants,
        pub placement_lengths_um: PlacementLengths,
        #[serde(deserialize_with = "profiles")]
        #[schemars(length(max = 512), extend("x-uniqueBy" = "id"))]
        pub profiles: Vec<HardwareProfile>,
    }

    #[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
    #[serde(rename_all = "camelCase", deny_unknown_fields)]
    pub struct MediumConstant {
        pub medium: Medium,
        #[serde(deserialize_with = "uint")]
        pub group_index_ppm: u32,
    }
    impl JsonSchema for MediumConstant {
        fn schema_name() -> Cow<'static, str> {
            "MediumConstant".into()
        }
        fn json_schema(_: &mut SchemaGenerator) -> Schema {
            let rows: Vec<_> = Medium::ALL
                .iter()
                .map(|medium| {
                    serde_json::json!({
                        "type":"object", "additionalProperties":false,
                        "required":["medium","groupIndexPpm"],
                        "properties":{
                            "medium":{"type":"string","const":medium.as_str()},
                            "groupIndexPpm":{"type":"integer","const":group_index_ppm(*medium),
                                "x-rejectNegativeZero":true}
                        }
                    })
                })
                .collect();
            json_schema!({"oneOf":rows})
        }
    }
    #[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
    #[serde(rename_all = "camelCase", deny_unknown_fields)]
    pub struct EthernetConstants {
        #[schemars(range(min = 8, max = 8))]
        #[schemars(extend("x-rejectNegativeZero" = true))]
        #[serde(deserialize_with = "uint")]
        pub preamble_sfd_bytes: u8,
        #[schemars(range(min = 12, max = 12))]
        #[schemars(extend("x-rejectNegativeZero" = true))]
        #[serde(deserialize_with = "uint")]
        pub inter_frame_gap_bytes: u8,
        #[schemars(range(min = 14, max = 14))]
        #[schemars(extend("x-rejectNegativeZero" = true))]
        #[serde(deserialize_with = "uint")]
        pub mac_header_bytes: u8,
        #[schemars(range(min = 4, max = 4))]
        #[schemars(extend("x-rejectNegativeZero" = true))]
        #[serde(deserialize_with = "uint")]
        pub fcs_bytes: u8,
        #[schemars(range(min = 64, max = 64))]
        #[schemars(extend("x-rejectNegativeZero" = true))]
        #[serde(deserialize_with = "uint")]
        pub minimum_frame_bytes: u8,
        #[schemars(range(min = 1500, max = 1500))]
        #[schemars(extend("x-rejectNegativeZero" = true))]
        #[serde(deserialize_with = "uint")]
        pub default_mtu_payload_bytes: u16,
    }
    #[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
    #[serde(rename_all = "camelCase", deny_unknown_fields)]
    pub struct PlacementLengths {
        #[schemars(range(min = 2_000_000, max = 2_000_000))]
        #[schemars(extend("x-rejectNegativeZero" = true))]
        #[serde(deserialize_with = "uint")]
        pub rack: u32,
        #[schemars(range(min = 30_000_000, max = 30_000_000))]
        #[schemars(extend("x-rejectNegativeZero" = true))]
        #[serde(deserialize_with = "uint")]
        pub row: u32,
        #[schemars(range(min = 100_000_000, max = 100_000_000))]
        #[schemars(extend("x-rejectNegativeZero" = true))]
        #[serde(deserialize_with = "uint")]
        pub hall: u32,
        #[schemars(range(min = 2_000_000_000, max = 2_000_000_000))]
        #[schemars(extend("x-rejectNegativeZero" = true))]
        #[serde(deserialize_with = "uint")]
        pub campus: u32,
    }

    wire_enum! { StackMode { Kernel => "kernel", Bypass => "bypass", Rdma => "rdma", } }
    wire_enum! { PcieGeneration { Gen3 => "gen3", Gen4 => "gen4", Gen5 => "gen5", Gen6 => "gen6", } }
    wire_enum! { Precision { Fp32 => "fp32", Fp16 => "fp16", Bf16 => "bf16", Int8 => "int8", Int4 => "int4", } }

    #[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
    #[serde(
        tag = "kind",
        rename_all = "camelCase",
        rename_all_fields = "camelCase",
        deny_unknown_fields
    )]
    pub enum EthernetForward {
        Source {},
        StoreAndForward {},
        CutThrough {
            #[schemars(range(min = 14, max = 64))]
            #[schemars(extend("x-rejectNegativeZero" = true))]
            #[serde(deserialize_with = "uint")]
            header_read_bytes: u8,
        },
    }

    #[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
    #[serde(rename_all = "camelCase", deny_unknown_fields)]
    pub struct PrecisionRate {
        pub precision: Precision,
        #[ts(type = "number")]
        #[schemars(range(min = 1, max = 9_007_199_254_740_991_u64))]
        #[schemars(extend("x-rejectNegativeZero" = true))]
        #[serde(deserialize_with = "uint")]
        pub operations_per_second: u64,
    }

    #[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
    #[serde(
        tag = "kind",
        rename_all = "camelCase",
        rename_all_fields = "camelCase",
        deny_unknown_fields
    )]
    pub enum HardwareProfile {
        EthernetPort {
            #[schemars(schema_with = "catalog_id_schema")]
            id: String,
            #[ts(type = "number")]
            #[schemars(range(min = 1, max = 1_000_000_000_000_000_u64))]
            #[schemars(extend("x-rejectNegativeZero" = true))]
            #[serde(deserialize_with = "uint")]
            rate_bps: u64,
            #[schemars(schema_with = "fixed_ps_schema")]
            fixed_ps: Ps,
            forward: EthernetForward,
        },
        RawPort {
            #[schemars(schema_with = "catalog_id_schema")]
            id: String,
            #[ts(type = "number")]
            #[schemars(range(min = 1, max = 1_000_000_000_000_000_u64))]
            #[schemars(extend("x-rejectNegativeZero" = true))]
            #[serde(deserialize_with = "uint")]
            rate_bps: u64,
            #[schemars(schema_with = "fixed_ps_schema")]
            fixed_ps: Ps,
        },
        NicReceive {
            #[schemars(schema_with = "catalog_id_schema")]
            id: String,
            #[schemars(schema_with = "fixed_ps_schema")]
            fixed_ps: Ps,
        },
        Stack {
            #[schemars(schema_with = "catalog_id_schema")]
            id: String,
            mode: StackMode,
            #[schemars(schema_with = "fixed_ps_schema")]
            send_ps: Ps,
            #[schemars(schema_with = "fixed_ps_schema")]
            receive_ps: Ps,
        },
        #[schemars(extend("x-fieldLte" = ["codingDataBits", "codingWireBits"]))]
        Pcie {
            #[schemars(schema_with = "catalog_id_schema")]
            id: String,
            generation: PcieGeneration,
            #[ts(type = "number")]
            #[schemars(range(min = 1, max = 1_000_000_000_000_000_u64))]
            #[schemars(extend("x-rejectNegativeZero" = true))]
            #[serde(deserialize_with = "uint")]
            lane_rate_bps: u64,
            #[schemars(range(min = 1, max = 1024))]
            #[schemars(extend("x-rejectNegativeZero" = true))]
            #[serde(deserialize_with = "uint")]
            coding_data_bits: u16,
            #[schemars(range(min = 1, max = 1024))]
            #[schemars(extend("x-rejectNegativeZero" = true))]
            #[serde(deserialize_with = "uint")]
            coding_wire_bits: u16,
            #[schemars(schema_with = "fixed_ps_schema")]
            fixed_ps: Ps,
        },
        DeviceDelay {
            #[schemars(schema_with = "catalog_id_schema")]
            id: String,
            #[schemars(schema_with = "fixed_ps_schema")]
            fixed_ps: Ps,
        },
        #[schemars(extend("x-fieldLte" = ["peerBytesPerSecond", "peerTotalBytesPerSecond"]))]
        Gpu {
            #[schemars(schema_with = "catalog_id_schema")]
            id: String,
            #[ts(type = "number")]
            #[schemars(range(min = 1, max = 1_099_511_627_776_u64))]
            #[schemars(extend("x-rejectNegativeZero" = true))]
            #[serde(deserialize_with = "uint")]
            hbm_capacity_bytes: u64,
            #[ts(type = "number")]
            #[schemars(range(min = 1, max = 1_000_000_000_000_000_u64))]
            #[schemars(extend("x-rejectNegativeZero" = true))]
            #[serde(deserialize_with = "uint")]
            hbm_bytes_per_second: u64,
            #[ts(type = "number")]
            #[schemars(range(min = 1, max = 1_000_000_000_000_000_u64))]
            #[schemars(extend("x-rejectNegativeZero" = true))]
            #[serde(deserialize_with = "uint")]
            peer_bytes_per_second: u64,
            #[ts(type = "number")]
            #[schemars(range(min = 1, max = 1_000_000_000_000_000_u64))]
            #[schemars(extend("x-rejectNegativeZero" = true))]
            #[serde(deserialize_with = "uint")]
            peer_total_bytes_per_second: u64,
            #[schemars(schema_with = "fixed_ps_schema")]
            transfer_fixed_ps: Ps,
            #[serde(deserialize_with = "precisions")]
            #[schemars(length(min = 1, max = 5), extend("x-uniqueBy" = "precision"))]
            precisions: Vec<PrecisionRate>,
        },
    }

    impl HardwareProfile {
        pub fn id(&self) -> &str {
            match self {
                Self::EthernetPort { id, .. }
                | Self::RawPort { id, .. }
                | Self::NicReceive { id, .. }
                | Self::Stack { id, .. }
                | Self::Pcie { id, .. }
                | Self::DeviceDelay { id, .. }
                | Self::Gpu { id, .. } => id,
            }
        }

        fn validate_at(&self, path: &str) -> Result<(), PhysicsError> {
            let field = |name: &str| format!("{path}.{name}");
            let rate = |name, value| {
                check(
                    (1..=MAX_RATE).contains(&value),
                    &field(name),
                    "Use a rate from 1 to 1000000000000000.",
                )
            };
            let ps = |name, value: Ps| {
                check(
                    value.get() <= MAX_FIXED_PS,
                    &field(name),
                    "The fixed time must not exceed one hour.",
                )
            };
            check(
                valid_id(self.id(), 80, false),
                &field("id"),
                "Use a catalog ID of 1 to 80 lowercase ASCII characters.",
            )?;
            match self {
                Self::EthernetPort {
                    rate_bps,
                    fixed_ps,
                    forward,
                    ..
                } => {
                    rate("rateBps", *rate_bps)?;
                    ps("fixedPs", *fixed_ps)?;
                    if let EthernetForward::CutThrough { header_read_bytes } = forward {
                        check(
                            (14..=64).contains(header_read_bytes),
                            &field("forward.headerReadBytes"),
                            "Use 14 to 64 header bytes.",
                        )?;
                    }
                }
                Self::RawPort {
                    rate_bps, fixed_ps, ..
                } => {
                    rate("rateBps", *rate_bps)?;
                    ps("fixedPs", *fixed_ps)?;
                }
                Self::NicReceive { fixed_ps, .. } | Self::DeviceDelay { fixed_ps, .. } => {
                    ps("fixedPs", *fixed_ps)?
                }
                Self::Stack {
                    send_ps,
                    receive_ps,
                    ..
                } => {
                    ps("sendPs", *send_ps)?;
                    ps("receivePs", *receive_ps)?;
                }
                Self::Pcie {
                    lane_rate_bps,
                    coding_data_bits,
                    coding_wire_bits,
                    fixed_ps,
                    ..
                } => {
                    rate("laneRateBps", *lane_rate_bps)?;
                    ps("fixedPs", *fixed_ps)?;
                    check(
                        (1..=1024).contains(coding_data_bits)
                            && (1..=1024).contains(coding_wire_bits)
                            && coding_data_bits <= coding_wire_bits,
                        &field("codingDataBits"),
                        "Use coding counts from 1 to 1024 with data bits no greater than wire bits.",
                    )?;
                }
                Self::Gpu {
                    hbm_capacity_bytes,
                    hbm_bytes_per_second,
                    peer_bytes_per_second,
                    peer_total_bytes_per_second,
                    transfer_fixed_ps,
                    precisions,
                    ..
                } => {
                    check(
                        (1..=MAX_CAPACITY).contains(hbm_capacity_bytes),
                        &field("hbmCapacityBytes"),
                        "GPU capacity is outside the declared bound.",
                    )?;
                    rate("hbmBytesPerSecond", *hbm_bytes_per_second)?;
                    rate("peerBytesPerSecond", *peer_bytes_per_second)?;
                    rate("peerTotalBytesPerSecond", *peer_total_bytes_per_second)?;
                    check(
                        peer_total_bytes_per_second >= peer_bytes_per_second,
                        &field("peerTotalBytesPerSecond"),
                        "Total peer rate must be at least the one-direction rate.",
                    )?;
                    ps("transferFixedPs", *transfer_fixed_ps)?;
                    check(
                        (1..=5).contains(&precisions.len()),
                        &field("precisions"),
                        "Use one to five precision rows.",
                    )?;
                    let mut seen = BTreeSet::new();
                    for row in precisions {
                        check(
                            seen.insert(row.precision),
                            &field("precisions"),
                            "Precision rows must be unique.",
                        )?;
                        check(
                            (1..=MAX_SAFE_INTEGER).contains(&row.operations_per_second),
                            &field("precisions.operationsPerSecond"),
                            "Operations per second must be a positive safe integer.",
                        )?;
                    }
                }
            }
            Ok(())
        }
    }

    impl PhysicsCatalog {
        /// Parse closed JSON, then check all cross-field and catalog bounds.
        pub fn parse_json(input: &str) -> Result<Self, PhysicsError> {
            let value: Self = serde_json::from_str(input).map_err(|error| PhysicsError {
                path: "physics".into(),
                message: error.to_string(),
            })?;
            value.validate()?;
            Ok(value)
        }

        /// Structural catalog validation. It does not enable a runtime law.
        pub fn validate(&self) -> Result<(), PhysicsError> {
            check(self.schema == 1, "schema", "Unsupported physics schema.")?;
            check(
                valid_id(&self.version, 64, true),
                "version",
                "Use a physics version of 1 to 64 ASCII characters.",
            )?;
            check(
                self.light_speed_mps == 299_792_458,
                "lightSpeedMps",
                "The light speed constant does not match this schema.",
            )?;
            check(
                self.sphere_radius_m == 6_371_000,
                "sphereRadiusM",
                "The sphere radius does not match this schema.",
            )?;
            check(
                self.default_region_route_factor_ppm == 1_300_000,
                "defaultRegionRouteFactorPpm",
                "The region route factor does not match this schema.",
            )?;
            check(
                self.media.len() == 6,
                "media",
                "Use exactly one row for each medium.",
            )?;
            let mut seen = BTreeSet::new();
            for row in &self.media {
                check(
                    seen.insert(row.medium),
                    "media",
                    "Medium rows must be unique.",
                )?;
                let expected = group_index_ppm(row.medium);
                check(
                    row.group_index_ppm == expected,
                    "media.groupIndexPpm",
                    "The medium index does not match this schema.",
                )?;
            }
            check(
                self.ethernet
                    == (EthernetConstants {
                        preamble_sfd_bytes: 8,
                        inter_frame_gap_bytes: 12,
                        mac_header_bytes: 14,
                        fcs_bytes: 4,
                        minimum_frame_bytes: 64,
                        default_mtu_payload_bytes: 1500,
                    }),
                "ethernet",
                "Ethernet constants do not match this schema.",
            )?;
            check(
                self.placement_lengths_um
                    == (PlacementLengths {
                        rack: 2_000_000,
                        row: 30_000_000,
                        hall: 100_000_000,
                        campus: 2_000_000_000,
                    }),
                "placementLengthsUm",
                "Placement lengths do not match this schema.",
            )?;
            check(
                self.profiles.len() <= 512,
                "profiles",
                "Use at most 512 hardware profiles.",
            )?;
            let mut ids = BTreeSet::new();
            for (index, profile) in self.profiles.iter().enumerate() {
                let path = format!("profiles[{index}]");
                check(
                    ids.insert(profile.id()),
                    &path,
                    "Hardware profile IDs must be unique.",
                )?;
                profile.validate_at(&path)?;
            }
            Ok(())
        }
    }
}

#[cfg(feature = "lab-codec")]
pub use full::*;
