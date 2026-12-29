//! Reject repeated wire keys before BoardSnapshot maps can discard a value.
use cogore_content::BoardSnapshot;
use serde::{
    Deserialize, Deserializer,
    de::{MapAccess, SeqAccess, Visitor},
};
use std::{collections::BTreeSet, fmt};

struct Unique;
impl<'de> Deserialize<'de> for Unique {
    fn deserialize<D: Deserializer<'de>>(decoder: D) -> Result<Self, D::Error> {
        struct Json;
        impl<'de> Visitor<'de> for Json {
            type Value = Unique;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("JSON with unique object keys")
            }
            fn visit_bool<E: serde::de::Error>(self, _: bool) -> Result<Unique, E> {
                Ok(Unique)
            }
            fn visit_i64<E: serde::de::Error>(self, _: i64) -> Result<Unique, E> {
                Ok(Unique)
            }
            fn visit_u64<E: serde::de::Error>(self, _: u64) -> Result<Unique, E> {
                Ok(Unique)
            }
            fn visit_f64<E: serde::de::Error>(self, _: f64) -> Result<Unique, E> {
                Ok(Unique)
            }
            fn visit_str<E: serde::de::Error>(self, _: &str) -> Result<Unique, E> {
                Ok(Unique)
            }
            fn visit_unit<E: serde::de::Error>(self) -> Result<Unique, E> {
                Ok(Unique)
            }
            fn visit_seq<A: SeqAccess<'de>>(self, mut rows: A) -> Result<Unique, A::Error> {
                while rows.next_element::<Unique>()?.is_some() {}
                Ok(Unique)
            }
            fn visit_map<A: MapAccess<'de>>(self, mut rows: A) -> Result<Unique, A::Error> {
                let mut names = BTreeSet::new();
                while let Some(name) = rows.next_key::<String>()? {
                    if !names.insert(name) {
                        return Err(serde::de::Error::custom("A board object key repeats."));
                    }
                    rows.next_value::<Unique>()?;
                }
                Ok(Unique)
            }
        }
        decoder.deserialize_any(Json)
    }
}

pub fn deserialize<'de, D: Deserializer<'de>>(decoder: D) -> Result<BoardSnapshot, D::Error> {
    let raw = Box::<serde_json::value::RawValue>::deserialize(decoder)?;
    serde_json::from_str::<Unique>(raw.get()).map_err(serde::de::Error::custom)?;
    serde_json::from_str(raw.get()).map_err(serde::de::Error::custom)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[derive(Deserialize)]
    struct Wrapper {
        #[serde(deserialize_with = "deserialize")]
        board: BoardSnapshot,
    }
    #[test]
    fn literal_and_escaped_duplicate_board_properties_are_rejected_before_maps() {
        for raw in [
            r#"{"board":{"parts":[],"parts":[],"zones":[],"connections":[]}}"#,
            r#"{"board":{"parts":[{"id":"aaaaaaaaaaaa","type":"hw.dram","props":{"size":1,"s\u0069ze":2}}],"zones":[],"connections":[]}}"#,
            r#"{"board":{"parts":[],"zones":[{"id":"rackaaaaaaaa","props":{"feeds":["a"],"feeds":["b"]}}],"connections":[]}}"#,
        ] {
            let error = serde_json::from_str::<Wrapper>(raw)
                .err()
                .expect("Repeated key must fail");
            assert!(error.to_string().contains("key repeats"));
        }
        let board = serde_json::from_str::<Wrapper>(
            r#"{"board":{"parts":[],"zones":[],"connections":[]}}"#,
        )
        .unwrap()
        .board;
        assert!(board.parts.is_empty());
    }
}
