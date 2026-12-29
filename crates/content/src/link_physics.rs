//! Additive physical fields. Their absence must keep the prior wire bytes.
use crate::{Properties, PropertyValue, RegionId, ValidationError};
use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::{Deserialize, Deserializer, de};

/// An omitted field is optional; an explicit null is not a value.
pub fn present<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    T::deserialize(deserializer).map(Some)
}

pub fn length_m(value: f64) -> Result<f64, ValidationError> {
    if !value.is_finite()
        || !(0.0..=1_000_000_000.0).contains(&value)
        || value != (value * 1_000_000.0 + 0.5).floor() / 1_000_000.0
    {
        return Err(ValidationError::at(
            "connection.lengthM",
            "Length needs 0 to 1000000000 meters at micrometer resolution",
        ));
    }
    Ok(if value == 0.0 { 0.0 } else { value })
}

pub fn deserialize_length<'de, D: Deserializer<'de>>(d: D) -> Result<Option<f64>, D::Error> {
    length_m(f64::deserialize(d)?)
        .map(Some)
        .map_err(de::Error::custom)
}

pub fn length_schema(_: &mut SchemaGenerator) -> Schema {
    json_schema!({"type":"number", "minimum":0, "maximum":1_000_000_000,
        "multipleOf":0.000001, "format":"micrometer-length"})
}

pub fn validate_region(props: &Properties) -> Result<(), ValidationError> {
    match props.get("region") {
        None => Ok(()),
        Some(PropertyValue::Text(value)) if RegionId::from_wire(value).is_some() => Ok(()),
        _ => Err(ValidationError::at("props.region", "Unknown region")),
    }
}

pub fn deserialize_properties<'de, D: Deserializer<'de>>(d: D) -> Result<Properties, D::Error> {
    let props = Properties::deserialize(d)?;
    validate_region(&props).map_err(de::Error::custom)?;
    Ok(props)
}

pub fn properties_schema(generator: &mut SchemaGenerator) -> Schema {
    let mut schema = Properties::json_schema(generator);
    schema.insert(
        "properties".into(),
        serde_json::json!({
            "region": generator.subschema_for::<RegionId>()
        }),
    );
    schema
}

fn coordinate<'de, D: Deserializer<'de>>(d: D, limit: f64) -> Result<f64, D::Error> {
    let value = f64::deserialize(d)?;
    if value.is_finite() && (-limit..=limit).contains(&value) {
        Ok(value)
    } else {
        Err(de::Error::custom("Coordinate is outside its bounds"))
    }
}
pub fn latitude<'de, D: Deserializer<'de>>(d: D) -> Result<f64, D::Error> {
    coordinate(d, 90.0)
}
pub fn longitude<'de, D: Deserializer<'de>>(d: D) -> Result<f64, D::Error> {
    coordinate(d, 180.0)
}
