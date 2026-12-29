//! One study item and its merge law: the later change wins, and at the same time the larger
//! hash wins. This is the maximum of a total order, so each device gets the same result in
//! each order of delivery.
use cogore_auth::crypto::digest;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use utoipa::ToSchema;

const MAX_KEY_BYTES: usize = 160;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
#[schema(as = StudyKind)]
pub enum Kind {
    Lesson,
    Card,
    Answer,
    Setting,
    Note,
    Round,
    Day,
}

impl Kind {
    const ALL: [Self; 7] = [
        Self::Lesson,
        Self::Card,
        Self::Answer,
        Self::Setting,
        Self::Note,
        Self::Round,
        Self::Day,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Lesson => "lesson",
            Self::Card => "card",
            Self::Answer => "answer",
            Self::Setting => "setting",
            Self::Note => "note",
            Self::Round => "round",
            Self::Day => "day",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.as_str() == raw)
    }

    /// Cards and notes hold text that the player writes.
    fn max_bytes(self) -> usize {
        match self {
            Self::Card | Self::Note => 4096,
            Self::Lesson | Self::Answer | Self::Setting | Self::Round | Self::Day => 1024,
        }
    }
}

pub type Id = (Kind, String);

/// One version of an item. It has no `Debug`, because player text must not enter a log.
#[derive(Clone, PartialEq)]
pub struct Version {
    /// `None` is a deleted item.
    pub value: Option<Map<String, Value>>,
    /// The size of the value as compact JSON text. 0 when deleted.
    pub bytes: i32,
    /// Unix time in milliseconds.
    pub at: i64,
    /// SHA-256 of the value as JSON with sorted keys and no spaces; `null` when deleted.
    pub hash: Vec<u8>,
}

impl Version {
    pub fn deleted(at: i64) -> Self {
        Self {
            value: None,
            bytes: 0,
            at,
            hash: digest(b"null"),
        }
    }

    /// Checks the limits. The error never holds a part of the value.
    pub fn live(kind: Kind, value: Map<String, Value>, at: i64) -> Result<Self, String> {
        let mut value = Value::Object(value);
        value.sort_all_objects();
        let text = value.to_string();
        if text.len() > kind.max_bytes() {
            return Err(format!(
                "the value is larger than {} bytes",
                kind.max_bytes()
            ));
        }
        if !storable(&value) {
            return Err("the value has a zero character or a number out of range".into());
        }
        let Value::Object(value) = value else {
            unreachable!("the value was an object");
        };
        Ok(Self {
            value: Some(value),
            bytes: text.len() as i32,
            at,
            hash: digest(text.as_bytes()),
        })
    }

    pub fn beats(&self, other: &Self) -> bool {
        (self.at, &self.hash) > (other.at, &other.hash)
    }

    pub fn newest(self, other: Self) -> Self {
        if other.beats(&self) { other } else { self }
    }
}

pub fn valid_key(key: &str) -> bool {
    key.len() <= MAX_KEY_BYTES
        && key.starts_with(|c: char| c.is_ascii_alphanumeric())
        && key
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._:/-".contains(&b))
}

/// Postgres cannot store a zero character in JSON. It writes a number such as 1e300 with all
/// its digits, so a small value would become a very large one.
fn storable(value: &Value) -> bool {
    let text = |text: &str| !text.contains('\0');
    match value {
        Value::Null | Value::Bool(_) => true,
        Value::Number(number) => number
            .as_f64()
            .is_some_and(|number| number == 0.0 || (1e-40..1e40).contains(&number.abs())),
        Value::String(value) => text(value),
        Value::Array(values) => values.iter().all(storable),
        Value::Object(values) => values
            .iter()
            .all(|(key, value)| text(key) && storable(value)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;
    use serde_json::json;

    fn object(value: Value) -> Map<String, Value> {
        value.as_object().unwrap().clone()
    }

    /// Few times and few values, so that equal times and equal versions are common.
    fn version((at, value): (i64, Option<u8>)) -> Version {
        match value {
            Some(n) => Version::live(Kind::Card, object(json!({ "n": n })), at)
                .unwrap_or_else(|problem| panic!("{problem}")),
            None => Version::deleted(at),
        }
    }

    fn change() -> impl Strategy<Value = (i64, Option<u8>)> {
        (0_i64..4, proptest::option::of(0_u8..4))
    }

    proptest! {
        #[test]
        fn the_merge_is_commutative_associative_and_idempotent(
            a in change(), b in change(), c in change()
        ) {
            let (a, b, c) = (version(a), version(b), version(c));
            prop_assert!(a.clone().newest(b.clone()) == b.clone().newest(a.clone()));
            prop_assert!(a.clone().newest(a.clone()) == a);
            prop_assert!(
                a.clone().newest(b.clone()).newest(c.clone()) == a.newest(b.newest(c))
            );
        }

        #[test]
        fn each_order_with_repeats_gives_the_same_item(
            (changes, order) in proptest::collection::vec(change(), 1..12).prop_flat_map(|changes| {
                let mut order: Vec<usize> = (0..changes.len()).collect();
                order.extend(0..changes.len() / 2);
                (Just(changes), Just(order).prop_shuffle())
            })
        ) {
            let merge = |changes: Vec<(i64, Option<u8>)>| {
                changes.into_iter().map(version).reduce(Version::newest).unwrap()
            };
            let shuffled = order.iter().map(|index| changes[*index]).collect();
            let expected = changes.iter().map(|(at, _)| *at).max().unwrap();
            let result = merge(changes);
            prop_assert_eq!(result.at, expected);
            prop_assert!(result == merge(shuffled));
        }
    }

    #[test]
    fn the_hash_ignores_the_order_of_keys() {
        let first: Value = serde_json::from_str(r#"{"a":1,"b":{"c":2,"d":[3]}}"#).unwrap();
        let second: Value = serde_json::from_str(r#"{ "b": {"d":[3],"c":2}, "a":1 }"#).unwrap();
        let hash = |value| {
            Version::live(Kind::Note, object(value), 0)
                .unwrap_or_else(|problem| panic!("{problem}"))
                .hash
        };
        assert_eq!(hash(first), hash(second));
    }

    #[test]
    fn values_and_keys_have_limits() {
        // {"t":"..."} has 8 bytes around the text.
        let check = |kind, bytes: usize| {
            Version::live(kind, object(json!({"t": "x".repeat(bytes - 8)})), 0).is_ok()
        };
        for kind in Kind::ALL {
            assert!(Kind::parse(kind.as_str()) == Some(kind));
            assert!(check(kind, kind.max_bytes()));
            assert!(!check(kind, kind.max_bytes() + 1));
        }
        assert_eq!(Kind::Note.max_bytes(), 4096);
        assert_eq!(Kind::Answer.max_bytes(), 1024);
        for (value, stored) in [
            (json!({"n": 3.8e25, "p": 2.5e-17, "zero": 0}), true),
            (json!({"n": [1e300]}), false),
            (json!({"n": {"m": 1e-300}}), false),
            (json!({"t": "a\0b"}), false),
            (json!({"a\0b": 1}), false),
        ] {
            assert_eq!(Version::live(Kind::Card, object(value), 0).is_ok(), stored);
        }
        for key in ["attention-1", "question:ring/q1", "0k5x-a1.b_2"] {
            assert!(valid_key(key));
        }
        for key in ["", "-a", "a b", "a\n", "é", &"k".repeat(161)] {
            assert!(!valid_key(key));
        }
    }
}
