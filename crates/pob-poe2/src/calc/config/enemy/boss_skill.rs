//! Boss skills (`presetBossSkills` in `ConfigOptions.lua`).

use std::collections::BTreeMap;

use pob_core::mod_db::{Mod, ModStore};
use pob_data_gen::constants::Poe2Constants;
use pob_data_gen::game_data::BossSkillDef;

use crate::calc::config::effects;
use crate::calc::setup::Env;

/// Gives the defaults of the selected boss skill to the enemy options, and adds its modifiers to
/// the player and the enemy.
pub(in crate::calc) fn apply(
    env: &mut Env,
    skills: &BTreeMap<String, BossSkillDef>,
    constants: &Poe2Constants,
) {
    let skill = env.config.text("presetBossSkills");
    let Some(skill) = skill.and_then(|name| skills.get(name)) else {
        return;
    };
    let skill = skill.version(env.config.text("enemyIsBoss").unwrap_or("Pinnacle"));
    let roll = env.config.number("enemyDamageRollRange");
    let monster_damage = constants.monster_tables.damage.at_level(env.enemy_level);
    for (option, value) in skill.option_defaults(roll, monster_damage) {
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
