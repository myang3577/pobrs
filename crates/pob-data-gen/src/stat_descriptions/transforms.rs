//! The value functions that both games define the same way (`StatDescriber.lua`, `applySpecial`),
//! and the rounding functions of upstream `Common.lua`.

use super::{NumberFormat, StatValue};

/// Upstream `round(value, places)`.
#[must_use]
pub fn round_places(value: f64, places: i32) -> f64 {
    let scale = 10_f64.powi(places);
    (value * scale + 0.5).floor() / scale
}

/// Upstream `floor(value, places)`.
#[must_use]
pub fn floor_places(value: f64, places: i32) -> f64 {
    let scale = 10_f64.powi(places);
    (value * scale + 0.0001).floor() / scale
}

/// A value function that divides by `divisor`, rounds to `places` when it has them, and shows the
/// number in `%g`.
fn divide(value: &mut StatValue, divisor: f64, places: Option<i32>) {
    value.map(Some(NumberFormat::General), |v| {
        places.map_or(v / divisor, |places| round_places(v / divisor, places))
    });
}

/// Applies the value function `name` when both games define it the same way. Returns `false` for
/// another function.
pub fn apply_common_transform(name: &str, value: &mut StatValue) -> bool {
    match name {
        "negate" => value.map(None, |v| -v),
        "invert_chance" => value.map(None, |v| 100.0 - v),
        "negate_and_double" => value.map(None, |v| -2.0 * v),
        "divide_by_four" => divide(value, 4.0, None),
        "divide_by_five" => divide(value, 5.0, None),
        "divide_by_six" => divide(value, 6.0, None),
        "divide_by_twelve" => divide(value, 12.0, None),
        "divide_by_twenty" => divide(value, 20.0, None),
        "divide_by_one_hundred" => divide(value, 100.0, None),
        "divide_by_one_thousand" | "milliseconds_to_seconds" => divide(value, 1000.0, None),
        "divide_by_ten_1dp" | "divide_by_ten_1dp_if_required" => divide(value, 10.0, Some(1)),
        "divide_by_one_hundred_1dp" => divide(value, 100.0, Some(1)),
        "divide_by_one_hundred_2dp" | "divide_by_one_hundred_2dp_if_required" => {
            divide(value, 100.0, Some(2));
        }
        "per_minute_to_per_second_1dp" => divide(value, 60.0, Some(1)),
        "per_minute_to_per_second_2dp" | "per_minute_to_per_second_2dp_if_required" => {
            divide(value, 60.0, Some(2));
        }
        "milliseconds_to_seconds_1dp" => divide(value, 1000.0, Some(1)),
        "milliseconds_to_seconds_2dp" | "milliseconds_to_seconds_2dp_if_required" => {
            divide(value, 1000.0, Some(2));
        }
        "divide_by_twenty_then_double_0dp" => {
            value.map(None, |v| round_places(v / 20.0, 0) * 2.0);
        }
        "30%_of_value" => value.map(None, |v| v * 0.3),
        "60%_of_value" => value.map(None, |v| v * 0.6),
        "multiplicative_damage_modifier" => value.map(None, |v| 100.0 + v),
        "times_one_point_five" => value.map(None, |v| v * 1.5),
        "double" => value.map(None, |v| v * 2.0),
        "multiply_by_four" => value.map(None, |v| v * 4.0),
        "times_twenty" => value.map(None, |v| v * 20.0),
        "plus_two_hundred" => value.map(None, |v| v + 200.0),
        _ => return false,
    }
    true
}
