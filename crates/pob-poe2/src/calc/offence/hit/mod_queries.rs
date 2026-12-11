//! Modifiers of the main skill for the cells of the Calcs tab.

use std::collections::BTreeMap;

use pob_core::build_xml::BuildDocument;
use pob_core::mod_db::{
    EvalConfig, ModFlags, ModQuery, ModQueryContext, ModQueryResult, dot_contexts,
};
use pob_data_gen::constants::Poe2Constants;
use pob_data_gen::game_data::GameDataBundle;

use super::super::ailments::dot_cfg_for;
use super::super::extra::dot_flags;
use super::super::{
    main_group_slot, prepare_skill_setup, resolve_main_skill, skill_cfg::skill_cfg, unarmed_weapon,
};
use crate::calc::damage::TYPES;
use crate::calc::setup::Env;

/// Contexts of the damaging Ailments (`activeSkill.<name>Cfg`), and the type of their damage.
const AILMENTS: &[(&str, &str, &str)] = &[
    ("bleed", "Bleed", "Physical"),
    ("poison", "Poison", "Chaos"),
    ("ignite", "Ignite", "Fire"),
];
fn skill_configs(
    main: &EvalConfig,
    off: EvalConfig,
    dot_flags: ModFlags,
) -> BTreeMap<&'static str, EvalConfig> {
    let mut configs = BTreeMap::from([
        ("skill", main.clone()),
        ("weapon1", main.clone()),
        ("weapon2", off),
    ]);
    for &(name, ailment, damage) in AILMENTS {
        let index = TYPES.iter().position(|kind| *kind == damage).unwrap_or(0);
        configs.insert(name, dot_cfg_for(main, ailment, index));
    }
    configs.extend(dot_contexts(main, dot_flags));
    configs
}

/// Runs `queries` on the modifiers of the main skill.
pub(in crate::calc) fn run(
    env: &Env,
    doc: &BuildDocument,
    data: &GameDataBundle,
    constants: &Poe2Constants,
    queries: &[&ModQuery],
) -> Vec<ModQueryResult> {
    let Some(main) = resolve_main_skill(env, doc, data) else {
        return ModQueryContext::without_skill(&env.db, &env.enemy_db).run_all(queries);
    };
    let unarmed = unarmed_weapon(env, constants);
    let weapon = env.gear.weapon.as_ref().unwrap_or(&unarmed);
    let slot = main_group_slot(doc, &main);
    let (db, setup, _) = prepare_skill_setup(env, &main, weapon, slot, data, constants);
    let hand_cfg = |weapon, condition| {
        let slot = slot.map(str::to_owned);
        skill_cfg(env, main.skill, &setup, weapon, Some(condition), slot)
    };
    let main_cfg = hand_cfg(Some(weapon), "MainHandAttack");
    let off_cfg = hand_cfg(env.gear.offhand.as_ref(), "OffHandAttack");
    let context = ModQueryContext {
        actor: &env.db,
        skill: &db,
        enemy: &env.enemy_db,
        configs: skill_configs(&main_cfg, off_cfg, dot_flags(&setup)),
    };
    context.run_all(queries)
}
