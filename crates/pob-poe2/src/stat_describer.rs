//! The value functions of `PoE` 2 stat descriptions (`Modules/StatDescriber.lua`, `applySpecial`)
//! that differ from those of `PoE` 1.

use std::collections::BTreeMap;

use pob_data_gen::game_data::GameDataBundle;
use pob_data_gen::stat_descriptions::{
    DescribeOptions, NumberFormat::General, NumberFormat::TwoPlaces, StatLine, StatSeries,
    StatValue, apply_common_transform, floor_places, round_places,
};

/// Applies the value function `name` to `value`. An unknown function changes nothing, and so does
/// `mod_value_to_item_class`, which needs item classes that no skill stat uses.
fn transform(name: &str, value: &mut StatValue) {
    let general = Some(General);
    match name {
        "divide_by_two_0dp" => value.map(None, |v| round_places(v / 2.0, 0)),
        "divide_by_three" => value.map(general, |v| v / 3.0),
        "divide_by_ten_0dp" => value.map(None, |v| round_places(v / 10.0, 0)),
        "divide_by_fifteen_0dp" => value.map(None, |v| round_places(v / 15.0, 0)),
        "divide_by_fifty" => value.map(general, |v| v / 50.0),
        "divide_by_one_hundred_0dp" => value.map(general, |v| round_places(v / 100.0, 0)),
        "divide_by_one_hundred_and_negate" => value.map(general, |v| -v / 100.0),
        "divide_by_ten_thousand_1dp" => value.map(general, |v| round_places(v / 10000.0, 1)),
        "per_minute_to_per_second" => value.map(general, |v| floor_places(v / 60.0, 1)),
        "per_minute_to_per_second_0dp" => value.map(None, |v| round_places(v / 60.0, 0)),
        "milliseconds_to_seconds_halved" => value.map(general, |v| v / 1000.0 / 2.0),
        "milliseconds_to_seconds_0dp" => value.map(None, |v| round_places(v / 1000.0, 0)),
        "deciseconds_to_seconds" => value.map(Some(TwoPlaces), |v| v / 10.0),
        "one_hundred_divide_by_value" => value.map(general, |v| round_places(100.0 / v, 2)),
        "multiplicative_permyriad_damage_modifier" => value.map(general, |v| 100.0 + v / 100.0),
        "multiply_by_four_and_negate" => value.map(None, |v| -v * 4.0),
        "multiply_by_ten" => value.map(None, |v| v * 10.0),
        "multiply_by_one_hundred" => value.map(None, |v| v * 100.0),
        "subtract_one" => value.map(None, |v| v - 1.0),
        "add_one" => value.map(None, |v| v + 1.0),
        _ => {
            apply_common_transform(name, value);
        }
    }
}

/// Describes `stats` with the scope `scope` (upstream `describeStats`). `quality` lets the
/// variants for gem quality match.
#[must_use]
pub fn describe_stats(
    data: &GameDataBundle,
    stats: &BTreeMap<String, f64>,
    scope: &str,
    quality: bool,
) -> Vec<StatLine> {
    data.stat_descriptions.describe(
        stats,
        scope,
        DescribeOptions {
            quality,
            ruthless: false,
        },
        transform,
    )
}

/// Describes the stats that vary across `levels` in `scope`, using the same value transforms as
/// [`describe_stats`].
#[must_use]
pub fn describe_stat_series(
    data: &GameDataBundle,
    levels: &[BTreeMap<String, f64>],
    scope: &str,
    quality: bool,
) -> Vec<StatSeries> {
    data.stat_descriptions.describe_series(
        levels,
        scope,
        DescribeOptions {
            quality,
            ruthless: false,
        },
        transform,
    )
}

#[cfg(test)]
mod tests {
    use pob_data_gen::stat_descriptions::{NumberFormat, StatValue};

    use super::transform;

    fn apply(name: &str, value: f64) -> StatValue {
        let mut value = StatValue::Number(value, NumberFormat::Integer);
        transform(name, &mut value);
        value
    }

    #[test]
    fn applies_upstream_value_functions() {
        let integer = |v| StatValue::Number(v, NumberFormat::Integer);
        let general = |v| StatValue::Number(v, NumberFormat::General);
        assert_eq!(apply("divide_by_two_0dp", 5.0), integer(3.0));
        assert_eq!(apply("per_minute_to_per_second", 100.0), general(1.6));
        let seconds = StatValue::Number(1.5, NumberFormat::TwoPlaces);
        assert_eq!(apply("deciseconds_to_seconds", 15.0), seconds);
        assert_eq!(apply("negate", 3.0), integer(-3.0));
        assert_eq!(apply("add_one", 3.0), integer(4.0));
        assert_eq!(apply("subtract_one", 3.0), integer(2.0));
        assert_eq!(apply("mod_value_to_item_class", 3.0), integer(3.0));
    }
}
