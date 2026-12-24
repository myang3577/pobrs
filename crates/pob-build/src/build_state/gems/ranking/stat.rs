//! The stats that a gem ranking compares.

use pob_core::build_xml::GemSortField;

use crate::UnifiedCalcOutput;

/// Stat that the gem ranking compares. The damage includes the minion of the skill.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GemRankStat {
    /// Combined damage per second of the main skill (`CombinedDPS`, else `TotalDPS`).
    CombinedDps,
    /// Hit damage per second of the main skill (`TotalDPS`).
    HitDps,
    /// Damage per second of all skills in the full DPS (`FullDPS`).
    FullDps,
    /// Average hit of the main skill (`AverageDamage`).
    AverageHit,
    /// Damage over time of the main skill (`TotalDot`).
    Dot,
    /// Bleeding damage per second of the main skill (`BleedDPS`).
    Bleed,
    /// Ignite damage per second of the main skill (`IgniteDPS`).
    Ignite,
    /// Poison damage per second of the main skill (`TotalPoisonDPS`, else
    /// `PoisonDPS`).
    Poison,
    /// Total effective hit pool (`TotalEHP`).
    Ehp,
    /// Maximum hit taken (`SecondMinimalMaximumHitTaken`, else `PhysicalMaximumHitTaken`).
    MaxHit,
}

/// Number of stats in [`GemRankStat::ALL`].
pub(super) const RANK_STAT_COUNT: usize = 10;

impl GemRankStat {
    /// Every stat, in [`GemRankStat::index`] order.
    pub const ALL: [Self; RANK_STAT_COUNT] = [
        Self::CombinedDps,
        Self::HitDps,
        Self::FullDps,
        Self::AverageHit,
        Self::Dot,
        Self::Bleed,
        Self::Ignite,
        Self::Poison,
        Self::Ehp,
        Self::MaxHit,
    ];

    /// Maps a [`GemSortField`] option to its [`GemRankStat`].
    #[must_use]
    pub const fn from_sort_field(field: GemSortField) -> Self {
        match field {
            GemSortField::FullDps => Self::FullDps,
            GemSortField::CombinedDps => Self::CombinedDps,
            GemSortField::TotalDps => Self::HitDps,
            GemSortField::AverageDamage => Self::AverageHit,
            GemSortField::TotalDot => Self::Dot,
            GemSortField::BleedDps => Self::Bleed,
            GemSortField::IgniteDps => Self::Ignite,
            GemSortField::TotalPoisonDps => Self::Poison,
            GemSortField::TotalEhp => Self::Ehp,
        }
    }

    /// Whether the stat measures the damage of a single skill, rather than the whole build.
    pub(super) const fn is_skill_damage(self) -> bool {
        matches!(
            self,
            Self::CombinedDps
                | Self::HitDps
                | Self::AverageHit
                | Self::Dot
                | Self::Bleed
                | Self::Ignite
                | Self::Poison
        )
    }

    /// Calculation output keys of the stat. The first key that the output has gives the value.
    #[must_use]
    pub const fn output_keys(self) -> &'static [&'static str] {
        match self {
            Self::CombinedDps => &["CombinedDPS", "TotalDPS"],
            Self::HitDps => &["TotalDPS"],
            Self::FullDps => &["FullDPS"],
            Self::AverageHit => &["AverageDamage"],
            Self::Dot => &["TotalDot"],
            Self::Bleed => &["BleedDPS"],
            Self::Ignite => &["IgniteDPS"],
            Self::Poison => &["TotalPoisonDPS", "PoisonDPS"],
            Self::Ehp => &["TotalEHP"],
            Self::MaxHit => &["SecondMinimalMaximumHitTaken", "PhysicalMaximumHitTaken"],
        }
    }

    /// Position of the stat in [`GemRankStat::ALL`].
    pub(super) const fn index(self) -> usize {
        match self {
            Self::CombinedDps => 0,
            Self::HitDps => 1,
            Self::FullDps => 2,
            Self::AverageHit => 3,
            Self::Dot => 4,
            Self::Bleed => 5,
            Self::Ignite => 6,
            Self::Poison => 7,
            Self::Ehp => 8,
            Self::MaxHit => 9,
        }
    }

    /// Whether a skill without the stat has none of it, so a gem can add it.
    const fn starts_at_zero(self) -> bool {
        matches!(
            self,
            Self::AverageHit | Self::Dot | Self::Bleed | Self::Ignite | Self::Poison
        )
    }

    /// Key and finite value of the stat in `output`, or `None` when it is missing or not finite.
    pub(super) fn resolve(self, output: &UnifiedCalcOutput) -> Option<(&'static str, f64)> {
        let keys = self.output_keys();
        let has_stat =
            |key: &&&str| output.stat(key).is_some() || output.stat_with_minion(key).is_some();
        let Some(&key) = keys.iter().find(has_stat) else {
            return self.starts_at_zero().then_some((keys[0], 0.0));
        };
        output
            .stat_with_minion(key)
            .map(|value| (key, normalize_zero(value)))
    }
}

/// Resolved output key and finite baseline value of each stat, in [`GemRankStat::index`] order.
pub(super) type ResolvedBaselines = [Option<(&'static str, f64)>; RANK_STAT_COUNT];

/// Normalizes `-0.0` to `+0.0` so JSON output and `f64::total_cmp` treat zero consistently.
pub(super) fn normalize_zero(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { value }
}

/// Reads each stat from `output` using the exact key resolved on the baseline.
pub(super) fn read_resolved(
    output: &UnifiedCalcOutput,
    baselines: &ResolvedBaselines,
) -> [Option<f64>; RANK_STAT_COUNT] {
    let mut values = [None; RANK_STAT_COUNT];
    for (stat, resolved) in GemRankStat::ALL.into_iter().zip(baselines) {
        values[stat.index()] = resolved.and_then(|(key, _)| {
            let is_missing = output.stat(key).is_none();
            let missing = (stat.starts_at_zero() && is_missing).then_some(0.0);
            output.stat_with_minion(key).or(missing)
        });
    }
    values
}
