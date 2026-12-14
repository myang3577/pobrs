//! How a build uses the config options.

use std::collections::BTreeMap;

use pob_core::Game;
use pob_data_gen::game_data::{ConfigUsage, ConfigVisibility};

use super::super::offence::skill::MainSkill;
use super::super::offence::skill::groups::skill_groups;
use super::super::setup::{Env, enemy_defaults};

/// Returns how the calculated build uses the config options.
pub(in crate::calc) fn of_build(env: &Env<'_>) -> ConfigUsage {
    ConfigUsage {
        visible_options: visible_options(env),
        enemy_defaults: enemy_defaults(env),
        // Upstream PoE 1 does not mark options whose conditions other sources grant.
        condition_sources: BTreeMap::new(),
    }
}

fn visible_options(env: &Env<'_>) -> Vec<String> {
    with_visibility(env, |visibility| {
        visibility.visible_options(env.doc, &env.data.config_options)
    })
}

/// The multipliers of `names` that a modifier of the player reads (`multipliersUsed`).
pub(in crate::calc) fn used_multipliers<'n>(env: &Env<'_>, names: &[&'n str]) -> Vec<&'n str> {
    with_visibility(env, |visibility| {
        names
            .iter()
            .copied()
            .filter(|name| visibility.uses_multiplier(name))
            .collect()
    })
}

/// Calls `f` with the use of the skills, conditions, and modifiers of the build.
fn with_visibility<R>(env: &Env<'_>, f: impl FnOnce(&ConfigVisibility<'_>) -> R) -> R {
    let main = MainSkill::resolve(env);
    let cfg = main
        .as_ref()
        .map_or_else(Default::default, MainSkill::config);
    let has_minion = main.as_ref().is_some_and(MainSkill::has_minion);
    let mut visibility =
        ConfigVisibility::new(Game::Poe1, &env.db, &env.enemy_db, &cfg, has_minion);
    for (_, group) in skill_groups(env.doc) {
        visibility.record_group(env.data, group);
        for (skill, _) in MainSkill::resolve_group_all(env, group) {
            visibility.record_skill(&skill.config_skill(&skill.mod_db(env)));
        }
    }
    if let Some(main) = main {
        visibility.record_main_skill(&main.config_skill(&main.mod_db(env)));
    }
    f(&visibility)
}
