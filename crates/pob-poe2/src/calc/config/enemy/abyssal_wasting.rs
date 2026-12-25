//! Abyssal Wasting on the enemy: the conditions that it implies and the modifiers that it grants.

use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModStore, ModType, ModValue};

use crate::calc::setup::Env;
use crate::calc::skill::minions::list_entry_mod;

const SOURCE: &str = "Abyssal Wasting";

/// Whether the main skill, with the config `cfg`, inflicts Abyssal Wasting on the enemy.
fn is_inflicted(env: &Env, cfg: &EvalConfig) -> bool {
    env.enemy_db.flag(&["AbyssalWasted"], cfg)
}

/// The modifiers of the enemy, if an entry applies to it, or else the modifiers of the player.
fn target<'a>(
    env: &'a mut Env<'static>,
    apply_to_enemy: Option<&ModValue>,
) -> &'a mut ModDB<'static> {
    if apply_to_enemy.is_some_and(ModValue::is_truthy) {
        &mut env.enemy_db
    } else {
        &mut env.db
    }
}

/// Adds the conditions that Abyssal Wasting implies (`CalcPerform.lua:1493-1506`).
pub(in crate::calc) fn apply_conditions(env: &mut Env<'static>, cfg: &EvalConfig) {
    if !is_inflicted(env, cfg) {
        return;
    }
    let entries = env
        .with_enemy()
        .list(&["AbyssalWastingImpliesCondition"], &EvalConfig::default());
    for value in entries {
        let ModValue::ListEntry(entry) = value else {
            continue;
        };
        let Some(ModValue::Text(condition)) = entry.get("condition") else {
            continue;
        };
        let db = target(env, entry.get("applyToEnemy"));
        for name in [condition.clone(), format!("Condition:{condition}")] {
            db.add_mod(Mod::flag(&name).with_source(SOURCE));
        }
    }
}

/// Adds the modifiers that Abyssal Wasting grants, scaled by its magnitude
/// (`CalcPerform.lua:3738-3753`).
pub(in crate::calc) fn apply_granted_modifiers(env: &mut Env<'static>, cfg: &EvalConfig) {
    if !is_inflicted(env, cfg) {
        return;
    }
    let any = EvalConfig::default();
    let effect = 1.0 + env.db.sum(ModType::Inc, &["AbyssalWastingEffect"], &any) / 100.0;
    let entries =
        env.with_enemy()
            .tabulate(Some(ModType::List), &["AbyssalWastingAlsoGrants"], &any);
    for entry in entries {
        let ModValue::ListEntry(fields) = entry.source_mod.value.clone() else {
            continue;
        };
        let granted = list_entry_mod(&env.with_enemy(), entry.source_mod, &any, "");
        let Some(mut granted) = granted else {
            continue;
        };
        if !fields.get("unscalable").is_some_and(ModValue::is_truthy)
            && let ModValue::Number(value) = &mut granted.value
        {
            *value = ((*value * effect * 100.0 + 0.5).floor() / 100.0).trunc();
        }
        target(env, fields.get("applyToEnemy")).add_mod(granted);
    }
}
