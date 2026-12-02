//! Scaling of a modifier for `scale_add_list` (`PoB` `ModStore:ScaleAddMod`).

use super::tags::ModTag;
use super::types::{Mod, ModValue};

/// Decimal places kept when a fractional value is scaled (`PoB` `data.defaultHighPrecision`).
const DEFAULT_HIGH_PRECISION: i32 = 1;

/// Rounds half up to `decimals` places (`PoB` `round`).
pub(crate) fn round_places(value: f64, decimals: i32) -> f64 {
    let power = 10_f64.powi(decimals);
    (value * power + 0.5).floor() / power
}

/// Returns a copy of `m` with its numeric value scaled by `scale`.
///
/// Whole values scale to whole values (rounded to 2 places, then truncated). Fractional
/// values keep one decimal place. Scale 1 and unscalable modifiers return an unchanged copy.
pub(crate) fn scale_mod(m: &Mod, scale: f64) -> Mod {
    let unscalable = m.tags.iter().any(|tag| matches!(tag, ModTag::Unscalable));
    let mut scaled = m.clone();
    if unscalable || (scale - 1.0).abs() < f64::EPSILON {
        return scaled;
    }
    if let ModValue::Number(n) = &mut scaled.value {
        *n = scale_number(*n, scale);
    }
    scaled
}

/// Scales one number with `PoB`'s precision rules.
fn scale_number(value: f64, scale: f64) -> f64 {
    if value.fract().abs() <= 0.0 {
        round_places(value * scale, 2).trunc()
    } else {
        let power = 10_f64.powi(DEFAULT_HIGH_PRECISION);
        (value * scale * power).floor() / power
    }
}
