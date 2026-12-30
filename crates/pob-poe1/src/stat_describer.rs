//! The value functions of `PoE` 1 stat descriptions (`Modules/StatDescriber.lua`, `applySpecial`)
//! that differ from those of `PoE` 2.

use std::collections::BTreeMap;

use pob_core::breakdown::lua_format;
use pob_data_gen::game_data::GameDataBundle;
use pob_data_gen::stat_descriptions::{
    DescribeOptions, NumberFormat::General, StatLine, StatSeries, StatValue,
    apply_common_transform, round_places,
};

/// The name of a value of a value name list, which starts at 1.
fn value_name(names: &[String], value: f64) -> Option<&String> {
    if value.fract() != 0.0 || value < 1.0 {
        return None;
    }
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a whole positive value"
    )]
    names.get(value as usize - 1)
}

/// Applies the value function `name` to `value`. An unknown function changes nothing.
fn transform(names: &BTreeMap<String, Vec<String>>, name: &str, value: &mut StatValue) {
    let general = Some(General);
    match name {
        "divide_by_two_0dp" => value.map(None, |v| v / 2.0),
        "divide_by_ten_0dp" => value.map(None, |v| v / 10.0),
        "divide_by_fifteen_0dp" => value.map(None, |v| v / 15.0),
        "divide_by_one_hundred_and_negate" => {
            value.map(general, |v| -round_places(v / 100.0, 1));
        }
        "per_minute_to_per_second" => value.map(general, |v| round_places(v / 60.0, 1)),
        "permyriad_per_minute_to_%_per_second" => {
            value.map(general, |v| round_places(v / 60.0 / 100.0, 1));
        }
        "per_minute_to_per_second_0dp" => value.map(None, |v| v / 60.0),
        "milliseconds_to_seconds_0dp" => value.map(None, |v| v / 1000.0),
        "deciseconds_to_seconds" | "locations_to_metres" => value.map(general, |v| v / 10.0),
        "multiplicative_permyriad_damage_modifier" => {
            value.map(general, |v| 100.0 + round_places(v / 100.0, 1));
        }
        // A support that no gem list has a name for shows as nothing.
        "display_indexable_non_active_support" => {
            let list = names.get(name).map_or(&[][..], Vec::as_slice);
            let text = value.number().and_then(|v| value_name(list, v));
            *value = StatValue::Text(text.cloned().unwrap_or_default());
        }
        _ if apply_common_transform(name, value) => {}
        _ => {
            if let (Some(list), Some(number)) = (names.get(name), value.number()) {
                let text = value_name(list, number).cloned();
                *value = StatValue::Text(text.unwrap_or_else(|| lua_format::num(number)));
            }
        }
    }
}

/// Describes `stats` with the scope `scope` (upstream `describeStats`). `options` controls gem
/// quality variant matching and Ruthless reminder wording.
#[must_use]
pub fn describe_stats(
    data: &GameDataBundle,
    stats: &BTreeMap<String, f64>,
    scope: &str,
    options: DescribeOptions,
) -> Vec<StatLine> {
    let descriptions = &data.stat_descriptions;
    descriptions.describe(stats, scope, options, |name, value| {
        transform(&descriptions.value_names, name, value);
    })
}

/// Describes the stats that vary across `levels` in `scope`, using the same value transforms as
/// [`describe_stats`].
#[must_use]
pub fn describe_stat_series(
    data: &GameDataBundle,
    levels: &[BTreeMap<String, f64>],
    scope: &str,
    options: DescribeOptions,
) -> Vec<StatSeries> {
    let descriptions = &data.stat_descriptions;
    descriptions.describe_series(levels, scope, options, |name, value| {
        transform(&descriptions.value_names, name, value);
    })
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use pob_data_gen::stat_descriptions::{NumberFormat, StatValue};

    use super::transform;

    fn apply(name: &str, value: f64) -> StatValue {
        let names = BTreeMap::from([
            (
                "fishing_hook_type".to_owned(),
                vec!["Karui Stone Hook".to_owned()],
            ),
            (
                "display_indexable_non_active_support".to_owned(),
                vec!["Pierce".to_owned()],
            ),
        ]);
        let mut value = StatValue::Number(value, NumberFormat::Integer);
        transform(&names, name, &mut value);
        value
    }

    fn text(text: &str) -> StatValue {
        StatValue::Text(text.to_owned())
    }

    #[test]
    fn applies_upstream_value_functions() {
        let general = |v| StatValue::Number(v, NumberFormat::General);
        let integer = |v| StatValue::Number(v, NumberFormat::Integer);
        assert_eq!(apply("negate", 5.0), integer(-5.0));
        assert_eq!(apply("milliseconds_to_seconds_2dp", 1234.0), general(1.23));
        assert_eq!(apply("per_minute_to_per_second", 100.0), general(1.7));
        assert_eq!(apply("divide_by_two_0dp", 5.0), integer(2.5));
        assert_eq!(apply("unknown_function", 7.0), integer(7.0));
    }

    #[test]
    fn names_values_of_value_name_lists() {
        assert_eq!(apply("fishing_hook_type", 1.0), text("Karui Stone Hook"));
        assert_eq!(apply("fishing_hook_type", 9.0), text("9"));
        let support = "display_indexable_non_active_support";
        assert_eq!(apply(support, 1.0), text("Pierce"));
        assert_eq!(apply(support, 9.0), text(""));
    }
}
