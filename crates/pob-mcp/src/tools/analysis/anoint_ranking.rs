//! Anoint ranking: the stat change of anointing (`PoE` 1) or instilling (`PoE` 2) each notable of
//! the passive tree on the amulet.

use pob_build::{AnointRankEntry, PowerStat};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::tools::{SessionRead, ToolResult, Tools, result_limit};

/// The anoint of the amulet that the candidates replace: the first one.
const FIRST_ANOINT: usize = 0;

/// The arguments of `anoint_ranking`.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct AnointRankingParams {
    /// ID of the session, for example `w1`.
    pub(crate) session: String,
    /// The compared stat.
    pub(crate) stat: AnointStat,
    /// Largest count of notables: 20 when absent, at most 100.
    #[serde(default)]
    pub(crate) top_n: Option<usize>,
}

/// A stat that the anoint ranking compares. Each damage stat includes the minion of the main
/// skill.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub(crate) enum AnointStat {
    /// Total damage per second (`TotalDPS`).
    Dps,
    /// Combined damage per second (`CombinedDPS`, else `TotalDPS`).
    CombinedDps,
    /// Damage per second of all skills in Full DPS (`FullDPS`).
    FullDps,
    /// Maximum life (`Life`).
    Life,
    /// Maximum energy shield (`EnergyShield`).
    EnergyShield,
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

impl From<AnointStat> for PowerStat {
    fn from(stat: AnointStat) -> Self {
        match stat {
            AnointStat::Dps => Self::Dps,
            AnointStat::CombinedDps => Self::CombinedDps,
            AnointStat::FullDps => Self::FullDps,
            AnointStat::Life => Self::Life,
            AnointStat::EnergyShield => Self::Es,
            AnointStat::Ehp => Self::Ehp,
            AnointStat::PhysicalMaxHit => Self::PhysicalMaxHit,
            AnointStat::LightningMaxHit => Self::LightningMaxHit,
            AnointStat::ColdMaxHit => Self::ColdMaxHit,
            AnointStat::FireMaxHit => Self::FireMaxHit,
            AnointStat::ChaosMaxHit => Self::ChaosMaxHit,
        }
    }
}

/// The anoint ranking of a build.
#[derive(Debug, Serialize, JsonSchema)]
pub(crate) struct AnointRanking {
    /// The compared stat.
    pub(crate) stat: AnointStat,
    /// Value of the stat in the build. 0 when the build has no finite value of it.
    pub(crate) value: f64,
    /// The notable of the anoint of the equipped amulet. `null` when it has none.
    pub(crate) current_anoint: Option<String>,
    /// The notables, by descending change of the stat.
    pub(crate) notables: Vec<RankedNotable>,
    /// Whether more notables change the stat than `notables` holds.
    pub(crate) truncated: bool,
}

/// The stat change of anointing a notable.
#[derive(Debug, Serialize, JsonSchema)]
pub(crate) struct RankedNotable {
    /// ID of the passive node of the notable.
    pub(crate) node_id: u32,
    /// Name of the notable.
    pub(crate) name: String,
    /// Stat lines of the notable.
    pub(crate) stats: Vec<String>,
    /// Oils (`PoE` 1) or Distilled Emotions (`PoE` 2) of the anoint.
    pub(crate) recipe: Vec<String>,
    /// Change of the stat.
    pub(crate) change: f64,
    /// Change of the stat divided by the value of the stat. `null` when the value is not above 0.
    pub(crate) relative_change: Option<f64>,
}

impl Tools {
    /// The anoint ranking of `params.stat` in the build of the session of `params`.
    pub(crate) fn anoint_ranking(
        &self,
        params: &AnointRankingParams,
    ) -> ToolResult<SessionRead<AnointRanking>> {
        let top_n = result_limit(params.top_n);
        self.analyze(&params.session, |session, cancel| {
            let result = session.rank_anoints(params.stat.into(), FIRST_ANOINT, None, cancel)?;
            let truncated = result.entries.len() > top_n;
            Ok(AnointRanking {
                stat: params.stat,
                value: result.baseline_value,
                current_anoint: result.current_anoint,
                notables: result
                    .entries
                    .into_iter()
                    .take(top_n)
                    .map(ranked_notable)
                    .collect(),
                truncated,
            })
        })
    }
}

fn ranked_notable(entry: AnointRankEntry) -> RankedNotable {
    RankedNotable {
        node_id: entry.node_id,
        name: entry.name,
        stats: entry.stats,
        recipe: entry.recipe,
        change: entry.delta,
        relative_change: entry.relative_delta,
    }
}
