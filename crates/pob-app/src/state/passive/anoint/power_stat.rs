//! Stats that the anoint and instill finder compares.

use serde::{Deserialize, Serialize};

use crate::UnifiedCalcOutput;

/// Stat that the anoint and instill finder compares.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PowerStat {
    /// Total damage per second (`TotalDPS`), with the minion of the main skill.
    Dps,
    /// Combined damage per second (`CombinedDPS`), with the minion of the main skill, or `TotalDPS`
    /// when the baseline output has no `CombinedDPS`. Candidates read the key that the baseline
    /// resolved.
    CombinedDps,
    /// Damage per second of every skill in the full DPS list (`FullDPS`).
    FullDps,
    /// Maximum life (`Life`).
    Life,
    /// Maximum energy shield (`EnergyShield`).
    Es,
    /// Total effective hit pool (`TotalEHP`).
    Ehp,
    /// Maximum physical hit taken (`PhysicalMaximumHitTaken`).
    PhysicalMaxHit,
    /// Maximum lightning hit taken (`LightningMaximumHitTaken`).
    LightningMaxHit,
    /// Maximum cold hit taken (`ColdMaximumHitTaken`).
    ColdMaxHit,
    /// Maximum fire hit taken (`FireMaximumHitTaken`).
    FireMaxHit,
    /// Maximum chaos hit taken (`ChaosMaximumHitTaken`).
    ChaosMaxHit,
}

impl PowerStat {
    /// Returns the calculation output key of the stat.
    #[must_use]
    pub const fn output_key(self) -> &'static str {
        match self {
            Self::Dps => "TotalDPS",
            Self::CombinedDps => "CombinedDPS",
            Self::FullDps => "FullDPS",
            Self::Life => "Life",
            Self::Es => "EnergyShield",
            Self::Ehp => "TotalEHP",
            Self::PhysicalMaxHit => "PhysicalMaximumHitTaken",
            Self::LightningMaxHit => "LightningMaximumHitTaken",
            Self::ColdMaxHit => "ColdMaximumHitTaken",
            Self::FireMaxHit => "FireMaximumHitTaken",
            Self::ChaosMaxHit => "ChaosMaximumHitTaken",
        }
    }

    /// Every stat. One candidate evaluation reads all of them.
    pub const ALL: [Self; POWER_STAT_COUNT] = [
        Self::Dps,
        Self::CombinedDps,
        Self::FullDps,
        Self::Life,
        Self::Es,
        Self::Ehp,
        Self::PhysicalMaxHit,
        Self::LightningMaxHit,
        Self::ColdMaxHit,
        Self::FireMaxHit,
        Self::ChaosMaxHit,
    ];

    /// Position of the stat in `PowerStat::ALL`.
    pub(super) const fn index(self) -> usize {
        match self {
            Self::Dps => 0,
            Self::CombinedDps => 1,
            Self::FullDps => 2,
            Self::Life => 3,
            Self::Es => 4,
            Self::Ehp => 5,
            Self::PhysicalMaxHit => 6,
            Self::LightningMaxHit => 7,
            Self::ColdMaxHit => 8,
            Self::FireMaxHit => 9,
            Self::ChaosMaxHit => 10,
        }
    }

    /// Key and finite value of the stat in `output`, or `None` when it is missing or not finite.
    ///
    /// Combined DPS reads `TotalDPS` only when `CombinedDPS` is missing, so a present but
    /// non-finite `CombinedDPS` does not fall back.
    pub(super) fn resolve(self, output: &UnifiedCalcOutput) -> Option<(&'static str, f64)> {
        let key = match self {
            Self::CombinedDps if output.stat(self.output_key()).is_none() => Self::Dps.output_key(),
            _ => self.output_key(),
        };
        output
            .stat_with_minion(key)
            .map(|value| (key, normalize_zero(value)))
    }

    /// Resolved key and finite value of every stat in `output`, in `PowerStat::ALL` order.
    pub(super) fn resolve_all(output: &UnifiedCalcOutput) -> ResolvedBaselines {
        Self::ALL.map(|stat| stat.resolve(output))
    }
}

/// Reads each stat from `output` with the exact key resolved on the baseline, so a candidate
/// never subtracts a fallback key from a different baseline key.
pub(super) fn read_resolved(
    output: &UnifiedCalcOutput,
    baselines: &ResolvedBaselines,
) -> PowerValues {
    baselines.map(|resolved| output.stat_with_minion(resolved?.0))
}

/// Normalizes `-0.0` to `+0.0` so JSON output and sorting treat zero consistently.
pub(super) fn normalize_zero(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { value }
}

/// Number of stats in `PowerStat::ALL`.
const POWER_STAT_COUNT: usize = 11;

/// Finite value of each stat, in `PowerStat::ALL` order.
pub(super) type PowerValues = [Option<f64>; POWER_STAT_COUNT];

/// Resolved output key and finite baseline value of each stat, in `PowerStat::ALL` order.
pub(super) type ResolvedBaselines = [Option<(&'static str, f64)>; POWER_STAT_COUNT];
