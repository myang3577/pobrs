//! Values of a power stat in a calculation output, and the format of the power report.

use pob_core::MINION_STAT_PREFIX;
use pob_data_gen::display::{DisplayData, DisplayLine, NumberFormat};
use pob_format::localize_number;

use crate::UnifiedCalcOutput;

/// Prefix of the stats of the minion in `data.powerStatList`, such as `MinionLife`.
const POWER_MINION_PREFIX: &str = "Minion";

fn stat_or_zero(output: &UnifiedCalcOutput, key: &str) -> f64 {
    output.stat(key).unwrap_or(0.0)
}

fn minion_stat(output: &UnifiedCalcOutput, key: &str) -> f64 {
    stat_or_zero(output, &format!("{MINION_STAT_PREFIX}{key}"))
}

/// Value of the power stat `stat` in `output` (`data.powerStatList.GetFromOutput`). Damage adds
/// the damage of the minion, and a stat of damage taken is negative, so a higher value is better.
pub(in crate::build_state) fn stat_value(output: &UnifiedCalcOutput, stat: &str) -> f64 {
    let value = if stat == "FullDPS" {
        full_dps(output)
    } else if let Some(minion) = stat.strip_prefix(POWER_MINION_PREFIX) {
        minion_stat(output, minion)
    } else if stat == "AverageDamage" || stat == "TotalDot" || stat.contains("DPS") {
        stat_or_zero(output, stat) + minion_stat(output, stat)
    } else {
        stat_or_zero(output, stat)
    };
    // The `transform` of the `*TakenHit` entries and of their minion copies.
    if stat.ends_with("TakenHit") {
        -value
    } else {
        value
    }
}

/// Full DPS, or the player and minion damage together when no skill adds to Full DPS. Upstream
/// sets `FullDPS` only when `fullDPS.skills` has an entry, and each entry has a DPS above zero.
fn full_dps(output: &UnifiedCalcOutput) -> f64 {
    if output.full_dps_parts.is_empty() {
        stat_or_zero(output, "CombinedDPS") + minion_stat(output, "CombinedDPS")
    } else {
        stat_or_zero(output, "FullDPS")
    }
}

/// Offense and defense power of `with` against `base` (`CalcsTab:CalculateCombinedOffDefStat`).
pub(super) fn offense_defense(with: &UnifiedCalcOutput, base: &UnifiedCalcOutput) -> (f64, f64) {
    let gain = |key: &str| stat_or_zero(with, key) - stat_or_zero(base, key);
    let recoverable_es = |output: &UnifiedCalcOutput| {
        output
            .stat("EnergyShieldRecoveryCap")
            .unwrap_or_else(|| stat_or_zero(output, "EnergyShield"))
    };
    let defense = gain("LifeUnreserved") / stat_or_zero(base, "Life").max(3000.0)
        + gain("Armour") / stat_or_zero(base, "Armour").max(10000.0)
        + (recoverable_es(with) - recoverable_es(base)) / recoverable_es(base).max(3000.0)
        + gain("Evasion") / stat_or_zero(base, "Evasion").max(10000.0)
        + gain("LifeRegenRecovery") / 500.0
        + gain("EnergyShieldRegenRecovery") / 1000.0;
    let dps = |output: &UnifiedCalcOutput| {
        stat_or_zero(output, "CombinedDPS") + minion_stat(output, "CombinedDPS")
    };
    let base_dps = dps(base);
    ((dps(with) - base_dps) / base_dps, defense)
}

/// How the power report shows a stat: the format of its sidebar line (`BuildPowerReportList`).
#[derive(Debug, Clone)]
pub(super) struct StatFormat {
    /// `None` shows one decimal place.
    fmt: Option<NumberFormat>,
    /// `100` for a percentage or a modifier (`pc` or `mod`), else `1`.
    pub(super) factor: f64,
    pub(super) lower_is_better: bool,
}

impl StatFormat {
    /// Format of the first sidebar line of `stat`, or one decimal place without one.
    pub(super) fn of(display: &DisplayData, stat: &str) -> Self {
        display
            .sidebar
            .iter()
            .find_map(|line| match line {
                DisplayLine::Stat(each) | DisplayLine::Comparison(each) if each.stat == stat => {
                    Some(Self {
                        fmt: each.fmt.clone(),
                        factor: each.scale.factor(),
                        lower_is_better: each.lower_is_better,
                    })
                }
                _ => None,
            })
            .unwrap_or(Self {
                fmt: None,
                factor: 1.0,
                lower_is_better: false,
            })
    }

    /// `value`, already in the scale of the report, as the report shows it.
    pub(super) fn text(&self, value: f64) -> String {
        match &self.fmt {
            Some(fmt) => fmt.format(value, false),
            None => localize_number(&format!("{value:.1}")),
        }
    }
}
