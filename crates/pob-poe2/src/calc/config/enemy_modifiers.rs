//! Player modifiers that act on the enemy (`EnemyModifier`) and the Blind penalty of the enemy.

use pob_core::mod_db::{EvalConfig, Mod, ModStore, ModTag, ModType, ModValue};

use super::super::setup::Env;

/// Adds the `EnemyModifier` entries of the actor to its enemy (`CalcPerform.lua:632-645`).
pub(super) fn add_enemy_modifiers(env: &mut Env) {
    let cfg = EvalConfig::default();
    let entries = env
        .db
        .tabulate(Some(ModType::List), &["EnemyModifier"], &cfg);
    for entry in entries {
        let ModValue::ListEntry(outer) = &entry.source_mod.value else {
            continue;
        };
        let Some(ModValue::ListEntry(inner)) = outer.get("mod") else {
            continue;
        };
        let (Some(ModValue::Text(name)), Some(ModValue::Number(value))) =
            (inner.get("name"), inner.get("value"))
        else {
            continue;
        };
        // The parser emits increased modifiers, and base ones for exposure.
        let mod_type = match inner.get("type") {
            Some(ModValue::Text(kind)) if kind == "BASE" => ModType::Base,
            _ => ModType::Inc,
        };
        let source = entry.source_mod.source.clone().unwrap_or_default();
        let mut enemy_mod = Mod::number(name, mod_type, *value).with_source(&source);
        if let Some(ModValue::Text(var)) = inner.get("condition") {
            enemy_mod = enemy_mod.with_tag(ModTag::condition(var));
        }
        env.enemy_db.add_mod(enemy_mod);
    }
}

/// Adds the `EnemyModifier` entries of the player to the enemy, and the Blind penalty of the enemy
/// (`CalcPerform.lua:744-754`). The penalty scales with the `BlindEffect` of the enemy.
pub(in crate::calc) fn apply_enemy_modifiers(env: &mut Env) {
    add_enemy_modifiers(env);
    // `CalcSetup.lua:87`: the Blind flag follows the Blinded condition, set by config or modifiers.
    env.enemy_db.add_mod(
        Mod::flag("Blind")
            .with_source("Base")
            .with_tag(ModTag::condition("Blinded")),
    );
    // `ConfigTab.lua:1184` ignores a value of 0. `ifOption` only hides the field in the UI.
    if let Some(value) = env.config.number("overrideBuffBlinded")
        && value != 0.0
    {
        env.enemy_db
            .add_mod(Mod::number("BlindEffect", ModType::Override, value).with_source("Config"));
    }
    let cfg = EvalConfig::default();
    let blocked = env
        .enemy_db
        .flag(&["CannotBeBlinded", "IgnoreBlindHitChance"], &cfg);
    if blocked {
        return;
    }
    let mut effect = 1.0
        + env
            .enemy_db
            .sum(ModType::Inc, &["BlindEffect", "BuffEffectOnSelf"], &cfg)
            / 100.0;
    if let Some(ModValue::Number(value)) = env.enemy_db.override_val(&["BlindEffect"], &cfg) {
        effect = effect.min(value / 100.0);
    }
    let blind = (-20.0 * effect).floor();
    env.enemy_db.add_list(&[
        Mod::number("Accuracy", ModType::More, blind)
            .with_source("Blind")
            .with_tag(ModTag::condition("Blinded")),
        Mod::number("Evasion", ModType::More, blind)
            .with_source("Blind")
            .with_tag(ModTag::condition("Blinded")),
    ]);
}
