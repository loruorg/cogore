//! Strict scalar and array decoding for the lazy Path contract.
use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::{Deserialize, Deserializer, Serialize, de};
use std::{borrow::Cow, collections::BTreeSet, fmt, marker::PhantomData};
use ts_rs::TS;

pub(crate) trait UniqueKey {
    fn unique_key(&self) -> &str;
}

#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema, TS,
)]
#[serde(transparent)]
#[ts(type = "string")]
pub struct Count64(crate::Ps);
impl Count64 {
    pub const fn new(value: u64) -> Self {
        Self(crate::Ps::new(value))
    }
    pub const fn get(self) -> u64 {
        self.0.get()
    }
}

macro_rules! identifier {
    ($name:ident, $min:expr, $max:expr, $pattern:literal, $valid:expr) => {
        #[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, TS)]
        #[serde(transparent)]
        #[ts(type = "string")]
        pub struct $name(String);
        impl $name {
            pub fn new(value: impl Into<String>) -> Result<Self, &'static str> {
                let value = value.into();
                if ($min..=$max).contains(&value.len()) && ($valid)(&value) {
                    Ok(Self(value))
                } else {
                    Err(concat!("Invalid ", stringify!($name)))
                }
            }
            pub fn as_str(&self) -> &str { &self.0 }
        }
        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
                Self::new(String::deserialize(d)?).map_err(de::Error::custom)
            }
        }
        impl UniqueKey for $name {
            fn unique_key(&self) -> &str { self.as_str() }
        }
        impl JsonSchema for $name {
            fn schema_name() -> Cow<'static, str> { stringify!($name).into() }
            fn json_schema(_: &mut SchemaGenerator) -> Schema {
                json_schema!({"type":"string", "minLength":$min, "maxLength":$max, "pattern":$pattern})
            }
        }
    };
}
identifier!(
    PathId,
    1,
    32,
    "^[A-Za-z0-9_-]{1,32}$(?![\\s\\S])",
    |v: &str| crate::is_valid_board_id(v)
);
identifier!(
    ProfileId,
    1,
    80,
    "^[a-z0-9][a-z0-9._-]{0,79}$(?![\\s\\S])",
    |v: &str| {
        (v.as_bytes()[0].is_ascii_lowercase() || v.as_bytes()[0].is_ascii_digit())
            && v.bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"._-".contains(&b))
    }
);
identifier!(
    PhysicsVersion,
    1,
    64,
    "^[A-Za-z0-9][A-Za-z0-9._-]{0,63}$(?![\\s\\S])",
    |v: &str| {
        v.as_bytes()[0].is_ascii_alphanumeric()
            && v.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
    }
);
identifier!(
    PhysicsHash,
    64,
    64,
    "^[0-9a-f]{64}$(?![\\s\\S])",
    |v: &str| v
        .bytes()
        .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
);

pub(crate) fn uint<'de, D: Deserializer<'de>, const MIN: u64, const MAX: u64>(
    d: D,
) -> Result<u64, D::Error> {
    let number = serde_json::Number::deserialize(d)?;
    let value = number
        .as_f64()
        .ok_or_else(|| de::Error::custom("Invalid integer"))?;
    if value.is_finite()
        && !value.is_sign_negative()
        && value.fract() == 0.0
        && value <= 9_007_199_254_740_991.0
        && value >= MIN as f64
        && value <= MAX as f64
    {
        Ok(value as u64)
    } else {
        Err(de::Error::custom("Integer is outside its bounds"))
    }
}

pub(super) fn signed<'de, D: Deserializer<'de>, const MIN: i32, const MAX: i32>(
    d: D,
) -> Result<i32, D::Error> {
    let number = serde_json::Number::deserialize(d)?;
    let value = number
        .as_f64()
        .ok_or_else(|| de::Error::custom("Invalid integer"))?;
    if value.is_finite()
        && value.fract() == 0.0
        && value >= f64::from(MIN)
        && value <= f64::from(MAX)
    {
        Ok(value as i32)
    } else {
        Err(de::Error::custom("Integer is outside its bounds"))
    }
}

pub(crate) fn list<'de, D, T, const MIN: usize, const MAX: usize>(d: D) -> Result<Vec<T>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    struct List<T, const MIN: usize, const MAX: usize>(PhantomData<T>);
    impl<'de, T: Deserialize<'de>, const MIN: usize, const MAX: usize> de::Visitor<'de>
        for List<T, MIN, MAX>
    {
        type Value = Vec<T>;
        fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            write!(f, "an array with {MIN} to {MAX} entries")
        }
        fn visit_seq<A: de::SeqAccess<'de>>(self, mut values: A) -> Result<Self::Value, A::Error> {
            let mut result = Vec::with_capacity(values.size_hint().unwrap_or(0).min(MAX));
            while let Some(value) = values.next_element()? {
                if result.len() == MAX {
                    return Err(de::Error::custom("Array exceeds its limit"));
                }
                result.push(value);
            }
            if result.len() < MIN {
                return Err(de::Error::custom("Array has too few entries"));
            }
            Ok(result)
        }
    }
    d.deserialize_seq(List::<T, MIN, MAX>(PhantomData))
}

pub(crate) fn unique_list<'de, D, T, const MIN: usize, const MAX: usize>(
    d: D,
) -> Result<Vec<T>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de> + UniqueKey,
{
    let values = list::<D, T, MIN, MAX>(d)?;
    let mut keys = BTreeSet::new();
    for value in &values {
        if !keys.insert(value.unique_key()) {
            return Err(de::Error::custom("Array repeats a unique key"));
        }
    }
    Ok(values)
}

pub(super) fn authored_time<'de, D: Deserializer<'de>, const MIN: u64>(
    d: D,
) -> Result<crate::Ps, D::Error> {
    let value = crate::Ps::deserialize(d)?;
    if (MIN..=3_600_000_000_000_000).contains(&value.get()) {
        Ok(value)
    } else {
        Err(de::Error::custom("Authored time is outside its bounds"))
    }
}

pub(super) fn lanes<'de, D: Deserializer<'de>>(d: D) -> Result<u64, D::Error> {
    let value = uint::<D, 1, 16>(d)?;
    if matches!(value, 1 | 2 | 4 | 8 | 16) {
        Ok(value)
    } else {
        Err(de::Error::custom("PCIe needs 1, 2, 4, 8 or 16 lanes"))
    }
}

pub(super) fn horizon_schema(_: &mut SchemaGenerator) -> Schema {
    json_schema!({"type":"string", "minLength":1,"maxLength":16,
        "pattern":"^(?:[1-9][0-9]{0,14}|[12][0-9]{15}|3[0-5][0-9]{14}|3600000000000000)$(?![\\s\\S])"})
}

pub(super) fn authored_time_schema(_: &mut SchemaGenerator) -> Schema {
    json_schema!({"type":"string", "minLength":1,"maxLength":16,
        "pattern":"^(?:0|[1-9][0-9]{0,14}|[12][0-9]{15}|3[0-5][0-9]{14}|3600000000000000)$(?![\\s\\S])"})
}
