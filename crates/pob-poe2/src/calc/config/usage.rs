//! How a build uses the config options.

use pob_core::Game;
use pob_core::build_xml::BuildDocument;
use pob_core::mod_db::EvalConfig;
use pob_data_gen::game_data::{
    ConfigSkill, ConfigUsage, ConfigVisibility, config_condition_sources,
};

use super::super::buffs;
use super::super::offense;
use super::super::setup::Env;
use super::super::skill::minions::minion_kind;
use super::super::skill::{self, SkillSetup};
use super::enemy;
use crate::calc::Poe2GameData;
use crate::calc::output::CalcOutput;

/// Returns how the calculated build uses the config options.
pub(in crate::calc) fn of_build(
    env: &Env,
    doc: &BuildDocument,
    game: Poe2GameData<'_>,
    out: &CalcOutput,
) -> ConfigUsage {
    ConfigUsage {
        visible_options: visible_options(env, doc, game, out),
        enemy_defaults: enemy::defaults::of_build(env, game),
        condition_sources: config_condition_sources(
            &game.data.config_options,
            &env.db,
            &env.enemy_db,
        ),
    }
}

/// Ids of the config options that the build uses.
fn visible_options(
    env: &Env,
    doc: &BuildDocument,
    game: Poe2GameData<'_>,
    out: &CalcOutput,
) -> Vec<String> {
    with_visibility(env, doc, game, out, |visibility| {
        visibility.visible_options(doc, &game.data.config_options)
    })
}

/// The multipliers of `names` that a modifier of the player reads (`multipliersUsed`).
pub(in crate::calc) fn used_multipliers<'n>(
    env: &Env,
    doc: &BuildDocument,
    game: Poe2GameData<'_>,
    out: &CalcOutput,
    names: &[&'n str],
) -> Vec<&'n str> {
    with_visibility(env, doc, game, out, |visibility| {
        names
            .iter()
            .copied()
            .filter(|name| visibility.uses_multiplier(name))
            .collect()
    })
}

/// Calls `f` with the use of the skills, conditions, and modifiers of the build.
fn with_visibility<R>(
    env: &Env,
    doc: &BuildDocument,
    game: Poe2GameData<'_>,
    out: &CalcOutput,
    f: impl FnOnce(&ConfigVisibility<'_>) -> R,
) -> R {
    let Poe2GameData {
        data, constants, ..
    } = game;
    let (setup, cfg) = offense::main_skill_setup(env, doc, data, constants).map_or_else(
        || (None, EvalConfig::default()),
        |(setup, cfg)| (Some(setup), cfg),
    );
    let has_minion = offense::resolve_main_skill(doc, data)
        .and_then(|main| minion_kind(env, main.skill, main.gem.map(|gem| &gem.minion), data))
        .is_some();
    let mut visibility =
        ConfigVisibility::new(Game::Poe2, &env.db, &env.enemy_db, &cfg, has_minion);
    for group in skill::enabled_groups(doc) {
        visibility.record_group(data, group);
    }
    buffs::visit_skills(env, doc, data, &mut |env, _, main| {
        let (setup, _) = buffs::build_group_skill(env, main, data, constants);
        if offense::skill_disable_reason(main.skill, &setup, env).is_none() {
            visibility.record_skill(&config_skill(&setup));
        }
    });
    if let Some(mut setup) = setup {
        // Flags that upstream sets with the outputs of the projectiles (`CalcOffence.lua`).
        for (output, flag) in [("PierceCount", "piercing"), ("ForkCountMax", "forking")] {
            if out.number(output).is_some_and(|count| count > 0.0) {
                setup.skill_flags.insert(flag.to_owned());
            }
        }
        for flag in offense::DOOM_CONFIG_FLAGS {
            if out.skill.has_flag(flag) {
                setup.skill_flags.insert(flag.to_owned());
            }
        }
        visibility.record_main_skill(&config_skill(&setup));
    }
    f(&visibility)
}

fn config_skill(setup: &SkillSetup) -> ConfigSkill<'_> {
    ConfigSkill {
        types: &setup.types,
        flags: &setup.skill_flags,
        supports: setup.supports.iter().map(String::as_str).collect(),
        mods: setup.mods.iter().collect(),
        data_keys: setup
            .data
            .keys()
            .chain(setup.text_data.keys())
            .map(String::as_str)
            .collect(),
    }
}
