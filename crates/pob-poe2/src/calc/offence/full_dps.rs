//! `FullDPS` aggregation across enabled skill groups (`CalcOffence.lua`).

use pob_core::build_xml::{BuildDocument, GemSpec};
use pob_data_gen::constants::GameConstantsBundle;
use pob_data_gen::game_data::{GameDataBundle, SkillDef};

use super::super::setup::Env;
use super::super::skill::{self, MainSkill};
use super::evaluate_skill;

/// Computes `(FullDPS, FullDotDPS)` across all skill groups marked `include_in_full_dps`.
pub(super) fn compute_full_dps(
    env: &Env,
    doc: &BuildDocument,
    data: &GameDataBundle,
    constants: Option<&GameConstantsBundle>,
    action_speed: f64,
) -> (f64, f64) {
    let mut sum_hit_dps = 0.0;
    let mut max_bleed: f64 = 0.0;
    let mut max_ignite: f64 = 0.0;
    let mut max_burning: f64 = 0.0;
    let mut max_poison: f64 = 0.0;
    let mut max_caustic: f64 = 0.0;
    let mut sum_dot = 0.0;
    let mut best_cull: f64 = 1.0;

    for group in skill::active_groups(doc) {
        if !group.include_in_full_dps {
            continue;
        }
        let active_gems: Vec<(&SkillDef, &GemSpec)> = group
            .gems
            .iter()
            .filter(|g| g.enabled)
            .filter_map(|g| Some((skill::gem_skill(data, g).filter(|s| !s.is_support)?, g)))
            .collect();
        for (skill_def, gem) in active_gems {
            let count = f64::from(gem.count.max(1));
            let skill_entry = MainSkill {
                skill: skill_def,
                gem: Some(gem),
                default_level: 1,
                group_gems: &group.gems,
            };
            let summary = evaluate_skill(
                env,
                &skill_entry,
                group.slot.as_deref(),
                data,
                constants,
                action_speed,
                None,
            );
            sum_hit_dps += summary.total_dps * count;
            max_bleed = max_bleed.max(summary.bleed_dps);
            max_ignite = max_ignite.max(summary.ignite_dps);
            max_burning = max_burning.max(summary.burning_ground_dps);
            max_poison = max_poison.max(summary.poison_dps);
            max_caustic = max_caustic.max(summary.caustic_ground_dps);
            if summary.dot_can_stack {
                sum_dot += summary.total_dot * count;
            } else {
                sum_dot += summary.total_dot;
            }
            best_cull = best_cull.max(summary.cull_multiplier);
        }
    }
    let dot_cap = env.misc("DotDpsCap", super::ailments::DOT_DPS_CAP);
    let full_dot =
        (sum_dot + max_bleed + max_ignite + max_burning + max_poison + max_caustic).min(dot_cap);
    let full_dps = (sum_hit_dps + full_dot) * best_cull;
    (full_dps, full_dot)
}
