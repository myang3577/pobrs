//! Stats, results, and cache keys of the node power heatmap.

use pob_core::MINION_STAT_PREFIX;
use serde::{Deserialize, Serialize};

use super::super::PassiveAttribute;
use super::finite_stat;
use crate::UnifiedCalcOutput;

/// Stat that the node power heatmap compares.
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
    pub(in crate::state::passive) const fn index(self) -> usize {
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
    pub(in crate::state::passive) fn resolve(
        self,
        output: &UnifiedCalcOutput,
    ) -> Option<(&'static str, f64)> {
        let key = match self {
            Self::CombinedDps if output.stat(self.output_key()).is_none() => Self::Dps.output_key(),
            _ => self.output_key(),
        };
        power_value(output, key).map(|value| (key, normalize_zero(value)))
    }

    /// Resolved key and finite value of every stat in `output`, in `PowerStat::ALL` order.
    pub(in crate::state::passive) fn resolve_all(output: &UnifiedCalcOutput) -> ResolvedBaselines {
        Self::ALL.map(|stat| stat.resolve(output))
    }
}

/// Reads each stat from `output` with the exact key resolved on the baseline, so a candidate
/// never subtracts a fallback key from a different baseline key.
pub(in crate::state::passive) fn read_resolved(
    output: &UnifiedCalcOutput,
    baselines: &ResolvedBaselines,
) -> PowerValues {
    baselines.map(|resolved| power_value(output, resolved?.0))
}

/// Finite value of the stat `key` in `output`. The damage per second of a skill includes the
/// minion of the main skill (`Data.lua:196-222`). `FullDPS` already counts the minions.
fn power_value(output: &UnifiedCalcOutput, key: &str) -> Option<f64> {
    let value = finite_stat(output, key)?;
    let minion = matches!(key, "TotalDPS" | "CombinedDPS")
        .then(|| finite_stat(output, &format!("{MINION_STAT_PREFIX}{key}")))
        .flatten();
    Some(value + minion.unwrap_or(0.0))
}

/// Normalizes `-0.0` to `+0.0` so JSON output and sorting treat zero consistently.
pub(in crate::state::passive) fn normalize_zero(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { value }
}

/// Number of stats in `PowerStat::ALL`.
const POWER_STAT_COUNT: usize = 11;

/// Finite value of each stat, in `PowerStat::ALL` order.
pub(in crate::state::passive) type PowerValues = [Option<f64>; POWER_STAT_COUNT];

/// Resolved output key and finite baseline value of each stat, in `PowerStat::ALL` order.
pub(in crate::state::passive) type ResolvedBaselines =
    [Option<(&'static str, f64)>; POWER_STAT_COUNT];

/// Stat change of allocating one candidate node and its path.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NodePowerEntry {
    /// Candidate notable or keystone node ID.
    pub node_id: u32,
    /// Finite stat change `after - before` of allocating the complete path.
    pub delta: f64,
    /// Passive points that the path needs, including the candidate.
    pub points: usize,
}

/// Node power of every reachable candidate with a finite delta.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NodePowerResult {
    /// Compared stat.
    pub stat: PowerStat,
    /// Finite stat value of the build before any allocation, or `0` when it is missing.
    pub baseline_value: f64,
    /// Entries sorted by node ID. Candidates without a finite delta are absent.
    pub entries: Vec<NodePowerEntry>,
    /// Largest absolute delta of the entries, or `0` when there are none.
    pub max_abs_delta: f64,
}

impl NodePowerResult {
    pub(in crate::state::passive) fn from_entries(
        stat: PowerStat,
        baseline: Option<f64>,
        entries: Vec<NodePowerEntry>,
    ) -> Self {
        let max_abs_delta = entries
            .iter()
            .map(|entry| entry.delta.abs())
            .fold(0.0, f64::max);
        Self {
            stat,
            baseline_value: baseline.map_or(0.0, normalize_zero),
            entries,
            max_abs_delta,
        }
    }
}

/// Result of each stat, in `PowerStat::ALL` order. `None` when the stat was not calculated.
pub(in crate::state::passive) type PowerSlots = [Option<NodePowerResult>; POWER_STAT_COUNT];

/// Build state, tree version, and allocation choices that a node power result belongs to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::state) struct NodePowerCacheKey {
    pub(in crate::state::passive) build_generation: u64,
    pub(in crate::state::passive) revision: u64,
    pub(in crate::state::passive) tree_version: String,
    pub(in crate::state::passive) weapon_set: u32,
    pub(in crate::state::passive) attribute: PassiveAttribute,
}

/// Node power of one request. It holds every stat when the requested stat has a finite
/// baseline, and only the requested stat otherwise.
#[derive(Debug, Clone)]
pub struct NodePowerBatch {
    pub(in crate::state::passive) key: NodePowerCacheKey,
    pub(in crate::state::passive) results: PowerSlots,
}

impl NodePowerBatch {
    /// Returns the result of `stat`, if the batch calculated it.
    #[must_use]
    pub fn result(&self, stat: PowerStat) -> Option<&NodePowerResult> {
        self.results[stat.index()].as_ref()
    }

    /// Takes the result of `stat`. A stat that the batch did not calculate has no entries.
    #[must_use]
    pub fn into_result(mut self, stat: PowerStat) -> NodePowerResult {
        self.results[stat.index()]
            .take()
            .unwrap_or_else(|| NodePowerResult::from_entries(stat, None, Vec::new()))
    }
}
