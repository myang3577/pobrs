//! Stat value transform functions for `.csd` formatting, matching upstream `Export/statdesc.lua`.

use pob_core::Game;

use super::csd::SpecialOp;
use super::csd_format::{FormatterLookups, NumFmt, Val, lua_round};

/// Applies one transform directive (`negate`, `divide_by_one_hundred`, etc.) to `vals`.
pub(in crate::extract) fn apply_op(
    game: Game,
    op: &SpecialOp,
    vals: &mut [Val],
    lookups: &FormatterLookups,
) {
    let Some(idx) = op.stat_index.and_then(|one_based| one_based.checked_sub(1)) else {
        return;
    };
    let Some(slot) = vals.get_mut(idx) else {
        return;
    };
    let Val::Num { min, max, fmt } = slot else {
        return;
    };
    if apply_divide_op(game, &op.key, min, max, fmt)
        || apply_time_op(game, &op.key, min, max, fmt)
        || apply_scale_op(&op.key, min, max, fmt)
    {
        return;
    }
    apply_lookup_op(game, &op.key, slot, lookups);
}

fn apply_divide_op(game: Game, key: &str, min: &mut f64, max: &mut f64, fmt: &mut NumFmt) -> bool {
    match key {
        "divide_by_two_0dp" => div_0dp(game, min, max, 2.0),
        "divide_by_three" => {
            *min /= 3.0;
            *max = *min;
            *fmt = NumFmt::General;
        }
        "divide_by_four" => {
            *min /= 4.0;
            *max = if game == Game::Poe2 { *min } else { *max / 4.0 };
            *fmt = NumFmt::General;
        }
        "divide_by_five" => div_general(min, max, fmt, 5.0),
        "divide_by_six" => div_general(min, max, fmt, 6.0),
        "divide_by_ten_0dp" => div_0dp(game, min, max, 10.0),
        "divide_by_ten_1dp" | "divide_by_ten_1dp_if_required" => div_dp(min, max, fmt, 10.0, 1),
        "divide_by_twelve" => div_general(min, max, fmt, 12.0),
        "divide_by_fifteen_0dp" => div_0dp(game, min, max, 15.0),
        "divide_by_twenty" => div_general(min, max, fmt, 20.0),
        "divide_by_twenty_then_double_0dp" => {
            *min = lua_round(*min / 20.0, None) * 2.0;
            *max = lua_round(*max / 20.0, None) * 2.0;
        }
        "divide_by_fifty" => div_general(min, max, fmt, 50.0),
        "divide_by_one_hundred" => div_general(min, max, fmt, 100.0),
        "divide_by_one_hundred_0dp" => {
            *min = lua_round(*min / 100.0, None);
            *max = lua_round(*max / 100.0, None);
            *fmt = NumFmt::General;
        }
        "divide_by_one_hundred_1dp" => div_dp(min, max, fmt, 100.0, 1),
        "divide_by_one_hundred_2dp" | "divide_by_one_hundred_2dp_if_required" => {
            div_dp(min, max, fmt, 100.0, 2);
        }
        "divide_by_one_hundred_and_negate" => {
            *min = -*min / 100.0;
            *max = -*max / 100.0;
            *fmt = NumFmt::General;
        }
        "divide_by_one_thousand" => {
            if game == Game::Poe1 {
                div_dp(min, max, fmt, 1000.0, 1);
            } else {
                div_general(min, max, fmt, 1000.0);
            }
        }
        "divide_by_ten_thousand_1dp" => div_dp(min, max, fmt, 10_000.0, 1),
        _ => return false,
    }
    true
}

fn apply_time_op(game: Game, key: &str, min: &mut f64, max: &mut f64, fmt: &mut NumFmt) -> bool {
    match key {
        "per_minute_to_per_second" => {
            if game == Game::Poe1 {
                div_dp(min, max, fmt, 60.0, 1);
            } else {
                div_general(min, max, fmt, 60.0);
            }
        }
        "permyriad_per_minute_to_%_per_second" => div_dp(min, max, fmt, 6000.0, 1),
        "per_minute_to_per_second_0dp" => div_0dp(game, min, max, 60.0),
        "per_minute_to_per_second_1dp" => div_dp(min, max, fmt, 60.0, 1),
        "per_minute_to_per_second_2dp" | "per_minute_to_per_second_2dp_if_required" => {
            div_dp(min, max, fmt, 60.0, 2);
        }
        "milliseconds_to_seconds" => div_general(min, max, fmt, 1000.0),
        "milliseconds_to_seconds_halved" => div_general(min, max, fmt, 2000.0),
        "milliseconds_to_seconds_0dp" => div_0dp(game, min, max, 1000.0),
        "milliseconds_to_seconds_1dp" => div_dp(min, max, fmt, 1000.0, 1),
        "milliseconds_to_seconds_2dp" | "milliseconds_to_seconds_2dp_if_required" => {
            div_dp(min, max, fmt, 1000.0, 2);
        }
        "deciseconds_to_seconds" => {
            *min /= 10.0;
            *max /= 10.0;
            *fmt = if game == Game::Poe2 {
                NumFmt::TwoPlaces
            } else {
                NumFmt::General
            };
        }
        "locations_to_metres" => div_general(min, max, fmt, 10.0),
        _ => return false,
    }
    true
}

fn apply_scale_op(key: &str, min: &mut f64, max: &mut f64, fmt: &mut NumFmt) -> bool {
    match key {
        "negate" => (*min, *max) = (-*max, -*min),
        "invert_chance" => (*min, *max) = (100.0 - *max, 100.0 - *min),
        "negate_and_double" => (*min, *max) = (-2.0 * *max, -2.0 * *min),
        "passive_hash" => {
            if *min < 0.0 {
                *min += 65_536.0;
                *max += 65_536.0;
            }
        }
        "30%_of_value" => mul_both(min, max, 0.3),
        "60%_of_value" => mul_both(min, max, 0.6),
        "times_one_point_five" => mul_both(min, max, 1.5),
        "double" => mul_both(min, max, 2.0),
        "multiply_by_four" => mul_both(min, max, 4.0),
        "multiply_by_four_and_negate" => mul_both(min, max, -4.0),
        "multiply_by_ten" => mul_both(min, max, 10.0),
        "times_twenty" => mul_both(min, max, 20.0),
        "multiply_by_one_hundred" => mul_both(min, max, 100.0),
        "plus_two_hundred" => {
            *min += 200.0;
            *max += 200.0;
        }
        "multiplicative_damage_modifier" => {
            *min += 100.0;
            *max += 100.0;
        }
        "multiplicative_permyriad_damage_modifier" => {
            *min = 100.0 + (*min / 100.0);
            *max = 100.0 + (*max / 100.0);
            *fmt = NumFmt::General;
        }
        "one_hundred_divide_by_value" => {
            *min = lua_round(100.0 / *min, Some(2));
            *max = lua_round(100.0 / *max, Some(2));
            *fmt = NumFmt::General;
        }
        _ => return false,
    }
    true
}

fn apply_lookup_op(game: Game, key: &str, slot: &mut Val, lookups: &FormatterLookups) {
    let Val::Num { min, max, .. } = *slot else {
        return;
    };
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "stat value is a 1-based lookup index"
    )]
    let index = (min as usize).saturating_sub(1);
    if key == "mod_value_to_item_class" {
        if let Some(name) = lookups.item_classes.get(index) {
            *slot = Val::Text(name.clone());
        }
        return;
    }
    if game == Game::Poe1
        && let Some(names) = lookups.poe1_formatters.get(key)
        && let Some(name) = names.get(index)
    {
        *slot = Val::Text(name.clone());
    }
    if game == Game::Poe2
        && min.total_cmp(&max).is_eq()
        && let Some(names) = lookups.poe2_formatters.get(key)
    {
        for (value, name) in names {
            if min.total_cmp(&f64::from(*value)).is_eq() {
                *slot = Val::Text(name.clone());
                break;
            }
        }
    }
}

fn div_0dp(game: Game, min: &mut f64, max: &mut f64, divisor: f64) {
    if game == Game::Poe2 {
        *min = lua_round(*min / divisor, None);
        *max = lua_round(*max / divisor, None);
    } else {
        *min /= divisor;
        *max /= divisor;
    }
}

fn div_general(min: &mut f64, max: &mut f64, fmt: &mut NumFmt, divisor: f64) {
    *min /= divisor;
    *max /= divisor;
    *fmt = NumFmt::General;
}

fn div_dp(min: &mut f64, max: &mut f64, fmt: &mut NumFmt, divisor: f64, places: i32) {
    *min = lua_round(*min / divisor, Some(places));
    *max = lua_round(*max / divisor, Some(places));
    *fmt = NumFmt::General;
}

fn mul_both(min: &mut f64, max: &mut f64, factor: f64) {
    *min *= factor;
    *max *= factor;
}
