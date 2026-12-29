//! Bounded raw input. Typed validation still owns the closed Path shape.
use super::{PathError, PathSelection, PathSpec, number_token::canonical_json_integer};
use serde::de::{self, DeserializeOwned, DeserializeSeed, MapAccess, SeqAccess, Visitor};
use std::{collections::BTreeSet, fmt};

pub const MAX_PATH_INPUT_BYTES: usize = 2 * 1024 * 1024;
pub const MAX_PATH_JSON_DEPTH: usize = 32;
pub const MAX_PATH_OBJECT_FIELDS: usize = 32;
pub const MAX_PATH_ARRAY_ITEMS: usize = 1024;

struct Scan {
    depth: usize,
    array_limit: usize,
}

impl<'de> DeserializeSeed<'de> for Scan {
    type Value = ();

    fn deserialize<D: de::Deserializer<'de>>(self, deserializer: D) -> Result<(), D::Error> {
        deserializer.deserialize_any(self)
    }
}

impl<'de> Visitor<'de> for Scan {
    type Value = ();

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("bounded JSON with unique object fields")
    }

    fn visit_bool<E: de::Error>(self, _: bool) -> Result<(), E> {
        Ok(())
    }
    fn visit_i64<E: de::Error>(self, _: i64) -> Result<(), E> {
        Ok(())
    }
    fn visit_u64<E: de::Error>(self, _: u64) -> Result<(), E> {
        Ok(())
    }
    fn visit_f64<E: de::Error>(self, _: f64) -> Result<(), E> {
        Ok(())
    }
    fn visit_str<E: de::Error>(self, _: &str) -> Result<(), E> {
        Ok(())
    }
    fn visit_none<E: de::Error>(self) -> Result<(), E> {
        Ok(())
    }
    fn visit_unit<E: de::Error>(self) -> Result<(), E> {
        Ok(())
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut values: A) -> Result<(), A::Error> {
        if self.depth >= MAX_PATH_JSON_DEPTH {
            return Err(de::Error::custom("JSON nesting exceeds its bound."));
        }
        let mut count = 0;
        while values
            .next_element_seed(Scan {
                depth: self.depth + 1,
                array_limit: self.array_limit,
            })?
            .is_some()
        {
            count += 1;
            if count > self.array_limit {
                return Err(de::Error::custom("JSON array items exceed their bound."));
            }
        }
        Ok(())
    }

    fn visit_map<A: MapAccess<'de>>(self, mut values: A) -> Result<(), A::Error> {
        if self.depth >= MAX_PATH_JSON_DEPTH {
            return Err(de::Error::custom("JSON nesting exceeds its bound."));
        }
        let mut keys = BTreeSet::new();
        while let Some(key) = values.next_key::<String>()? {
            if keys.len() == MAX_PATH_OBJECT_FIELDS {
                return Err(de::Error::custom("JSON object fields exceed their bound."));
            }
            if !keys.insert(key) {
                return Err(de::Error::custom("JSON object field is repeated."));
            }
            values.next_value_seed(Scan {
                depth: self.depth + 1,
                array_limit: self.array_limit,
            })?;
        }
        Ok(())
    }
}

fn normalize_numbers(input: &[u8]) -> Result<Vec<u8>, PathError> {
    let mut output = Vec::with_capacity(input.len());
    let mut at = 0;
    while at < input.len() {
        let start = at;
        match input[at] {
            b'"' => {
                at += 1;
                while at < input.len() {
                    let byte = input[at];
                    at += 1;
                    if byte == b'"' {
                        break;
                    }
                    if byte == b'\\' && at < input.len() {
                        at += 1;
                    }
                }
                output.extend_from_slice(&input[start..at]);
            }
            b'-' | b'0'..=b'9' => {
                while at < input.len()
                    && matches!(input[at], b'0'..=b'9' | b'-' | b'+' | b'.' | b'e' | b'E')
                {
                    at += 1;
                }
                let token = std::str::from_utf8(&input[start..at])
                    .map_err(|_| PathError::at("path", "Invalid numeric token."))?;
                let canonical = canonical_json_integer(token)
                    .map_err(|message| PathError::at("path", message))?;
                output.extend_from_slice(canonical.as_bytes());
            }
            byte => {
                output.push(byte);
                at += 1;
            }
        }
        // The greatest expansion is four bytes (1e15) to sixteen digits.
        if output.len() > MAX_PATH_INPUT_BYTES * 4 {
            return Err(PathError::at("path", "Normalized JSON exceeds its bound."));
        }
    }
    Ok(output)
}

/// Decode a bounded lazy Path record whose numeric fields are all integers.
/// The target type must enforce its closed shape and field bounds. Do not use
/// this reader for BoardSnapshot or any record with fractional numeric fields.
#[doc(hidden)]
pub fn decode_path_integer_json<T: DeserializeOwned>(input: &[u8]) -> Result<T, PathError> {
    decode_lab_integer_json(input, MAX_PATH_ARRAY_ITEMS)
}

/// Shared raw guard. Each closed lab type keeps its own smaller field bounds.
pub(crate) fn decode_lab_integer_json<T: DeserializeOwned>(
    input: &[u8],
    array_limit: usize,
) -> Result<T, PathError> {
    if input.len() > MAX_PATH_INPUT_BYTES {
        return Err(PathError::at("path", "JSON input exceeds 2 MiB."));
    }
    let normalized = normalize_numbers(input)?;
    let error = |e: serde_json::Error| PathError::at("path", e.to_string());
    let mut decoder = serde_json::Deserializer::from_slice(&normalized);
    Scan {
        depth: 0,
        array_limit,
    }
    .deserialize(&mut decoder)
    .map_err(error)?;
    decoder.end().map_err(error)?;
    // Only exact numeric spellings changed. Strings, field/array order and
    // negative zero remain intact until the existing typed field checks.
    serde_json::from_slice(&normalized).map_err(error)
}

impl PathSpec {
    /// Decode raw input before duplicate fields can be lost in a generic object.
    /// This checks the wire shape, not graph semantics or supported execution.
    pub fn parse_json(input: &[u8]) -> Result<Self, PathError> {
        decode_path_integer_json(input)
    }
}

impl PathSelection {
    /// Decode a bounded raw selection; the trusted spec still owns edit policy.
    pub fn parse_json(input: &[u8]) -> Result<Self, PathError> {
        decode_path_integer_json(input)
    }
}
