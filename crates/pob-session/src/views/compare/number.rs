//! Numbers of the Compare tab: grouped with commas, and signed changes with their percentage.

use super::summary::StatChange;
use crate::views::DeltaDirection;

/// From this size a change shows as a whole number.
const WHOLE_NUMBER_FROM: f64 = 100.0;

/// `value` (not negative) with `digits` fraction digits, rounded on its exact decimal value as
/// browsers round. A value exactly halfway rounds away from zero.
fn rounded_text(value: f64, digits: usize) -> String {
    let factor = 10_f64.powi(i32::try_from(digits).unwrap_or(0));
    let scaled = value * factor;
    if (scaled - scaled.trunc() - 0.5).abs() < f64::EPSILON {
        format!("{:.digits$}", scaled.round() / factor)
    } else {
        format!("{value:.digits$}")
    }
}

/// `value` with at most `digits` fraction digits, without trailing zeros, and with commas between
/// the thousands of its whole part, for example `-12,345.5`. Halves round away from zero.
#[must_use]
pub fn grouped_number(value: f64, digits: usize) -> String {
    let fixed = rounded_text(value.abs(), digits);
    let rounded_to_zero = fixed.trim_matches(|c| c == '0' || c == '.').is_empty();
    let (whole, fraction) = fixed.split_once('.').unwrap_or((&fixed, ""));
    let fraction = fraction.trim_end_matches('0');
    let mut text = String::with_capacity(fixed.len() + whole.len() / 3 + 1);
    if value < 0.0 && !rounded_to_zero {
        text.push('-');
    }
    for (index, digit) in whole.chars().enumerate() {
        if index > 0 && (whole.len() - index).is_multiple_of(3) {
            text.push(',');
        }
        text.push(digit);
    }
    if !fraction.is_empty() {
        text.push('.');
        text.push_str(fraction);
    }
    text
}

const fn sign_of(value: f64) -> char {
    if value < 0.0 { '-' } else { '+' }
}

/// The signed change from `baseline` to `current`, for example `+124 (+4.2%)`. `None` when the
/// change is not finite or rounds to 0, which is float noise. The percentage is of the baseline
/// and shows only when the baseline is not 0.
#[must_use]
pub fn signed_change(current: f64, baseline: f64) -> Option<StatChange> {
    let delta = current - baseline;
    if !delta.is_finite() {
        return None;
    }
    let digits = if delta.abs() >= WHOLE_NUMBER_FROM {
        0
    } else {
        2
    };
    let magnitude = grouped_number(delta.abs(), digits);
    if magnitude.replace(',', "").parse::<f64>() == Ok(0.0) {
        return None;
    }
    let percent = if baseline == 0.0 {
        String::new()
    } else {
        let percent = delta / baseline.abs() * 100.0;
        format!(
            " ({}{}%)",
            sign_of(percent),
            grouped_number(percent.abs(), 1)
        )
    };
    let direction = if delta < 0.0 {
        DeltaDirection::Negative
    } else {
        DeltaDirection::Positive
    };
    Some(StatChange {
        text: format!("{}{magnitude}{percent}", sign_of(delta)),
        direction,
    })
}

#[cfg(test)]
mod tests {
    use super::{grouped_number, signed_change};
    use crate::views::DeltaDirection;

    #[test]
    fn groups_thousands_and_drops_trailing_zeros() {
        assert_eq!(grouped_number(1_234_567.0, 0), "1,234,567");
        assert_eq!(grouped_number(-12_345.5, 2), "-12,345.5");
        assert_eq!(grouped_number(0.125, 2), "0.13");
        assert_eq!(grouped_number(999.996, 2), "1,000");
        assert_eq!(grouped_number(-0.001, 2), "0");
        assert_eq!(grouped_number(121.649_999, 1), "121.6");
    }

    #[test]
    fn a_change_has_its_sign_size_and_percentage() {
        let change = |current, baseline| {
            signed_change(current, baseline).map(|change| (change.text, change.direction))
        };
        assert_eq!(
            change(1_320.0, 1_200.0),
            Some(("+120 (+10%)".to_owned(), DeltaDirection::Positive))
        );
        assert_eq!(
            change(1.5, 2.0),
            Some(("-0.5 (-25%)".to_owned(), DeltaDirection::Negative))
        );
        assert_eq!(
            change(30.0, 0.0),
            Some(("+30".to_owned(), DeltaDirection::Positive))
        );
        assert_eq!(
            change(5.0, 5.001),
            None,
            "a change that rounds to 0 is noise"
        );
        assert_eq!(change(f64::INFINITY, 5.0), None);
    }
}
