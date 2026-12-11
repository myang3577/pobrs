//! Modifiers of the main skill for the cells of the Calcs tab.

use std::collections::BTreeMap;

use pob_core::mod_db::{
    EvalConfig, KeywordFlags, ModDB, ModFlags, ModQuery, ModQueryContext, ModQueryResult,
    dot_contexts,
};

use super::super::skill::MainSkill;
use super::super::{dot_cfg_for, offence_db};
use super::hit_pass::{HitPass, hit_pass};
use crate::calc::modlib::skill_data_flag;
use crate::calc::output::Poe1CalcOutput;
use crate::calc::setup::Env;

/// Contexts of damage over time and Ailments (`activeSkill.<name>Cfg`), and their keywords.
const AILMENTS: &[(&str, KeywordFlags, KeywordFlags)] = &[
    ("bleed", KeywordFlags::BLEED, KeywordFlags::PHYSICAL_DOT),
    ("poison", KeywordFlags::POISON, KeywordFlags::CHAOS_DOT),
    ("ignite", KeywordFlags::IGNITE, KeywordFlags::FIRE_DOT),
];
/// Skill data that keeps a flag of the skill for its damage over time.
const DOT_FLAGS: &[(&str, ModFlags)] = &[
    ("dotIsArea", ModFlags::AREA),
    ("dotIsProjectile", ModFlags::PROJECTILE),
    ("dotIsSpell", ModFlags::SPELL),
    ("dotIsAttack", ModFlags::ATTACK),
    ("dotIsHit", ModFlags::HIT),
];

fn skill_configs(
    skill: &MainSkill<'_>,
    env: &Env<'_>,
    db: &ModDB<'_>,
) -> BTreeMap<&'static str, EvalConfig> {
    let cfg = skill.config();
    let mut configs = BTreeMap::from([("weapon1", cfg.clone()), ("skill", cfg.clone())]);
    if let Some(off_hand) = skill.off_hand_pass(env) {
        configs.insert("weapon2", off_hand.config());
    }
    for &(name, ailment, dot) in AILMENTS {
        configs.insert(name, dot_cfg_for(&cfg, ailment | dot, true));
    }
    let kept = DOT_FLAGS
        .iter()
        .filter(|(data, _)| skill_data_flag(db, &cfg, data))
        .fold(ModFlags::NONE, |all, (_, flag)| all | *flag);
    configs.extend(dot_contexts(&cfg, kept));
    configs
}

/// Runs `queries` on the modifiers of the main skill after the calculation of `out`.
pub(in crate::calc) fn run(
    env: &Env<'_>,
    out: &Poe1CalcOutput,
    queries: &[&ModQuery],
) -> Vec<ModQueryResult> {
    let Some(skill) = MainSkill::resolve(env).filter(|skill| skill.enabled) else {
        return ModQueryContext::without_skill(&env.db, &env.enemy_db).run_all(queries);
    };
    let base_db = skill.mod_db_with_parent(env, &env.db);
    let mut db: ModDB<'_> = offence_db(&skill, &base_db, &env.db);
    db.state.actors.insert("enemy".to_owned(), &env.enemy_db);
    let mut cfg = skill.config();
    cfg.distance = Some(skill.skill_distance(env));
    // The hit pass adds the modifiers that the calculation of the hit creates.
    hit_pass(
        env,
        (&skill, HitPass::Only),
        &mut db,
        &cfg,
        &mut out.clone(),
        &mut |_, _, _, _| {},
    );
    let context = ModQueryContext {
        actor: &env.db,
        skill: &db,
        enemy: &env.enemy_db,
        configs: skill_configs(&skill, env, &db),
    };
    context.run_all(queries)
}
