const INVALID: &str = "Invalid JSON number token.";
const FRACTION: &str = "JSON number must be an exact integer.";
const UNSAFE: &str = "JSON integer exceeds the safe range.";
const MAX_INTEGER: &str = "9007199254740991";

/// Check the exact decimal value before a JSON decoder can round it.
/// Work is linear in token bytes; auxiliary storage and output are bounded.
pub(super) fn canonical_json_integer(token: &str) -> Result<String, &'static str> {
    let bytes = token.as_bytes();
    let negative = bytes.first() == Some(&b'-');
    let mut at = usize::from(negative);
    let integer_start = at;
    match bytes.get(at) {
        Some(b'0') => at += 1,
        Some(b'1'..=b'9') => {
            while bytes.get(at).is_some_and(u8::is_ascii_digit) {
                at += 1;
            }
        }
        _ => return Err(INVALID),
    }
    let integer_end = at;
    let mut fraction_start = at;
    if bytes.get(at) == Some(&b'.') {
        at += 1;
        fraction_start = at;
        while bytes.get(at).is_some_and(u8::is_ascii_digit) {
            at += 1;
        }
        if fraction_start == at {
            return Err(INVALID);
        }
    }
    let fraction_end = at;
    let mut exponent = 0_usize;
    let mut exponent_negative = false;
    if matches!(bytes.get(at), Some(b'e' | b'E')) {
        at += 1;
        exponent_negative = bytes.get(at) == Some(&b'-');
        if matches!(bytes.get(at), Some(b'+' | b'-')) {
            at += 1;
        }
        let exponent_start = at;
        // Beyond this limit, no nonzero mantissa in this token can cancel the
        // exponent to produce an integer in the 16-digit safe range.
        let cap = bytes.len().saturating_add(17);
        while let Some(digit) = bytes.get(at).filter(|digit| digit.is_ascii_digit()) {
            exponent = exponent
                .saturating_mul(10)
                .saturating_add(usize::from(*digit - b'0'))
                .min(cap);
            at += 1;
        }
        if exponent_start == at {
            return Err(INVALID);
        }
    }
    if at != bytes.len() {
        return Err(INVALID);
    }

    let mut head = [b'0'; 16];
    let mut significant_span = 0_usize;
    let mut trailing_zeros = 0_usize;
    for &digit in bytes[integer_start..integer_end]
        .iter()
        .chain(&bytes[fraction_start..fraction_end])
    {
        if digit == b'0' && significant_span == 0 {
            continue;
        }
        if significant_span < head.len() {
            head[significant_span] = digit;
        }
        significant_span += 1;
        trailing_zeros = if digit == b'0' { trailing_zeros + 1 } else { 0 };
    }
    if significant_span == 0 {
        return Ok(if negative { "-0" } else { "0" }.to_owned());
    }

    let coefficient_digits = significant_span - trailing_zeros;
    let decimal_shift = trailing_zeros as i128 - (fraction_end - fraction_start) as i128;
    let shift = if exponent_negative {
        decimal_shift - exponent as i128
    } else {
        decimal_shift + exponent as i128
    };
    if shift < 0 {
        return Err(FRACTION);
    }
    if coefficient_digits > 16 || shift > 16 || coefficient_digits + shift as usize > 16 {
        return Err(UNSAFE);
    }
    let mut magnitude = String::with_capacity(16);
    for &digit in &head[..coefficient_digits] {
        magnitude.push(char::from(digit));
    }
    for _ in 0..shift {
        magnitude.push('0');
    }
    if magnitude.len() == MAX_INTEGER.len() && magnitude.as_str() > MAX_INTEGER {
        return Err(UNSAFE);
    }
    if negative {
        magnitude.insert(0, '-');
    }
    Ok(magnitude)
}

#[cfg(test)]
mod tests {
    use super::canonical_json_integer;

    #[test]
    fn integral_decimal_and_scientific_forms_are_exact() {
        for (token, expected) in [
            ("0", "0"),
            ("1", "1"),
            ("-42", "-42"),
            ("1.0", "1"),
            ("1.20e1", "12"),
            ("12.345e3", "12345"),
            ("12000e-3", "12"),
            ("0.0000100e+5", "1"),
            ("1E+00015", "1000000000000000"),
            ("9007199254740991.0", "9007199254740991"),
            ("900719925474099100e-2", "9007199254740991"),
            ("90071992547409910e-1", "9007199254740991"),
            ("-9.007199254740991e15", "-9007199254740991"),
        ] {
            assert_eq!(
                canonical_json_integer(token),
                Ok(expected.to_owned()),
                "{token}"
            );
        }
    }

    #[test]
    fn signed_zero_survives_any_valid_exponent() {
        for token in ["0e999999", "0e-999999", "0.000e+000000", "0E-0"] {
            assert_eq!(canonical_json_integer(token), Ok("0".to_owned()));
            assert_eq!(
                canonical_json_integer(&format!("-{token}")),
                Ok("-0".to_owned())
            );
        }
        assert_eq!(canonical_json_integer("-0"), Ok("-0".to_owned()));
        assert_eq!(canonical_json_integer("-0.0"), Ok("-0".to_owned()));
    }

    #[test]
    fn fractions_do_not_round_or_underflow_into_integers() {
        for token in [
            "1000000000000000.1",
            "1e-999",
            "1.00000000000000001",
            "9007199254740990.9",
            "-1e-999999",
            "1.2",
            "12000e-4",
            "0.0001",
        ] {
            assert!(canonical_json_integer(token).is_err(), "{token}");
        }
    }

    #[test]
    fn unsafe_magnitudes_reject_on_both_sides() {
        for token in [
            "9007199254740992",
            "9007199254740992.0",
            "1e16",
            "1e999999",
            "100000000000000000000",
        ] {
            assert!(canonical_json_integer(token).is_err(), "{token}");
            assert!(
                canonical_json_integer(&format!("-{token}")).is_err(),
                "-{token}"
            );
        }
    }

    #[test]
    fn only_complete_json_number_syntax_is_accepted() {
        for token in [
            "",
            "-",
            "+1",
            "01",
            "-01",
            ".1",
            "1.",
            "1e",
            "1e+",
            "1e-",
            "--1",
            "1ee1",
            "1e1.0",
            "1_000",
            " 1",
            "1\n",
            "NaN",
            "Infinity",
            "0x10",
            "1,",
            "１",
            "1\0",
            "0e999999x",
            "0.0.0",
            "0e+-1",
        ] {
            assert!(canonical_json_integer(token).is_err(), "{token:?}");
        }
    }

    #[test]
    fn long_cancellation_needs_no_large_numeric_allocation() {
        let zeros = "0".repeat(100_000);
        assert_eq!(
            canonical_json_integer(&format!("1{zeros}e-100000")),
            Ok("1".to_owned())
        );
        assert_eq!(
            canonical_json_integer(&format!("0.{zeros}1e100001")),
            Ok("1".to_owned())
        );
        assert_eq!(
            canonical_json_integer(&format!("9007199254740991{zeros}e-100000")),
            Ok("9007199254740991".to_owned())
        );
        assert!(canonical_json_integer(&format!("1{zeros}1e-100001")).is_err());
        assert_eq!(
            canonical_json_integer(&format!("-0e{zeros}999999")),
            Ok("-0".to_owned())
        );
        assert!(canonical_json_integer(&format!("1e{zeros}999999")).is_err());
    }

    #[test]
    fn bounded_integer_oracle_covers_decimal_shifts_and_signs() {
        for coefficient in -128_i128..=128 {
            for exponent in -3_i32..=8 {
                let token = format!(
                    "{}0.{:04}e{exponent}",
                    if coefficient < 0 { "-" } else { "" },
                    coefficient.abs()
                );
                let shift = exponent - 4;
                let expected = if shift >= 0 {
                    Some(coefficient * 10_i128.pow(shift as u32))
                } else {
                    let divisor = 10_i128.pow((-shift) as u32);
                    (coefficient % divisor == 0).then_some(coefficient / divisor)
                };
                match expected {
                    Some(value) => assert_eq!(
                        canonical_json_integer(&token),
                        Ok(value.to_string()),
                        "{token}"
                    ),
                    None => assert!(canonical_json_integer(&token).is_err(), "{token}"),
                }
            }
        }
    }
}
