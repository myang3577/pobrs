//! Boss skills (`presetBossSkills` in `ConfigOptions.lua`).

use pob_core::mod_db::{Mod, ModDB, ModStore};
use pob_data_gen::constants::Poe1Constants;
use pob_data_gen::game_data::{BossSkillVersion, GameDataBundle};

use crate::calc::buffs::stat_map::template_mod;
use crate::calc::config::Config;

/// The selected boss skill.
fn selected<'a>(config: &Config, data: &'a GameDataBundle) -> Option<&'a BossSkillVersion> {
    let skill = data.boss_skills.get(config.text("presetBossSkills")?)?;
    Some(skill.version(config.text("enemyIsBoss").unwrap_or("Pinnacle")))
}

/// Gives the defaults of the selected boss skill to the enemy options.
pub(super) fn set_defaults(
    config: &mut Config,
    data: &GameDataBundle,
    (enemy_level, constants): (u32, &Poe1Constants),
) {
    let Some(skill) = selected(config, data) else {
        return;
    };
    let roll = config.input_number("enemyDamageRollRange");
    let monster_damage = constants.monster_tables.damage.at_level(enemy_level);
    for (option, value) in skill.option_defaults(roll, monster_damage) {
        config.set_default(option, value);
    }
}

/// Gives the defaults of the selected boss skill to the enemy options, and adds its modifiers to
/// the player and the enemy.
pub(super) fn apply(
    (db, enemy_db): (&mut ModDB<'_>, &mut ModDB<'_>),
    config: &mut Config,
    data: &GameDataBundle,
    level: (u32, &Poe1Constants),
) {
    let Some(skill) = selected(config, data) else {
        return;
    };
    set_defaults(config, data, level);
    config.set_text("enemyDamageType", &skill.damage_type);
    db.add_mod(Mod::flag("BossSkillActive").with_source("Config"));
    for template in &skill.enemy_mods {
        if let Some((modifier, _)) = template_mod(template, 0.0) {
            enemy_db.add_mod(modifier.with_source("BossSkillAdditionalData"));
        }
    }
}
