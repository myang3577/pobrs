//! Number formats of upstream (`string.format` specifiers without the `%`).

use serde::Deserialize;

/// A number format, such as `.2f%%`, `d`, or `+.1f`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(try_from = "String")]
pub struct NumberFormat {
    signed: bool,
    /// Decimal places. `None` cuts the fraction off, as `%d` does.
    places: Option<usize>,
    suffix: String,
}

impl TryFrom<String> for NumberFormat {
    type Error = String;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        let invalid = || format!("unknown number format {text:?}");
        let signed = text.starts_with('+');
        let rest = text.strip_prefix('+').unwrap_or(&text);
        let (places, suffix) = if let Some(suffix) = rest.strip_prefix('d') {
            (None, suffix)
        } else {
            let (places, suffix) = rest
                .strip_prefix('.')
                .and_then(|rest| rest.split_once('f'))
                .ok_or_else(invalid)?;
            (Some(places.parse().map_err(|_| invalid())?), suffix)
        };
        Ok(Self {
            signed,
            places,
            suffix: suffix.replace("%%", "%"),
        })
    }
}

impl NumberFormat {
    /// Formats `value` as upstream does, with separators between thousands. `strip_zeros` removes
    /// the zeros at the end of the fraction, as the sidebar of `PoE` 1 does.
    #[must_use]
    pub fn format(&self, value: f64, strip_zeros: bool) -> String {
        self.format_signed(value, strip_zeros, self.signed)
    }

    /// Formats a change of a value, with the sign of the change.
    #[must_use]
    pub fn format_change(&self, value: f64, strip_zeros: bool) -> String {
        self.format_signed(value, strip_zeros, true)
    }

    fn format_signed(&self, value: f64, strip_zeros: bool, signed: bool) -> String {
        if !value.is_finite() {
            let sign = if signed && value > 0.0 { "+" } else { "" };
            return format!("{sign}{}{}", non_finite_text(value), self.suffix);
        }
        let mut digits = match self.places {
            None => format!("{:.0}", value.trunc()),
            Some(places) => format!("{value:.places$}"),
        };
        if digits == "-0" {
            "0".clone_into(&mut digits);
        }
        if strip_zeros && digits.contains('.') {
            let stripped = digits.trim_end_matches('0').trim_end_matches('.').len();
            digits.truncate(stripped);
        }
        let sign = if signed && !digits.starts_with('-') {
            "+"
        } else {
            ""
        };
        format!("{sign}{}{}", group_thousands(&digits), self.suffix)
    }
}

/// The text of upstream's `LuaJIT` `string.format` for a value that is not finite. A `%d` format
/// casts the value to an integer, which depends on the platform, so it takes the same text.
const fn non_finite_text(value: f64) -> &'static str {
    if value.is_nan() {
        "nan"
    } else if value > 0.0 {
        "inf"
    } else {
        "-inf"
    }
}

/// Puts separators between the thousands of a number in decimal digits.
#[must_use]
pub fn group_thousands(number: &str) -> String {
    let (sign, rest) = number
        .strip_prefix('-')
        .map_or(("", number), |rest| ("-", rest));
    let (integer, fraction) = rest
        .find('.')
        .map_or((rest, ""), |point| rest.split_at(point));
    let mut grouped = String::with_capacity(number.len() + integer.len() / 3);
    for (index, digit) in integer.chars().enumerate() {
        if index > 0 && (integer.len() - index).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(digit);
    }
    format!("{sign}{grouped}{fraction}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn format(spec: &str, value: f64, strip_zeros: bool) -> Result<String, String> {
        Ok(NumberFormat::try_from(spec.to_owned())?.format(value, strip_zeros))
    }

    #[test]
    fn formats_like_lua() -> Result<(), String> {
        for (spec, value, want) in [
            ("d", 1_234_567.9, "1,234,567"),
            ("d%%", -12.9, "-12%"),
            (".1f", 1234.25, "1,234.2"),
            (".2fs", 0.5, "0.50s"),
            (".0f%%", 99.5, "100%"),
            ("+.1f%%", 12.0, "+12.0%"),
            ("+d%%", -20.0, "-20%"),
            ("d", -0.4, "0"),
            // `LuaJIT` 2.1 in the upstream image: `string.format("%+.1f", 0/0)` is `nan`.
            (".0f", f64::INFINITY, "inf"),
            ("+.0f", f64::NEG_INFINITY, "-inf"),
            ("+.1f", f64::NAN, "nan"),
            (".1f", 999.0, "999.0"),
        ] {
            assert_eq!(format(spec, value, false)?, want, "{spec} {value}");
        }
        Ok(())
    }

    #[test]
    fn strips_zeros_of_the_fraction_only() -> Result<(), String> {
        assert_eq!(format(".2f", 1200.5, true)?, "1,200.5");
        assert_eq!(format(".2f%%", 5.0, true)?, "5%");
        assert_eq!(format("d", 100.0, true)?, "100");
        assert_eq!(format(".0f", 100.0, true)?, "100");
        Ok(())
    }

    #[test]
    fn a_change_has_a_sign() -> Result<(), String> {
        let format = NumberFormat::try_from("d%%".to_owned())?;
        assert_eq!(format.format_change(5.0, true), "+5%");
        assert_eq!(format.format_change(-5.0, true), "-5%");
        assert_eq!(format.format_change(f64::INFINITY, true), "+inf%");
        assert_eq!(format.format_change(f64::NEG_INFINITY, true), "-inf%");
        assert_eq!(format.format_change(f64::NAN, true), "nan%");
        Ok(())
    }

    #[test]
    fn rejects_an_unknown_format() {
        assert!(NumberFormat::try_from("x".to_owned()).is_err());
        assert!(NumberFormat::try_from(".f".to_owned()).is_err());
    }
}
