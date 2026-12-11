//! Boss skills (`presetBossSkills` in `ConfigOptions.lua`).

use pob_core::mod_db::{Mod, ModDB, ModStore};
use pob_data_gen::constants::Poe1Constants;
use pob_data_gen::game_data::GameDataBundle;

use crate::calc::buffs::stat_map::template_mod;
use crate::calc::config::Config;

/// Gives the defaults of the selected boss skill to the enemy options, and adds its modifiers to
/// the player and the enemy.
pub(super) fn apply(
    (db, enemy_db): (&mut ModDB<'_>, &mut ModDB<'_>),
    config: &mut Config,
    data: &GameDataBundle,
    (enemy_level, constants): (u32, &Poe1Constants),
) {
    let skill = config.text("presetBossSkills");
    let Some(skill) = skill.and_then(|name| data.boss_skills.get(name)) else {
        return;
    };
    let skill = skill.version(config.text("enemyIsBoss").unwrap_or("Pinnacle"));
    let roll = config.input_number("enemyDamageRollRange");
    let monster_damage = constants.monster_tables.damage.at_level(enemy_level);
    for (option, value) in skill.option_defaults(roll, monster_damage) {
        config.set_default(option, value);
    }
    config.set_text("enemyDamageType", &skill.damage_type);
    db.add_mod(Mod::flag("BossSkillActive").with_source("Config"));
    for template in &skill.enemy_mods {
        if let Some((modifier, _)) = template_mod(template, 0.0) {
            enemy_db.add_mod(modifier.with_source("BossSkillAdditionalData"));
        }
    }
}
