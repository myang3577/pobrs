//! Skills that inflict Withered (`CalcPerform.lua:2652-2655`).

use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModStore, ModType};
use pob_data_gen::game_data::SkillDef;

use crate::calc::setup::Env;
use crate::calc::skill::SkillSetup;
use crate::calc::skill::minions::minion_modifiers;

const CAN_WITHER: &str = "Condition:CanWither";

/// Increased damage over time that one Withered stack of minions gives.
const BASE_EFFECT: f64 = 5.0;

/// Effect of one Withered stack of a skill, or `None` when the skill cannot inflict Withered.
pub(super) fn effect(
    env: &Env,
    skill: &SkillDef,
    setup: &SkillSetup,
    skill_db: &ModDB<'_>,
) -> Option<f64> {
    let cfg = EvalConfig::default();
    let minion = skill.minion_list.first();
    let minion_withers = || {
        minion.is_some_and(|id| {
            minion_modifiers(env, id, setup)
                .iter()
                .any(|modifier| modifier.name == CAN_WITHER)
        })
    };
    if !skill_db.flag(&[CAN_WITHER], &cfg) && !minion_withers() {
        return None;
    }
    if minion.is_some() {
        return Some(BASE_EFFECT);
    }
    let increased = env.db.sum(ModType::Inc, &["WitherEffect"], &cfg);
    Some((BASE_EFFECT * (1.0 + increased / 100.0)).floor())
}

/// Lets Withered stacks on the enemy have `effect`, when a skill inflicts Withered.
pub(super) fn commit(env: &mut Env, effect: f64) {
    if effect > 0.0 {
        env.db.add_mod(
            Mod::number("WitherEffectStack", ModType::Max, effect).with_source("Withered"),
        );
    }
}
