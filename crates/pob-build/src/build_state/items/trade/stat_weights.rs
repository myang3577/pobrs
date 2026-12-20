//! The stats that rate an item for the trade search, and their weights (`statSortSelectionList`
//! of `TradeQuery.lua` and `TradeQueryGenerator.WeightedRatioOutputs`).

use pob_core::MINION_STAT_PREFIX;

use crate::UnifiedCalcOutput;

/// The highest ratio of a stat to its value before the change (`data.misc.maxStatIncrease`).
const MAX_STAT_INCREASE: f64 = 2.0;

/// A stat of the calculation output with its weight in the rating of an item.
#[derive(Debug, Clone, PartialEq)]
pub struct TradeStatWeight {
    /// Key of the stat in the output, such as `FullDPS`, or `Minion` and the key, such as
    /// `MinionLife`.
    pub stat: String,
    /// Weight of the stat. Upstream allows 0.01 to 1.
    pub weight: f64,
}

/// The stats that upstream rates items by: full DPS with weight 1 and the effective hit pool
/// with weight 0.5.
#[must_use]
pub fn default_trade_stat_weights() -> Vec<TradeStatWeight> {
    vec![
        TradeStatWeight {
            stat: "FullDPS".to_owned(),
            weight: 1.0,
        },
        TradeStatWeight {
            stat: "TotalEHP".to_owned(),
            weight: 0.5,
        },
    ]
}

/// Whether a lower value of `stat` is better, such as the damage taken from a hit.
fn lower_is_better(stat: &str) -> bool {
    stat.ends_with("TakenHit")
}

/// The value of `stat` in `output`, without the sign change of stats where lower is better
/// (`powerStatList.GetFromOutput` with `skipTransform`). Damage stats add the damage of the
/// minion; `Minion` stats read the minion only.
pub(super) fn power_stat_value(output: &UnifiedCalcOutput, stat: &str) -> f64 {
    let value = |key: &str| output.stat(key).unwrap_or(0.0);
    let minion = |key: &str| value(&format!("{MINION_STAT_PREFIX}{key}"));
    if stat == "FullDPS" {
        return output
            .stat(stat)
            .unwrap_or_else(|| value("CombinedDPS") + minion("CombinedDPS"));
    }
    if let Some(minion_stat) = stat.strip_prefix("Minion") {
        return minion(minion_stat);
    }
    if stat == "AverageDamage" || stat == "TotalDot" || stat.contains("DPS") {
        return value(stat) + minion(stat);
    }
    value(stat)
}

/// The ratio of the sum of `stats` in `new` to the sum in `base`, at most
/// [`MAX_STAT_INCREASE`].
fn ratio_of_sums(base: &UnifiedCalcOutput, new: &UnifiedCalcOutput, stats: &[&str]) -> f64 {
    let sum = |output| {
        stats
            .iter()
            .map(|stat| power_stat_value(output, stat))
            .sum::<f64>()
    };
    let (base_sum, new_sum) = (sum(base), sum(new));
    if base_sum == f64::INFINITY {
        0.0
    } else if new_sum == f64::INFINITY {
        MAX_STAT_INCREASE
    } else {
        let divisor = if base_sum == 0.0 { 1.0 } else { base_sum };
        (new_sum / divisor).min(MAX_STAT_INCREASE)
    }
}

/// The ratio of one weighted stat in `new` to `base`, negative for a stat where lower is better.
/// Full DPS reads hit, damage over time, and combined DPS when an output has no full DPS.
fn stat_ratio(base: &UnifiedCalcOutput, new: &UnifiedCalcOutput, stat: &str) -> f64 {
    let full_dps_missing =
        stat == "FullDPS" && (base.stat("FullDPS").is_none() || new.stat("FullDPS").is_none());
    let ratio = if full_dps_missing {
        ratio_of_sums(base, new, &["TotalDPS", "TotalDotDPS", "CombinedDPS"])
    } else {
        ratio_of_sums(base, new, &[stat])
    };
    if lower_is_better(stat) { -ratio } else { ratio }
}

/// The weighted sum of the ratios of the stats of `new` to `base` (`WeightedRatioOutputs`).
pub(super) fn weighted_ratio(
    base: &UnifiedCalcOutput,
    new: &UnifiedCalcOutput,
    weights: &[TradeStatWeight],
) -> f64 {
    weights
        .iter()
        .map(|weight| stat_ratio(base, new, &weight.stat) * weight.weight)
        .sum()
}

/// The change of one weighted stat of an item.
#[derive(Debug, Clone, PartialEq)]
pub struct TradeStatChange {
    /// Key of the stat.
    pub stat: String,
    /// Change of the stat in percent. A stat where lower is better has the opposite sign.
    pub percent: f64,
    /// Weight of the stat.
    pub weight: f64,
}

/// The ratio of the stat values for the percent change of a stat (`getTradeStatRatio`). Unlike
/// the weighted ratio, no change is 1 when both values are 0 or infinite.
fn change_ratio(base: &UnifiedCalcOutput, new: &UnifiedCalcOutput, stat: &str) -> f64 {
    let full_dps_missing =
        stat == "FullDPS" && (base.stat("FullDPS").is_none() || new.stat("FullDPS").is_none());
    let value = |output| {
        if full_dps_missing {
            ["TotalDPS", "TotalDotDPS", "CombinedDPS"]
                .iter()
                .map(|stat| power_stat_value(output, stat))
                .sum()
        } else {
            power_stat_value(output, stat)
        }
    };
    let (before, after) = (value(base), value(new));
    if before == f64::INFINITY {
        return if after == f64::INFINITY { 1.0 } else { 0.0 };
    }
    if after == f64::INFINITY {
        return MAX_STAT_INCREASE;
    }
    if before == 0.0 {
        return match after {
            0.0 => 1.0,
            after if after > 0.0 => MAX_STAT_INCREASE,
            _ => 0.0,
        };
    }
    (after / before).min(MAX_STAT_INCREASE)
}

/// The percent change of each weighted stat from `base` to `new` (`ComputeStatDetails`).
pub(super) fn stat_changes(
    base: &UnifiedCalcOutput,
    new: &UnifiedCalcOutput,
    weights: &[TradeStatWeight],
) -> Vec<TradeStatChange> {
    weights
        .iter()
        .map(|weight| {
            let ratio = change_ratio(base, new, &weight.stat);
            // The sign change of a stat where lower is better keeps the change at 0 for 1.
            let percent = if lower_is_better(&weight.stat) {
                (1.0 - ratio) * 100.0
            } else {
                (ratio - 1.0) * 100.0
            };
            TradeStatChange {
                stat: weight.stat.clone(),
                percent,
                weight: weight.weight,
            }
        })
        .collect()
}

/// The weighted mean of the percent changes (`GetResultScorePercent`), or `None` without weights.
#[must_use]
pub fn score_percent(changes: &[TradeStatChange]) -> Option<f64> {
    let total: f64 = changes.iter().map(|change| change.weight).sum();
    let score: f64 = changes
        .iter()
        .map(|change| change.percent * change.weight)
        .sum();
    (total > 0.0).then(|| score / total)
}
