//! Gem ranking: the stat change of each gem that a skill group can take in a new gem slot
//! (`GemSelectControl:UpdateSortCache`). A support is measured with the skill of its own group
//! when that group has damage for the stat, and else with the main skill of the build. An active
//! gem is measured with the main skill of the build.

use pob_build::{GemRankEntry, GemRankStat};
use pob_session::edit::build_edits::GroupRef;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::tools::{SessionRead, ToolResult, Tools};

/// The arguments of `gem_ranking`.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct GemRankingParams {
    /// ID of the session, for example `w1`.
    pub(crate) session: String,
    /// The skill group, as `get_skills` lists it.
    pub(crate) group: GroupRef,
    /// The compared stat: `combined_dps` when absent.
    #[serde(default)]
    pub(crate) stat: Option<GemStat>,
}

/// A stat that the gem ranking compares. Each damage stat includes the minion of the skill. A
/// support is measured with the skill of its own group when that group has damage for the stat,
/// and else with the main skill of the build.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub(crate) enum GemStat {
    /// Combined damage per second of the main skill (`CombinedDPS`, else `TotalDPS`).
    #[default]
    CombinedDps,
    /// Hit damage per second of the main skill (`TotalDPS`).
    HitDps,
    /// Damage per second of all skills in Full DPS (`FullDPS`).
    FullDps,
    /// Average hit of the main skill (`AverageDamage`).
    AverageHit,
    /// Damage over time of the main skill (`TotalDot`).
    Dot,
    /// Bleeding damage per second of the main skill (`BleedDPS`).
    Bleed,
    /// Ignite damage per second of the main skill (`IgniteDPS`).
    Ignite,
    /// Poison damage per second of the main skill (`TotalPoisonDPS`, else `PoisonDPS`).
    Poison,
    /// Total effective hit pool (`TotalEHP`).
    Ehp,
    /// Maximum hit taken (`SecondMinimalMaximumHitTaken`, else `PhysicalMaximumHitTaken`).
    MaxHit,
}

impl From<GemStat> for GemRankStat {
    fn from(stat: GemStat) -> Self {
        match stat {
            GemStat::CombinedDps => Self::CombinedDps,
            GemStat::HitDps => Self::HitDps,
            GemStat::FullDps => Self::FullDps,
            GemStat::AverageHit => Self::AverageHit,
            GemStat::Dot => Self::Dot,
            GemStat::Bleed => Self::Bleed,
            GemStat::Ignite => Self::Ignite,
            GemStat::Poison => Self::Poison,
            GemStat::Ehp => Self::Ehp,
            GemStat::MaxHit => Self::MaxHit,
        }
    }
}

/// The gem ranking of a skill group.
#[derive(Debug, Serialize, JsonSchema)]
pub(crate) struct GemRanking {
    /// The compared stat.
    pub(crate) stat: GemStat,
    /// The gems, by descending change of the stat. Gems without a change come last.
    pub(crate) gems: Vec<RankedGem>,
}

/// The stat change of adding a gem to the group.
#[derive(Debug, Serialize, JsonSchema)]
pub(crate) struct RankedGem {
    /// Name of the gem.
    pub(crate) name: String,
    /// Whether the gem is a support gem that can support the group. Else it is an active gem
    /// with an effect on the whole build, such as an aura.
    pub(crate) support: bool,
    /// Change of the stat. `null` when the build has no finite value of the stat before or after.
    pub(crate) change: Option<f64>,
}

impl Tools {
    /// The gem ranking of a new gem slot of the skill group of `params`.
    pub(crate) fn gem_ranking(
        &self,
        params: &GemRankingParams,
    ) -> ToolResult<SessionRead<GemRanking>> {
        let stat = params.stat.unwrap_or_default();
        self.analyze(&params.session, |session, cancel| {
            let result = session.rank_added_gems(&params.group, stat.into(), cancel)?;
            Ok(GemRanking {
                stat,
                gems: result.entries.into_iter().map(ranked_gem).collect(),
            })
        })
    }
}

fn ranked_gem(entry: GemRankEntry) -> RankedGem {
    RankedGem {
        name: entry.name,
        support: entry.is_support,
        change: entry.delta,
    }
}
