//! Modifiers of the main skill for the cells of the Calcs tab.

use pob_core::mod_db::{ModQueries, ModQueryContext, SkillContext, dot_contexts, skill_context};

use super::super::ailments::dot_cfg_for;
use super::super::extra::dot_flags;
use super::super::hands::{HandResult, PassContext};
use crate::calc::damage::TYPES;

/// Contexts of the damaging Ailments of the main hand and the off hand (`activeSkill.<name>Cfg`),
/// and the type of their damage.
const AILMENTS: &[([&str; 2], &str, &str)] = &[
    (["bleed", "OHbleed"], "Bleed", "Physical"),
    (["poison", "OHpoison"], "Poison", "Chaos"),
    (["ignite", "OHignite"], "Ignite", "Fire"),
];

/// Reads the modifiers of a calculated skill, whose hands are `passes`.
pub(super) fn run(queries: &mut ModQueries<'_>, ctx: &PassContext<'_>, passes: &[HandResult]) {
    let skill = skill_context(&passes[0].cfg);
    let mut configs = dot_contexts(&skill, dot_flags(ctx.setup));
    configs.insert("skill", skill);
    for (index, hand) in passes.iter().take(2).enumerate() {
        configs.insert(["weapon1", "weapon2"][index], hand.cfg.clone());
        for &(names, ailment, damage) in AILMENTS {
            let kind = TYPES.iter().position(|kind| *kind == damage).unwrap_or(0);
            configs.insert(names[index], dot_cfg_for(&hand.cfg, ailment, kind));
        }
    }
    let store = ctx.db;
    queries.run(&ModQueryContext {
        actor: &ctx.env.db,
        enemy: &ctx.env.enemy_db,
        skill: configs
            .into_iter()
            .map(|(name, cfg)| (name, SkillContext { store, cfg }))
            .collect(),
        ignore_source_in_conditions: true,
    });
}
