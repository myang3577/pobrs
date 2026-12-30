//! Per-level stat descriptions of a skill, computed with the same instance stats and stat
//! describer as gem tooltips.

use std::collections::BTreeMap;

use pob_data_gen::game_data::SkillDef;
use pob_data_gen::stat_descriptions::StatSeries;

use super::TooltipData;
use crate::GameData;

/// Varying stat descriptions of one stat set of a skill across its levels.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatSetLevelStats {
    /// Stat set label (`PoE` 2), when present.
    pub label: Option<String>,
    /// Varying stat descriptions of this stat set, aligned with the requested levels.
    pub series: Vec<StatSeries>,
}

/// Evaluates every stat set of `skill` across `levels` at 0% quality (merging `merge_support`
/// when a `PoE` 1 gem merges its secondary support skill) and returns the stat descriptions that
/// change with level.
#[must_use]
pub fn skill_level_stat_series(
    game_data: &GameData,
    skill: &SkillDef,
    levels: &[u32],
    merge_support: Option<&SkillDef>,
) -> Vec<StatSetLevelStats> {
    let data = TooltipData {
        game_data,
        ruthless: false,
    };
    skill
        .stat_sets
        .iter()
        .map(|set| {
            let per_level: Vec<BTreeMap<String, f64>> = levels
                .iter()
                .map(|&level| {
                    let mut stats = data.instance_stats(skill, set, level, 0, false);
                    if let Some(merge) = merge_support
                        && let Some(merge_set) = merge.stat_sets.first()
                    {
                        for (stat, value) in data.instance_stats(merge, merge_set, level, 0, false)
                        {
                            *stats.entry(stat).or_insert(0.0) += value;
                        }
                    }
                    stats
                })
                .collect();
            let scope = set.stat_description_scope.as_deref().unwrap_or_default();
            StatSetLevelStats {
                label: set.label.clone(),
                series: data.describe_series(&per_level, scope),
            }
        })
        .collect()
}
