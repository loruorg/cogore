//! One typed reader for the scalar unions in ordinary simulation inputs.
use crate::{Auto, AutoOrNumber, Par, ParBound, PropertyValue};
use serde::{
    Deserialize, Deserializer,
    de::{self, EnumAccess, MapAccess, SeqAccess, VariantAccess, Visitor},
};
use std::fmt;

// Keep a single JSON reader. Each public type checks its own domain below.
enum Scalar {
    Bool(bool),
    Number(f64),
    Text(String),
    TextList(Vec<String>),
    UnitTag(String),
}
impl<'de> Deserialize<'de> for Scalar {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct ScalarVisitor;
        impl<'de> Visitor<'de> for ScalarVisitor {
            type Value = Scalar;
            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("a typed scalar value")
            }
            fn visit_bool<E: de::Error>(self, value: bool) -> Result<Scalar, E> {
                Ok(Scalar::Bool(value))
            }
            fn visit_i64<E: de::Error>(self, value: i64) -> Result<Scalar, E> {
                Ok(Scalar::Number(value as f64))
            }
            fn visit_u64<E: de::Error>(self, value: u64) -> Result<Scalar, E> {
                Ok(Scalar::Number(value as f64))
            }
            fn visit_f64<E: de::Error>(self, value: f64) -> Result<Scalar, E> {
                Ok(Scalar::Number(value))
            }
            fn visit_str<E: de::Error>(self, value: &str) -> Result<Scalar, E> {
                Ok(Scalar::Text(value.into()))
            }
            fn visit_string<E: de::Error>(self, value: String) -> Result<Scalar, E> {
                Ok(Scalar::Text(value))
            }
            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Scalar, A::Error> {
                let mut values = Vec::new();
                while let Some(value) = seq.next_element::<String>()? {
                    values.push(value);
                }
                Ok(Scalar::TextList(values))
            }
            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Scalar, A::Error> {
                let key = map
                    .next_key::<String>()?
                    .ok_or_else(|| de::Error::custom("A unit tag is missing."))?;
                map.next_value::<()>()?;
                if map.next_key::<de::IgnoredAny>()?.is_some() {
                    return Err(de::Error::custom("A unit tag has extra fields."));
                }
                Ok(Scalar::UnitTag(key))
            }
            fn visit_enum<A: EnumAccess<'de>>(self, value: A) -> Result<Scalar, A::Error> {
                let (name, value) = value.variant::<String>()?;
                value.unit_variant()?;
                Ok(Scalar::UnitTag(name))
            }
        }
        deserializer.deserialize_any(ScalarVisitor)
    }
}
impl<'de> Deserialize<'de> for PropertyValue {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        match Scalar::deserialize(deserializer)? {
            Scalar::Bool(value) => Ok(Self::Bool(value)),
            Scalar::Number(value) => Ok(Self::Number(value)),
            Scalar::Text(value) => Ok(Self::Text(value)),
            Scalar::TextList(value) => Ok(Self::TextList(value)),
            Scalar::UnitTag(_) => Err(de::Error::custom(
                "A property needs a scalar or string list.",
            )),
        }
    }
}
macro_rules! number_or_unit {
    ($name:ident, $unit:ident, $variant:ident, $wire:literal) => {
        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                match Scalar::deserialize(deserializer)? {
                    Scalar::Number(value) => Ok(Self::Number(value)),
                    Scalar::Text(value) | Scalar::UnitTag(value) if value == $wire => {
                        Ok(Self::$variant($unit::$unit))
                    }
                    _ => Err(de::Error::custom(concat!(
                        "Expected a number or ",
                        $wire,
                        "."
                    ))),
                }
            }
        }
    };
}
number_or_unit!(AutoOrNumber, Auto, Auto, "auto");
number_or_unit!(ParBound, Par, Par, "par");
