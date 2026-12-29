use cogore_content::{
    DecimalRatio, Ps, Unit, UnitError, UnitFamily, bit_rate_to_byte_rate, byte_rate_to_bit_rate,
    convert_integer, convert_ratio, parse_decimal,
};
use ts_rs::TS;

const UNITS: [(Unit, &str, UnitFamily, u128); 22] = [
    (Unit::Picosecond, "ps", UnitFamily::Duration, 1),
    (Unit::Nanosecond, "ns", UnitFamily::Duration, 1_000),
    (Unit::Microsecond, "us", UnitFamily::Duration, 1_000_000),
    (Unit::Millisecond, "ms", UnitFamily::Duration, 1_000_000_000),
    (Unit::Second, "s", UnitFamily::Duration, 1_000_000_000_000),
    (Unit::Byte, "B", UnitFamily::DataAmount, 1),
    (Unit::Kilobyte, "kB", UnitFamily::DataAmount, 1_000),
    (Unit::Megabyte, "MB", UnitFamily::DataAmount, 1_000_000),
    (Unit::Gigabyte, "GB", UnitFamily::DataAmount, 1_000_000_000),
    (
        Unit::Terabyte,
        "TB",
        UnitFamily::DataAmount,
        1_000_000_000_000,
    ),
    (Unit::BitsPerSecond, "bps", UnitFamily::BitRate, 1),
    (Unit::KilobitsPerSecond, "kbps", UnitFamily::BitRate, 1_000),
    (
        Unit::MegabitsPerSecond,
        "Mbps",
        UnitFamily::BitRate,
        1_000_000,
    ),
    (
        Unit::GigabitsPerSecond,
        "Gbps",
        UnitFamily::BitRate,
        1_000_000_000,
    ),
    (
        Unit::TerabitsPerSecond,
        "Tbps",
        UnitFamily::BitRate,
        1_000_000_000_000,
    ),
    (Unit::BytesPerSecond, "B/s", UnitFamily::ByteRate, 1),
    (
        Unit::KilobytesPerSecond,
        "kB/s",
        UnitFamily::ByteRate,
        1_000,
    ),
    (
        Unit::MegabytesPerSecond,
        "MB/s",
        UnitFamily::ByteRate,
        1_000_000,
    ),
    (
        Unit::GigabytesPerSecond,
        "GB/s",
        UnitFamily::ByteRate,
        1_000_000_000,
    ),
    (
        Unit::TerabytesPerSecond,
        "TB/s",
        UnitFamily::ByteRate,
        1_000_000_000_000,
    ),
    (Unit::Meter, "m", UnitFamily::Distance, 1_000_000),
    (Unit::Kilometer, "km", UnitFamily::Distance, 1_000_000_000),
];

#[test]
fn wire_units_and_schemas_have_exact_closed_families() {
    for (unit, name, family, scale) in UNITS {
        assert_eq!(serde_json::to_value(unit).unwrap(), name);
        assert_eq!(serde_json::from_value::<Unit>(name.into()).unwrap(), unit);
        assert_eq!(unit.family(), family);
        assert_eq!(unit.scale_to_base(), scale);
    }
    let schema = serde_json::to_value(schemars::schema_for!(Unit)).unwrap();
    assert_eq!(schema["type"], "string");
    assert_eq!(
        schema["enum"],
        serde_json::json!(UNITS.map(|(_, name, _, _)| name))
    );
    let family = serde_json::to_value(schemars::schema_for!(UnitFamily)).unwrap();
    assert_eq!(
        family["enum"],
        serde_json::json!(["duration", "dataAmount", "bitRate", "byteRate", "distance"])
    );
    for invalid in [
        "", "PS", "µs", "KiB", "Mb", "KB", "mbps", "Gb/s", "m/s", "km\n",
    ] {
        assert!(
            serde_json::from_value::<Unit>(invalid.into()).is_err(),
            "{invalid:?}"
        );
    }
    for invalid in [
        serde_json::json!(null),
        serde_json::json!(1),
        serde_json::json!({"unit":"ns"}),
    ] {
        assert!(serde_json::from_value::<Unit>(invalid).is_err());
    }
}

#[test]
fn decimal_parser_keeps_exact_ratios_without_float_conversion() {
    for (value, numerator, denominator) in [
        ("0", 0, 1),
        ("0.000", 0, 1),
        ("12", 12, 1),
        ("12.000", 12, 1),
        ("0.0123", 123, 10_000),
        ("1.25", 5, 4),
        ("1.000001", 1_000_001, 1_000_000),
        (
            "0.00000000000000000000000000000000000001",
            1,
            10u128.pow(38),
        ),
    ] {
        let parsed = parse_decimal(value).unwrap();
        assert_eq!(parsed.numerator(), numerator, "{value}");
        assert_eq!(parsed.denominator(), denominator, "{value}");
        assert_eq!(value.parse::<DecimalRatio>().unwrap(), parsed);
    }
    for value in [u128::MAX.to_string(), format!("{}.0", u128::MAX)] {
        assert_eq!(parse_decimal(&value).unwrap().to_integer(), Ok(u128::MAX));
    }
    assert_eq!(
        DecimalRatio::new(0, u128::MAX).unwrap(),
        DecimalRatio::integer(0)
    );
    assert_eq!(
        DecimalRatio::new(u128::MAX, u128::MAX).unwrap(),
        DecimalRatio::integer(1)
    );
    assert_eq!(
        parse_decimal("100000000000000000000000000000000000000.5"),
        DecimalRatio::new(200_000_000_000_000_000_000_000_000_000_000_000_001, 2)
    );
    assert_eq!(DecimalRatio::new(1, 0), Err(UnitError::ZeroDenominator));
}

#[test]
fn decimal_parser_rejects_non_decimal_forms_and_excess_precision() {
    for value in [
        "", " ", "+1", "-1", "-0", "01", "00.2", ".5", "1.", "1.2.3", "1/2", "1e3", "1E-3", "NaN",
        "inf", "Infinity", "１", "1_000", "1,000", "1\n", "1\r", "1\0",
    ] {
        assert_eq!(
            parse_decimal(value),
            Err(UnitError::InvalidDecimal),
            "{value:?}"
        );
    }
    for value in [
        "340282366920938463463374607431768211456".to_owned(),
        format!("{}.1", u128::MAX),
        format!("0.{}1", "0".repeat(38)),
        "1".repeat(79),
    ] {
        assert_eq!(parse_decimal(&value), Err(UnitError::Overflow), "{value}");
    }
}

#[test]
fn same_family_conversions_are_exact_and_reversible() {
    assert_eq!(
        convert_integer(
            parse_decimal("12").unwrap(),
            Unit::Microsecond,
            Unit::Nanosecond
        ),
        Ok(12_000)
    );
    assert_eq!(
        convert_integer(
            parse_decimal("12000").unwrap(),
            Unit::Nanosecond,
            Unit::Microsecond
        ),
        Ok(12)
    );
    assert_eq!(
        convert_integer(
            parse_decimal("0.0123").unwrap(),
            Unit::Millisecond,
            Unit::Nanosecond
        ),
        Ok(12_300)
    );
    assert_eq!(
        convert_integer(parse_decimal("1").unwrap(), Unit::Gigabyte, Unit::Byte),
        Ok(1_000_000_000)
    );
    assert_eq!(
        convert_integer(parse_decimal("1.5").unwrap(), Unit::Kilometer, Unit::Meter),
        Ok(1_500)
    );
    let value = DecimalRatio::new(17, 37).unwrap();
    for (from, _, family, _) in UNITS {
        for (to, _, other_family, _) in UNITS {
            if family == other_family {
                let converted = convert_ratio(value, from, to).unwrap();
                assert_eq!(convert_ratio(converted, to, from).unwrap(), value);
            } else {
                assert_eq!(convert_ratio(value, from, to), Err(UnitError::WrongFamily));
            }
        }
    }
}

#[test]
fn integer_conversion_rejects_rounding_and_overflow_but_cancels_first() {
    assert_eq!(
        convert_integer(DecimalRatio::integer(1), Unit::Picosecond, Unit::Nanosecond),
        Err(UnitError::NonIntegral)
    );
    assert_eq!(
        convert_ratio(
            DecimalRatio::integer(u128::MAX),
            Unit::Nanosecond,
            Unit::Picosecond
        ),
        Err(UnitError::Overflow)
    );
    assert_eq!(
        convert_ratio(
            DecimalRatio::new(1, u128::MAX).unwrap(),
            Unit::Picosecond,
            Unit::Second
        ),
        Err(UnitError::Overflow)
    );
    assert_eq!(
        convert_integer(DecimalRatio::integer(u128::MAX), Unit::Second, Unit::Second),
        Ok(u128::MAX)
    );
    assert_eq!(
        convert_integer(
            DecimalRatio::new(u128::MAX, 1_000).unwrap(),
            Unit::Nanosecond,
            Unit::Picosecond
        ),
        Ok(u128::MAX)
    );
    assert_eq!(
        convert_integer(DecimalRatio::integer(0), Unit::Second, Unit::Picosecond),
        Ok(0)
    );
}

#[test]
fn bit_byte_rate_conversion_is_explicit_and_uses_exact_factor_eight() {
    let bits = DecimalRatio::integer(400);
    assert_eq!(
        convert_ratio(bits, Unit::GigabitsPerSecond, Unit::GigabytesPerSecond),
        Err(UnitError::WrongFamily)
    );
    let bytes =
        bit_rate_to_byte_rate(bits, Unit::GigabitsPerSecond, Unit::GigabytesPerSecond).unwrap();
    assert_eq!(bytes.to_integer(), Ok(50));
    assert_eq!(
        byte_rate_to_bit_rate(bytes, Unit::GigabytesPerSecond, Unit::GigabitsPerSecond),
        Ok(bits)
    );
    assert_eq!(
        bit_rate_to_byte_rate(
            DecimalRatio::integer(1),
            Unit::BitsPerSecond,
            Unit::BytesPerSecond
        )
        .unwrap(),
        DecimalRatio::new(1, 8).unwrap()
    );
    assert_eq!(
        byte_rate_to_bit_rate(
            DecimalRatio::integer(u128::MAX),
            Unit::BytesPerSecond,
            Unit::BitsPerSecond
        ),
        Err(UnitError::Overflow)
    );
    for (from, _, family, _) in UNITS {
        for (to, _, other_family, _) in UNITS {
            if family != UnitFamily::BitRate || other_family != UnitFamily::ByteRate {
                assert_eq!(
                    bit_rate_to_byte_rate(bits, from, to),
                    Err(UnitError::WrongFamily)
                );
            }
            if family != UnitFamily::ByteRate || other_family != UnitFamily::BitRate {
                assert_eq!(
                    byte_rate_to_bit_rate(bits, from, to),
                    Err(UnitError::WrongFamily)
                );
            }
        }
    }
}

#[test]
fn ps_wire_round_trips_full_u64_without_a_horizon_limit() {
    for value in [
        0,
        1,
        1_680,
        3_600_000_000_000_001,
        9_007_199_254_740_993,
        u64::MAX,
    ] {
        let ps = Ps::new(value);
        let text = value.to_string();
        assert_eq!(ps.get(), value);
        assert_eq!(ps.to_string(), text);
        assert_eq!(text.parse::<Ps>().unwrap(), ps);
        assert_eq!(serde_json::to_value(ps).unwrap(), text);
        assert_eq!(serde_json::from_value::<Ps>(text.into()).unwrap(), ps);
    }
    assert_eq!(Ps::default(), Ps::new(0));
    let from_us = convert_ratio(
        parse_decimal("12").unwrap(),
        Unit::Microsecond,
        Unit::Picosecond,
    )
    .unwrap();
    assert_eq!(Ps::try_from(from_us), Ok(Ps::new(12_000_000)));
    assert_eq!(
        Ps::try_from(DecimalRatio::new(1, 2).unwrap()),
        Err(UnitError::NonIntegral)
    );
    assert_eq!(
        Ps::try_from(DecimalRatio::integer(u128::from(u64::MAX) + 1)),
        Err(UnitError::Overflow)
    );
}

#[test]
fn ps_rejects_noncanonical_strings_and_nonstring_json() {
    for bad in [
        "", "00", "01", "0.0", "1.5", "-0", "+1", "-1", "1e3", "1E3", "NaN", "Infinity", " 1",
        "1 ", "1\n", "1\r", "1\0", "１",
    ] {
        assert_eq!(
            bad.parse::<Ps>(),
            Err(UnitError::InvalidPicoseconds),
            "{bad:?}"
        );
        assert!(serde_json::from_value::<Ps>(bad.into()).is_err(), "{bad:?}");
    }
    for bad in [
        "18446744073709551616",
        "99999999999999999999",
        "100000000000000000000",
    ] {
        assert_eq!(bad.parse::<Ps>(), Err(UnitError::Overflow));
        assert!(serde_json::from_value::<Ps>(bad.into()).is_err());
    }
    for bad in [
        serde_json::json!(0),
        serde_json::json!(1.5),
        serde_json::json!(null),
        serde_json::json!(true),
        serde_json::json!(["1"]),
        serde_json::json!({"value":"1"}),
    ] {
        assert!(serde_json::from_value::<Ps>(bad).is_err());
    }
}

#[test]
fn ps_arithmetic_is_checked_at_u64_boundaries() {
    let maximum = Ps::new(u64::MAX);
    assert_eq!(maximum.checked_add(Ps::new(0)), Ok(maximum));
    assert_eq!(maximum.checked_add(Ps::new(1)), Err(UnitError::Overflow));
    assert_eq!(maximum.checked_sub(maximum), Ok(Ps::new(0)));
    assert_eq!(
        Ps::new(0).checked_sub(Ps::new(1)),
        Err(UnitError::Underflow)
    );
    assert_eq!(maximum.checked_mul(1), Ok(maximum));
    assert_eq!(maximum.checked_mul(0), Ok(Ps::new(0)));
    assert_eq!(maximum.checked_mul(2), Err(UnitError::Overflow));
}

#[test]
fn ps_schema_is_a_bounded_string_and_typescript_never_uses_number() {
    let schema = serde_json::to_value(schemars::schema_for!(Ps)).unwrap();
    assert_eq!(schema["type"], "string");
    assert_eq!(schema["format"], "uint64-decimal");
    assert_eq!(schema["minLength"], 1);
    assert_eq!(schema["maxLength"], 20);
    // This complete pattern also constrains 20-digit strings without a custom format checker.
    assert_eq!(
        schema["pattern"],
        concat!(
            "^(?:0|[1-9][0-9]{0,18}|1[0-7][0-9]{18}|18[0-3][0-9]{17}|184[0-3][0-9]{16}",
            "|1844[0-5][0-9]{15}|18446[0-6][0-9]{14}|184467[0-3][0-9]{13}",
            "|1844674[0-3][0-9]{12}|184467440[0-6][0-9]{10}|1844674407[0-2][0-9]{9}",
            "|18446744073[0-6][0-9]{8}|1844674407370[0-8][0-9]{6}",
            "|18446744073709[0-4][0-9]{5}|184467440737095[0-4][0-9]{4}",
            "|1844674407370955[0-0][0-9]{3}|18446744073709551[0-5][0-9]{2}",
            "|184467440737095516[0-0][0-9]{1}|1844674407370955161[0-4][0-9]{0}",
            "|18446744073709551615)$(?![\\s\\S])"
        )
    );
    let config = ts_rs::Config::default().with_large_int("number");
    assert_eq!(Ps::decl(&config), "type Ps = string;");
}
