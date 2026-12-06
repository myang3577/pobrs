//! Stats, results, and cache keys of the node power heatmap.

use serde::{Deserialize, Serialize};

use super::node_power::finite_stat;
use crate::UnifiedCalcOutput;

/// Stat that the node power heatmap compares.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PowerStat {
    /// Total damage per second (`TotalDPS`).
    Dps,
    /// Combined damage per second (`CombinedDPS`), or `TotalDPS` when the output has no
    /// `CombinedDPS`.
    CombinedDps,
    /// Damage per second of every skill in the full DPS list (`FullDPS`).
    FullDps,
    /// Maximum life (`Life`).
    Life,
    /// Maximum energy shield (`EnergyShield`).
    Es,
    /// Total effective hit pool (`TotalEHP`).
    Ehp,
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
        }
    }

    /// Finite value of the stat in `output`, or `None`.
    pub(super) fn value(self, output: &UnifiedCalcOutput) -> Option<f64> {
        let value = finite_stat(output, self.output_key());
        if self == Self::CombinedDps {
            return value.or_else(|| finite_stat(output, Self::Dps.output_key()));
        }
        value
    }

    /// Finite value of every stat in `output`, in `PowerStat::ALL` order.
    pub(super) fn values(output: &UnifiedCalcOutput) -> PowerValues {
        Self::ALL.map(|stat| stat.value(output))
    }
}

/// Number of stats in `PowerStat::ALL`.
const POWER_STAT_COUNT: usize = 6;

/// Finite value of each stat, in `PowerStat::ALL` order.
pub(super) type PowerValues = [Option<f64>; POWER_STAT_COUNT];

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
    pub(super) fn from_entries(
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
            baseline_value: baseline.unwrap_or(0.0),
            entries,
            max_abs_delta,
        }
    }
}

/// Result of each stat, in `PowerStat::ALL` order. `None` when the stat was not calculated.
pub(super) type PowerSlots = [Option<NodePowerResult>; POWER_STAT_COUNT];

/// Build state, tree version, and weapon set that a node power result belongs to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::state) struct NodePowerCacheKey {
    pub(super) build_generation: u64,
    pub(super) revision: u64,
    pub(super) tree_version: String,
    pub(super) weapon_set: u32,
}

/// Node power of one request. It holds every stat when the requested stat has a finite
/// baseline, and only the requested stat otherwise.
#[derive(Debug, Clone)]
pub struct NodePowerBatch {
    pub(super) key: NodePowerCacheKey,
    pub(super) results: PowerSlots,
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
