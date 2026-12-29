//! Card duration text. Values stay in milliseconds until this display boundary.
use cogore_content::Locale;

/// Use SI symbols and three significant digits, with the locale decimal mark.
pub fn format_duration_ms(value: f64, locale: Locale) -> String {
    if !value.is_finite() || value < 0.0 {
        return "?".into();
    }
    let (scale, unit) = if value == 0.0 || value >= 1000.0 {
        (1000.0, "s")
    } else if value >= 1.0 {
        (1.0, "ms")
    } else if value >= 0.001 {
        (0.001, "µs")
    } else if value >= 0.000_001 {
        (0.000_001, "ns")
    } else {
        (0.000_000_001, "ps")
    };
    let mut text = if value == 0.0 {
        "0".to_owned()
    } else {
        let scientific = format!("{:.2e}", value / scale);
        let (mantissa, exponent) = scientific.split_once('e').expect("finite scientific value");
        let digits = mantissa.replace('.', "");
        let point = exponent.parse::<i32>().expect("scientific exponent") + 1;
        if point <= 0 {
            format!("0.{}{}", "0".repeat((-point) as usize), digits)
        } else if point as usize >= digits.len() {
            format!("{digits}{}", "0".repeat(point as usize - digits.len()))
        } else {
            let (whole, fraction) = digits.split_at(point as usize);
            format!("{whole}.{fraction}")
        }
    };
    if text.contains('.') {
        while text.ends_with('0') {
            text.pop();
        }
        if text.ends_with('.') {
            text.pop();
        }
    }
    if matches!(
        locale,
        Locale::Fr | Locale::De | Locale::Es | Locale::Pt | Locale::It | Locale::Ru | Locale::Tr
    ) {
        text = text.replace('.', ",");
    }
    format!("{text} {unit}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn card_durations_do_not_round_path_times_to_zero() {
        for (value, expected) in [
            (0.0, "0 s"),
            (1e-9, "1 ps"),
            (1e-6, "1 ns"),
            (0.0123, "12.3 µs"),
            (1.234, "1.23 ms"),
            (1234.0, "1.23 s"),
            (12_300.0, "12.3 s"),
            (12_345_678.0, "12300 s"),
            (-0.0, "0 s"),
        ] {
            assert_eq!(format_duration_ms(value, Locale::En), expected);
        }
        for locale in [
            Locale::Fr,
            Locale::De,
            Locale::Es,
            Locale::Pt,
            Locale::It,
            Locale::Ru,
            Locale::Tr,
        ] {
            assert_eq!(format_duration_ms(0.0123, locale), "12,3 µs");
        }
        for locale in [Locale::En, Locale::Zh, Locale::Ja, Locale::Ko] {
            assert_eq!(format_duration_ms(0.0123, locale), "12.3 µs");
        }
        for value in [-1.0, f64::NAN, f64::INFINITY] {
            assert_eq!(format_duration_ms(value, Locale::En), "?");
        }
    }
}
