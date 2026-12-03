//! Player modifiers that act on the enemy (`EnemyModifier`) and the Blind penalty of the enemy.

use pob_core::mod_db::{EvalConfig, Mod, ModStore, ModTag, ModType, ModValue};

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
        // The parser only emits increased modifiers here.
        let (Some(ModValue::Text(name)), Some(ModValue::Number(value))) =
            (inner.get("name"), inner.get("value"))
        else {
            continue;
        };
        let source = entry.source_mod.source.clone().unwrap_or_default();
        env.enemy_db
            .add_mod(Mod::number(name, ModType::Inc, *value).with_source(&source));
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
    let cfg = EvalConfig::default();
    let condition = |env: &Env, name: &str| env.enemy_db.state.conditions.get(name) == Some(&true);
    let self_effect = 1.0 + env.enemy_db.sum(ModType::Inc, &["SelfChillEffect"], &cfg) / 100.0;
    let self_effect = self_effect * env.enemy_db.more(&["SelfChillEffect"], &cfg);
    if condition(env, "Chilled") {
        let chill_value = match env.enemy_db.override_val(&["ChillVal"], &cfg) {
            Some(ModValue::Number(value)) => value,
            _ => 30.0,
        };
        let chilled_self = if condition(env, "ChilledSelf") {
            env.enemy_db
                .sum(ModType::Inc, &["EnemyChillMagnitude"], &cfg)
                / 100.0
        } else {
            0.0
        };
        let max = match env.enemy_db.override_val(&["ChillMax"], &cfg) {
            Some(ModValue::Number(value)) => value,
            _ => env.game_const("ChillMaxEffect", 50.0),
        };
        let effect = (chill_value * (self_effect + chilled_self))
            .floor()
            .max(0.0)
            .min(max);
        let sign = if env.enemy_db.flag(&["SelfChillEffectIsReversed"], &cfg) {
            1.0
        } else {
            -1.0
        };
        env.enemy_db.add_mod(
            Mod::number("ActionSpeed", ModType::Inc, effect * sign).with_source("Self Chill"),
        );
    }
    if condition(env, "Frozen") {
        let effect = (70.0 * self_effect).floor().max(0.0);
        env.enemy_db
            .add_mod(Mod::number("ActionSpeed", ModType::Inc, -effect).with_source("Self Freeze"));
    }
}
