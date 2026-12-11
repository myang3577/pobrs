//! Boss skills (`presetBossSkills` in `ConfigOptions.lua`).

use std::collections::BTreeMap;

use pob_core::mod_db::{Mod, ModStore};
use pob_data_gen::constants::Poe2Constants;
use pob_data_gen::game_data::{BossSkillDef, BossSkillVersion};

use crate::calc::config::effects;
use crate::calc::setup::Env;

/// The selected boss skill.
fn selected<'a>(
    env: &Env,
    skills: &'a BTreeMap<String, BossSkillDef>,
) -> Option<&'a BossSkillVersion> {
    let skill = skills.get(env.config.text("presetBossSkills")?)?;
    Some(skill.version(super::boss_tier(env)))
}

/// The defaults that the selected boss skill gives to the enemy options.
pub(super) fn defaults(
    env: &Env,
    skills: &BTreeMap<String, BossSkillDef>,
    constants: &Poe2Constants,
) -> Vec<(&'static str, f64)> {
    let roll = env.config.number("enemyDamageRollRange");
    let monster_damage = constants.monster_tables.damage.at_level(env.enemy_level);
    selected(env, skills)
        .into_iter()
        .flat_map(move |skill| skill.option_defaults(roll, monster_damage))
        .collect()
}

/// Gives the defaults of the selected boss skill to the enemy options, and adds its modifiers to
/// the player and the enemy.
pub(in crate::calc) fn apply(
    env: &mut Env,
    skills: &BTreeMap<String, BossSkillDef>,
    constants: &Poe2Constants,
) {
    let Some(skill) = selected(env, skills) else {
        return;
    };
    for (option, value) in defaults(env, skills, constants) {
        env.config.set_default(option, value);
    }
    env.config
        .strings
        .insert("enemyDamageType".to_owned(), skill.damage_type.clone());
    env.db
        .add_mod(Mod::flag("BossSkillActive").with_source("Config"));
    for template in &skill.enemy_mods {
        if let Some(modifier) = effects::convert(template, 0.0) {
            env.enemy_db
                .add_mod(modifier.with_source("BossSkillAdditionalData"));
        }
    }
}
