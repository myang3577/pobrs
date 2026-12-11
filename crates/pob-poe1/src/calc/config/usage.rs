//! How a build uses the config options.

use pob_core::Game;
use pob_data_gen::game_data::{ConfigUsage, ConfigVisibility};

use super::super::buffs::gems::{active_skill_set, slot_in_active_set, use_second_weapon_set};
use super::super::offence::skill::MainSkill;
use super::super::setup::{Env, enemy_defaults};

/// Returns how the calculated build uses the config options.
pub(in crate::calc) fn of_build(env: &Env<'_>) -> ConfigUsage {
    ConfigUsage {
        visible_options: visible_options(env),
        enemy_defaults: enemy_defaults(env),
    }
}

fn visible_options(env: &Env<'_>) -> Vec<String> {
    let main = MainSkill::resolve(env);
    let cfg = main
        .as_ref()
        .map_or_else(Default::default, MainSkill::config);
    let has_minion = main.as_ref().is_some_and(MainSkill::has_minion);
    let mut visibility =
        ConfigVisibility::new(Game::Poe1, &env.db, &env.enemy_db, &cfg, has_minion);
    let second = use_second_weapon_set(env.doc);
    for group in active_skill_set(env.doc)
        .into_iter()
        .flat_map(|set| &set.groups)
        .filter(|group| group.enabled && slot_in_active_set(group.slot.as_deref(), second))
    {
        visibility.record_group(env.data, group);
        for (skill, _) in MainSkill::resolve_group_all(env, group) {
            visibility.record_skill(&skill.config_skill(&skill.mod_db(env)));
        }
    }
    if let Some(main) = main {
        visibility.record_main_skill(&main.config_skill(&main.mod_db(env)));
    }
    visibility.visible_options(env.doc, &env.data.config_options)
}
