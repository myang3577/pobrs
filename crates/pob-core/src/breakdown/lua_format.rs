//! Number formats of Lua `string.format` and `tostring`, for breakdown and tooltip text.

use pob_format::localize_number;

/// Lua's `a ~= b` for numbers.
#[must_use]
pub fn ne(a: f64, b: f64) -> bool {
    a.partial_cmp(&b) != Some(std::cmp::Ordering::Equal)
}

/// `%d`: the number without its fraction. Like the conversion of `LuaJIT` on arm64, a number out
/// of the range of a 64-bit integer saturates, and NaN is 0.
#[must_use]
pub fn d(value: f64) -> String {
    const LIMIT: f64 = 9_223_372_036_854_775_808.0;
    let text = if value.is_nan() {
        "0".to_owned()
    } else if value >= LIMIT {
        i64::MAX.to_string()
    } else if value <= -LIMIT {
        i64::MIN.to_string()
    } else {
        format!("{}", value.trunc()).replace("-0", "0")
    };
    localize_number(&text)
}

/// `%.<places>f`.
#[must_use]
pub fn f(value: f64, places: usize) -> String {
    if value.is_finite() {
        localize_number(&format!("{value:.places$}"))
    } else {
        special(value)
    }
}

/// `%g`: 6 significant digits.
#[must_use]
pub fn g(value: f64) -> String {
    general(value, 6)
}

/// `tostring` and `..` of a number: 14 significant digits.
#[must_use]
pub fn num(value: f64) -> String {
    general(value, 14)
}

/// `%.<precision>g`.
#[must_use]
pub fn general(value: f64, precision: usize) -> String {
    if !value.is_finite() {
        return special(value);
    }
    if value == 0.0 {
        return if value.is_sign_negative() { "-0" } else { "0" }.to_owned();
    }
    let precision = precision.max(1);
    let scientific = format!("{value:.*e}", precision - 1);
    let (mantissa, exponent) = scientific.split_once('e').unwrap_or((&scientific, "0"));
    let exponent: i32 = exponent.parse().unwrap_or(0);
    let max = i32::try_from(precision).unwrap_or(i32::MAX);
    let text = if exponent < -4 || exponent >= max {
        let sign = if exponent < 0 { '-' } else { '+' };
        format!(
            "{}e{sign}{:02}",
            trim_fraction(mantissa),
            exponent.unsigned_abs()
        )
    } else {
        let places = usize::try_from(max - 1 - exponent).unwrap_or(0);
        trim_fraction(&format!("{value:.places$}")).to_owned()
    };
    localize_number(&text)
}

fn trim_fraction(text: &str) -> &str {
    if text.contains('.') {
        text.trim_end_matches('0').trim_end_matches('.')
    } else {
        text
    }
}

fn special(value: f64) -> String {
    if value.is_nan() {
        "nan".to_owned()
    } else if value > 0.0 {
        "inf".to_owned()
    } else {
        "-inf".to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::{d, f, g, num};

    // LuaJIT 2.1 values with the fixed locale’s separators.
    #[test]
    fn formats_like_luajit() {
        assert_eq!(d(3.7), "3");
        assert_eq!(d(-3.7), "-3");
        assert_eq!(d(-0.2), "0");
        assert_eq!(d(1e10), "10,000,000,000");
        assert_eq!(d(f64::INFINITY), "9,223,372,036,854,775,807");
        assert_eq!(d(f64::NEG_INFINITY), "-9,223,372,036,854,775,808");
        assert_eq!(d(f64::NAN), "0");
        assert_eq!(g(0.1 + 0.2), "0.3");
        assert_eq!(g(1_234_567.0), "1.23457e+06");
        assert_eq!(g(100.0), "100");
        assert_eq!(g(1e-5), "1e-05");
        assert_eq!(f(2.675, 2), "2.67");
        assert_eq!(f(0.125, 2), "0.12");
        assert_eq!(num(1.0 / 3.0), "0.33333333333333");
        assert_eq!(num(5.0), "5");
        assert_eq!(num(1e15), "1e+15");
        assert_eq!(num(2_f64.powi(53)), "9.007199254741e+15");
    }
}
