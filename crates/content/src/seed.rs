//! Decimal strings keep all 64 seed bits in JavaScript.
use serde::{Deserialize, Deserializer, Serializer};

pub fn schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
    schemars::json_schema!({ "type": "string", "format": "uint64-decimal", "pattern": "^(0|[1-9][0-9]{0,19})$", "maxLength": 20 })
}

pub fn serialize<S: Serializer>(seed: &u64, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.serialize_str(&seed.to_string())
}

pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<u64, D::Error> {
    let value = String::deserialize(deserializer)?;
    if value.is_empty()
        || (value.len() > 1 && value.starts_with('0'))
        || !value.bytes().all(|c| c.is_ascii_digit())
    {
        return Err(serde::de::Error::custom(
            "seed must be a canonical unsigned decimal string",
        ));
    }
    value.parse().map_err(serde::de::Error::custom)
}
