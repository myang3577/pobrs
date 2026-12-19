//! Modifiers of the calculated skill for the cells of the Calcs tab.

use std::collections::BTreeMap;

use pob_core::mod_db::{
    EvalConfig, KeywordFlags, ModDB, ModFlags, ModQueries, ModQueryContext, SkillContext,
    dot_contexts, skill_context,
};

use super::super::dot_cfg_for;
use super::hands::OffHand;
use crate::calc::modlib::skill_data_flag;
use crate::calc::setup::Env;

/// Contexts of the Ailments of the main hand and the off hand (`activeSkill.<name>Cfg`), and their
/// keywords.
const AILMENTS: &[([&str; 2], KeywordFlags, KeywordFlags)] = &[
    (
        ["bleed", "OHbleed"],
        KeywordFlags::BLEED,
        KeywordFlags::PHYSICAL_DOT,
    ),
    (
        ["poison", "OHpoison"],
        KeywordFlags::POISON,
        KeywordFlags::CHAOS_DOT,
    ),
    (
        ["ignite", "OHignite"],
        KeywordFlags::IGNITE,
        KeywordFlags::FIRE_DOT,
    ),
];
/// Skill data that keeps a flag of the skill for its damage over time.
const DOT_FLAGS: &[(&str, ModFlags)] = &[
    ("dotIsArea", ModFlags::AREA),
    ("dotIsProjectile", ModFlags::PROJECTILE),
    ("dotIsSpell", ModFlags::SPELL),
    ("dotIsAttack", ModFlags::ATTACK),
    ("dotIsHit", ModFlags::HIT),
];

/// Reads the modifiers of a calculated skill. `off_hand` is the pass of the off hand.
pub(in crate::calc::offense) fn run(
    queries: &mut ModQueries<'_>,
    env: &Env<'_>,
    (db, cfg): (&ModDB<'_>, &EvalConfig),
    off_hand: Option<&OffHand<'_, '_>>,
) {
    let kept = DOT_FLAGS
        .iter()
        .filter(|(data, _)| skill_data_flag(db, cfg, data))
        .fold(ModFlags::NONE, |all, (_, flag)| all | *flag);
    let skill_cfg = skill_context(cfg);
    let mut configs = dot_contexts(&skill_cfg, kept);
    configs.insert("skill", skill_cfg);
    let mut skill = contexts(db, configs);
    skill.extend(contexts(db, hand_configs("weapon1", cfg, |[main, _]| main)));
    if let Some(off) = off_hand {
        let configs = hand_configs("weapon2", &off.cfg, |[_, off]| off);
        skill.extend(contexts(&off.db, configs));
    }
    queries.run(&ModQueryContext {
        actor: &env.db,
        enemy: &env.enemy_db,
        skill,
        ignore_source_in_conditions: false,
    });
}

/// Contexts of the attacks with one hand and of their Ailments, whose name `name` selects.
fn hand_configs(
    hand: &'static str,
    cfg: &EvalConfig,
    name: fn([&'static str; 2]) -> &'static str,
) -> BTreeMap<&'static str, EvalConfig> {
    let mut configs = BTreeMap::from([(hand, cfg.clone())]);
    for &(names, ailment, dot) in AILMENTS {
        configs.insert(name(names), dot_cfg_for(cfg, ailment | dot, true));
    }
    configs
}

fn contexts<'a>(
    store: &'a ModDB<'a>,
    configs: BTreeMap<&'static str, EvalConfig>,
) -> BTreeMap<&'static str, SkillContext<'a>> {
    configs
        .into_iter()
        .map(|(name, cfg)| (name, SkillContext { store, cfg }))
        .collect()
}
