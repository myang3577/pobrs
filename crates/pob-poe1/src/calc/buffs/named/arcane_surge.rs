//! Arcane Surge (`CalcPerform.lua:722-748`).

use pob_core::mod_db::{EvalConfig, Mod, ModFlags, ModStore, ModType};

use super::has_condition;
use crate::calc::setup::Env;

const MANA_REGEN: f64 = 30.0;
const CAST_SPEED: f64 = 20.0;

/// Effect of the buff as a factor.
fn effect(env: &Env<'_>, cfg: &EvalConfig) -> f64 {
    let names = ["ArcaneSurgeEffect", "BuffEffectOnSelf"];
    let player = EvalConfig {
        actor: Some("player".to_owned()),
        ..EvalConfig::default()
    };
    let share = ["FlaskEffectToArcaneSurgeEffect"];
    let flasks = env.db.sum(ModType::Inc, &["FlaskEffect"], &player) / 100.0
        * env.db.sum(ModType::Base, &share, cfg)
        / 100.0;
    1.0 + env.db.sum(ModType::Inc, &names, cfg) / 100.0 + flasks
}

pub(super) fn apply(env: &mut Env<'_>, cfg: &EvalConfig) {
    if !has_condition(env, "AffectedByArcaneSurge") && !has_condition(env, "ArcaneSurge") {
        return;
    }
    env.db.state.set_condition("AffectedByArcaneSurge", true);
    let effect = effect(env, cfg);
    let best = |name: &str, default: f64| env.db.max_val(&[name], cfg).unwrap_or(default) * effect;
    let cast_speed = best("ArcaneSurgeCastSpeed", CAST_SPEED);
    let damage = best("ArcaneSurgeDamage", 0.0);
    let mut mods = vec![
        Mod::number(
            "ManaRegen",
            ModType::Inc,
            best("ArcaneSurgeManaRegen", MANA_REGEN),
        ),
        Mod::number("Speed", ModType::Inc, cast_speed).with_flags(ModFlags::CAST),
        Mod::number("Damage", ModType::More, damage).with_flags(ModFlags::SPELL),
    ];
    if env.db.flag(&["ArcaneSurgeCastSpeedToMovementSpeed"], cfg) {
        mods.push(Mod::number("MovementSpeed", ModType::Inc, cast_speed));
    }
    for (stat, mod_type) in [
        ("LifeRegen", ModType::Inc),
        ("ManaRecoup", ModType::Base),
        ("ManaCostEfficiency", ModType::Inc),
    ] {
        let name = format!("ArcaneSurgeAlso{stat}");
        let value = env.db.sum(mod_type, &[&name], cfg);
        mods.push(Mod::number(stat, mod_type, value * effect));
    }
    for m in mods {
        env.db.add_mod(m.with_source("Arcane Surge"));
    }
}
