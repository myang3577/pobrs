//! Effect multipliers of auras and skill buffs (`CalcPerform.lua:2415`).

use pob_core::mod_db::{EvalConfig, ModDB, ModStore, ModType};

const AURA_EFFECT: [&str; 6] = [
    "AuraEffect",
    "BuffEffect",
    "BuffEffectOnSelf",
    "AuraEffectOnSelf",
    "AuraBuffEffect",
    "SkillAuraEffectOnSelf",
];

const BUFF_EFFECT: [&str; 3] = ["BuffEffect", "BuffEffectOnSelf", "BuffEffectOnPlayer"];

/// Effect multiplier of an aura (`inc` and `more` of aura effect modifiers).
pub(in crate::calc::buffs) fn aura_scale(skill_db: &dyn ModStore, cfg: &EvalConfig) -> f64 {
    let inc = skill_db.sum(ModType::Inc, &AURA_EFFECT, cfg);
    ((1.0 + inc / 100.0) * skill_db.more(&AURA_EFFECT, cfg)).max(0.0)
}

/// Effect multiplier of a non-aura skill buff (`CalcPerform.lua:2415`). Buffs that a support
/// created first (`activeSkillBuff` unset) scale with the player's modifiers only; the effect
/// of the buff by name always reads the skill.
pub(in crate::calc::buffs) fn buff_scale(
    player_db: &ModDB<'_>,
    skill_db: &ModDB<'_>,
    cfg: &EvalConfig,
    buff_name: &str,
    active_skill_buff: bool,
) -> f64 {
    let (store, store_cfg): (&dyn ModStore, EvalConfig) = if active_skill_buff {
        (skill_db, cfg.clone())
    } else {
        (player_db, EvalConfig::default())
    };
    let specific = format!("{}Effect", buff_name.replace(' ', ""));
    let inc = store.sum(ModType::Inc, &BUFF_EFFECT, &store_cfg)
        + skill_db.sum(ModType::Inc, &[specific.as_str()], cfg);
    ((1.0 + inc / 100.0) * store.more(&BUFF_EFFECT[..2], &store_cfg)).max(0.0)
}
