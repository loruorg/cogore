//! Exact decimal quantities. Display formatting belongs to the presentation layer.
use std::{borrow::Cow, fmt, str::FromStr};

use schemars::{JsonSchema, Schema, SchemaGenerator};
use serde::{Deserialize, Deserializer, Serialize, Serializer, de};
use ts_rs::TS;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "camelCase")]
pub enum UnitFamily {
    Duration,
    DataAmount,
    BitRate,
    ByteRate,
    Distance,
}

/// Wire names use decimal prefixes. Each name has exactly one dimension.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
pub enum Unit {
    #[serde(rename = "ps")]
    Picosecond,
    #[serde(rename = "ns")]
    Nanosecond,
    #[serde(rename = "us")]
    Microsecond,
    #[serde(rename = "ms")]
    Millisecond,
    #[serde(rename = "s")]
    Second,
    #[serde(rename = "B")]
    Byte,
    #[serde(rename = "kB")]
    Kilobyte,
    #[serde(rename = "MB")]
    Megabyte,
    #[serde(rename = "GB")]
    Gigabyte,
    #[serde(rename = "TB")]
    Terabyte,
    #[serde(rename = "bps")]
    BitsPerSecond,
    #[serde(rename = "kbps")]
    KilobitsPerSecond,
    #[serde(rename = "Mbps")]
    MegabitsPerSecond,
    #[serde(rename = "Gbps")]
    GigabitsPerSecond,
    #[serde(rename = "Tbps")]
    TerabitsPerSecond,
    #[serde(rename = "B/s")]
    BytesPerSecond,
    #[serde(rename = "kB/s")]
    KilobytesPerSecond,
    #[serde(rename = "MB/s")]
    MegabytesPerSecond,
    #[serde(rename = "GB/s")]
    GigabytesPerSecond,
    #[serde(rename = "TB/s")]
    TerabytesPerSecond,
    #[serde(rename = "m")]
    Meter,
    #[serde(rename = "km")]
    Kilometer,
}

impl Unit {
    pub const fn family(self) -> UnitFamily {
        match self {
            Self::Picosecond
            | Self::Nanosecond
            | Self::Microsecond
            | Self::Millisecond
            | Self::Second => UnitFamily::Duration,
            Self::Byte | Self::Kilobyte | Self::Megabyte | Self::Gigabyte | Self::Terabyte => {
                UnitFamily::DataAmount
            }
            Self::BitsPerSecond
            | Self::KilobitsPerSecond
            | Self::MegabitsPerSecond
            | Self::GigabitsPerSecond
            | Self::TerabitsPerSecond => UnitFamily::BitRate,
            Self::BytesPerSecond
            | Self::KilobytesPerSecond
            | Self::MegabytesPerSecond
            | Self::GigabytesPerSecond
            | Self::TerabytesPerSecond => UnitFamily::ByteRate,
            Self::Meter | Self::Kilometer => UnitFamily::Distance,
        }
    }

    /// Base units are ps, B, bps, B/s and micrometers, respectively.
    pub const fn scale_to_base(self) -> u128 {
        match self {
            Self::Picosecond | Self::Byte | Self::BitsPerSecond | Self::BytesPerSecond => 1,
            Self::Nanosecond
            | Self::Kilobyte
            | Self::KilobitsPerSecond
            | Self::KilobytesPerSecond => 1_000,
            Self::Microsecond
            | Self::Megabyte
            | Self::MegabitsPerSecond
            | Self::MegabytesPerSecond
            | Self::Meter => 1_000_000,
            Self::Millisecond
            | Self::Gigabyte
            | Self::GigabitsPerSecond
            | Self::GigabytesPerSecond
            | Self::Kilometer => 1_000_000_000,
            Self::Second | Self::Terabyte | Self::TerabitsPerSecond | Self::TerabytesPerSecond => {
                1_000_000_000_000
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum UnitError {
    #[error("Use an unsigned plain decimal quantity.")]
    InvalidDecimal,
    #[error("Picoseconds need a canonical unsigned decimal string.")]
    InvalidPicoseconds,
    #[error("The quantity exceeds its integer bound.")]
    Overflow,
    #[error("The result is below zero.")]
    Underflow,
    #[error("The result is not an integer in the requested unit.")]
    NonIntegral,
    #[error("The unit families do not match this conversion.")]
    WrongFamily,
    #[error("The denominator must be positive.")]
    ZeroDenominator,
}

/// A nonnegative, reduced ratio. This is a calculation type, not a wire type.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DecimalRatio {
    numerator: u128,
    denominator: u128,
}

impl DecimalRatio {
    pub fn new(numerator: u128, denominator: u128) -> Result<Self, UnitError> {
        if denominator == 0 {
            return Err(UnitError::ZeroDenominator);
        }
        let divisor = gcd(numerator, denominator);
        Ok(Self {
            numerator: numerator / divisor,
            denominator: denominator / divisor,
        })
    }

    pub const fn integer(value: u128) -> Self {
        Self {
            numerator: value,
            denominator: 1,
        }
    }

    pub const fn numerator(self) -> u128 {
        self.numerator
    }

    pub const fn denominator(self) -> u128 {
        self.denominator
    }

    pub fn to_integer(self) -> Result<u128, UnitError> {
        if self.denominator == 1 {
            Ok(self.numerator)
        } else {
            Err(UnitError::NonIntegral)
        }
    }

    fn multiply(self, numerator: u128, denominator: u128) -> Result<Self, UnitError> {
        let factor = Self::new(numerator, denominator)?;
        // Cancel before multiplication, including exact maximum-value identities.
        let a = gcd(self.numerator, factor.denominator);
        let b = gcd(factor.numerator, self.denominator);
        let numerator = (self.numerator / a)
            .checked_mul(factor.numerator / b)
            .ok_or(UnitError::Overflow)?;
        let denominator = (self.denominator / b)
            .checked_mul(factor.denominator / a)
            .ok_or(UnitError::Overflow)?;
        Self::new(numerator, denominator)
    }
}

impl FromStr for DecimalRatio {
    type Err = UnitError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        parse_decimal(value)
    }
}

fn gcd(mut a: u128, mut b: u128) -> u128 {
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}

/// Accept at most 39 integer digits and 38 fractional digits, without an exponent.
/// Trailing fractional zeros are allowed. Leading integer zeros are not.
/// Slash fractions, signs, whitespace and non-ASCII digits are not accepted.
pub fn parse_decimal(value: &str) -> Result<DecimalRatio, UnitError> {
    if value.len() > 78 {
        return Err(UnitError::Overflow);
    }
    let (whole, fraction) = value.split_once('.').unwrap_or((value, ""));
    if whole.is_empty()
        || (whole.len() > 1 && whole.starts_with('0'))
        || !whole.bytes().all(|b| b.is_ascii_digit())
        || !fraction.bytes().all(|b| b.is_ascii_digit())
        || (value.contains('.') && fraction.is_empty())
    {
        return Err(UnitError::InvalidDecimal);
    }
    if whole.len() > 39 || fraction.len() > 38 {
        return Err(UnitError::Overflow);
    }
    // Remove zeros before combining digits so MAX.0 remains representable.
    let fraction = fraction.trim_end_matches('0');
    let digits = |digits: &str| {
        digits.bytes().try_fold(0u128, |n, b| {
            n.checked_mul(10)
                .and_then(|n| n.checked_add(u128::from(b - b'0')))
                .ok_or(UnitError::Overflow)
        })
    };
    let fraction = DecimalRatio::new(
        digits(fraction)?,
        10u128
            .checked_pow(fraction.len() as u32)
            .ok_or(UnitError::Overflow)?,
    )?;
    // Reduce the fraction before adding the whole part. A decimal can have a
    // representable reduced ratio even when all its joined digits exceed u128.
    let numerator = digits(whole)?
        .checked_mul(fraction.denominator)
        .and_then(|n| n.checked_add(fraction.numerator))
        .ok_or(UnitError::Overflow)?;
    DecimalRatio::new(numerator, fraction.denominator)
}

/// Convert within one family. The returned ratio is exact; no rounding occurs.
pub fn convert_ratio(value: DecimalRatio, from: Unit, to: Unit) -> Result<DecimalRatio, UnitError> {
    if from.family() != to.family() {
        return Err(UnitError::WrongFamily);
    }
    value.multiply(from.scale_to_base(), to.scale_to_base())
}

/// Require an integral result after an exact same-family conversion.
pub fn convert_integer(value: DecimalRatio, from: Unit, to: Unit) -> Result<u128, UnitError> {
    convert_ratio(value, from, to)?.to_integer()
}

/// Explicitly convert a bit rate to a byte rate with eight bits per byte.
pub fn bit_rate_to_byte_rate(
    value: DecimalRatio,
    from: Unit,
    to: Unit,
) -> Result<DecimalRatio, UnitError> {
    if from.family() != UnitFamily::BitRate || to.family() != UnitFamily::ByteRate {
        return Err(UnitError::WrongFamily);
    }
    value.multiply(
        from.scale_to_base(),
        to.scale_to_base()
            .checked_mul(8)
            .ok_or(UnitError::Overflow)?,
    )
}

/// Explicitly convert a byte rate to a bit rate with eight bits per byte.
pub fn byte_rate_to_bit_rate(
    value: DecimalRatio,
    from: Unit,
    to: Unit,
) -> Result<DecimalRatio, UnitError> {
    if from.family() != UnitFamily::ByteRate || to.family() != UnitFamily::BitRate {
        return Err(UnitError::WrongFamily);
    }
    value.multiply(
        from.scale_to_base()
            .checked_mul(8)
            .ok_or(UnitError::Overflow)?,
        to.scale_to_base(),
    )
}

/// Exact picoseconds. A later workload applies its own horizon bound.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, TS)]
#[ts(type = "string")]
pub struct Ps(u64);

impl Ps {
    pub const fn new(value: u64) -> Self {
        Self(value)
    }

    pub const fn get(self) -> u64 {
        self.0
    }

    pub fn checked_add(self, other: Self) -> Result<Self, UnitError> {
        self.0
            .checked_add(other.0)
            .map(Self)
            .ok_or(UnitError::Overflow)
    }

    pub fn checked_sub(self, other: Self) -> Result<Self, UnitError> {
        self.0
            .checked_sub(other.0)
            .map(Self)
            .ok_or(UnitError::Underflow)
    }

    pub fn checked_mul(self, factor: u64) -> Result<Self, UnitError> {
        self.0
            .checked_mul(factor)
            .map(Self)
            .ok_or(UnitError::Overflow)
    }
}

impl TryFrom<DecimalRatio> for Ps {
    type Error = UnitError;

    fn try_from(value: DecimalRatio) -> Result<Self, Self::Error> {
        u64::try_from(value.to_integer()?)
            .map(Self)
            .map_err(|_| UnitError::Overflow)
    }
}

impl fmt::Display for Ps {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(formatter)
    }
}

impl FromStr for Ps {
    type Err = UnitError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        if value.is_empty()
            || (value.len() > 1 && value.starts_with('0'))
            || !value.bytes().all(|b| b.is_ascii_digit())
        {
            return Err(UnitError::InvalidPicoseconds);
        }
        if value.len() > 20 {
            return Err(UnitError::Overflow);
        }
        value.parse().map(Self).map_err(|_| UnitError::Overflow)
    }
}

impl Serialize for Ps {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Ps {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct PsVisitor;
        impl de::Visitor<'_> for PsVisitor {
            type Value = Ps;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("a canonical unsigned decimal picosecond string")
            }

            fn visit_str<E: de::Error>(self, value: &str) -> Result<Ps, E> {
                value.parse().map_err(E::custom)
            }
        }
        deserializer.deserialize_str(PsVisitor)
    }
}

impl JsonSchema for Ps {
    fn schema_name() -> Cow<'static, str> {
        "Ps".into()
    }

    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        // String limits alone cannot enforce u64::MAX. Each 20-digit branch
        // covers the first digit that is below the maximum's corresponding digit.
        let maximum = u64::MAX.to_string();
        let mut branches = vec!["0".to_owned(), "[1-9][0-9]{0,18}".to_owned()];
        for (index, digit) in maximum.bytes().enumerate().skip(1) {
            if digit > b'0' {
                branches.push(format!(
                    "{}[0-{}][0-9]{{{}}}",
                    &maximum[..index],
                    digit - b'1',
                    maximum.len() - index - 1,
                ));
            }
        }
        branches.push(maximum);
        let pattern = format!("^(?:{})$(?![\\s\\S])", branches.join("|"));
        schemars::json_schema!({
            "type": "string",
            "format": "uint64-decimal",
            "minLength": 1,
            "maxLength": 20,
            "pattern": pattern
        })
    }
}
