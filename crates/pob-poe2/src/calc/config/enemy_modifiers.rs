//! Player modifiers that act on the enemy (`EnemyModifier`) and the Blind penalty of the enemy.

use pob_core::mod_db::{EvalConfig, Mod, ModDB, ModStore, ModTag, ModType, ModValue};

use super::super::setup::Env;

/// Adds the `EnemyModifier` entries of the player to the enemy, and the Blind penalty of the enemy
/// (`CalcPerform.lua:744-754`). The penalty scales with the `BlindEffect` of the enemy.
pub(in crate::calc) fn apply_enemy_modifiers(env: &mut Env) {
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

/// Slow of the enemy from its own `Chill` and `Freeze` flags (`CalcPerform.lua:756-768`). Upstream
/// applies the self-ailment pass to every actor, so a chilled enemy also gets this slow on top of
/// the slow of the chill debuff. The sources differ from upstream (`Chill`), because `CurrentChill`
/// reads only the slow of the chill debuff, which upstream computes before this pass.
pub(in crate::calc) fn apply_enemy_self_slows(env: &mut Env) {
    let chill_max = env.game_const("ChillMaxEffect", 50.0);
    add_self_slows(&mut env.enemy_db, chill_max);
}

fn add_self_slows(enemy_db: &mut ModDB<'static>, chill_max: f64) {
    let cfg = EvalConfig::default();
    // `GetCondition` also honours `Condition:<name>` flag modifiers (`CalcSetup.lua:88`).
    let condition = |db: &ModDB<'static>, name: &str| db.get_condition(name, &cfg);
    let self_effect = 1.0 + enemy_db.sum(ModType::Inc, &["SelfChillEffect"], &cfg) / 100.0;
    let self_effect = self_effect * enemy_db.more(&["SelfChillEffect"], &cfg);
    if condition(enemy_db, "Chilled") {
        let chill_value = match enemy_db.override_val(&["ChillVal"], &cfg) {
            Some(ModValue::Number(value)) => value,
            _ => 30.0,
        };
        let chilled_self = if condition(enemy_db, "ChilledSelf") {
            enemy_db.sum(ModType::Inc, &["EnemyChillMagnitude"], &cfg) / 100.0
        } else {
            0.0
        };
        let max = match enemy_db.override_val(&["ChillMax"], &cfg) {
            Some(ModValue::Number(value)) => value,
            _ => chill_max,
        };
        let effect = (chill_value * (self_effect + chilled_self))
            .floor()
            .max(0.0)
            .min(max);
        let sign = if enemy_db.flag(&["SelfChillEffectIsReversed"], &cfg) {
            1.0
        } else {
            -1.0
        };
        enemy_db.add_mod(
            Mod::number("ActionSpeed", ModType::Inc, effect * sign).with_source("Self Chill"),
        );
    }
    if condition(enemy_db, "Frozen") {
        let effect = (70.0 * self_effect).floor().max(0.0);
        enemy_db
            .add_mod(Mod::number("ActionSpeed", ModType::Inc, -effect).with_source("Self Freeze"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn self_slow(enemy_db: &mut ModDB<'static>) -> f64 {
        add_self_slows(enemy_db, 50.0);
        enemy_db.sum(ModType::Inc, &["ActionSpeed"], &EvalConfig::default())
    }

    #[test]
    fn enemy_self_chill_and_freeze_follow_condition_flag_mods() {
        let mut enemy_db = ModDB::new();
        enemy_db.add_mod(Mod::flag("Condition:Chilled"));
        enemy_db.add_mod(Mod::flag("Condition:Frozen"));
        // Chill slows by 30 and Freeze by 70.
        assert!((self_slow(&mut enemy_db) + 100.0).abs() < 1e-9);
    }

    #[test]
    fn enemy_without_chilled_or_frozen_condition_has_no_self_slow() {
        assert!(self_slow(&mut ModDB::new()).abs() < 1e-9);
    }
}
