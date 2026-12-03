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
    let effect = 1.0
        + env
            .enemy_db
            .sum(ModType::Inc, &["BlindEffect", "BuffEffectOnSelf"], &cfg)
            / 100.0;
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
