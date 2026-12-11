//! Player modifiers that act on the enemy (`EnemyModifier`) and the Blind penalty of the enemy.

use pob_core::mod_db::{EvalConfig, Mod, ModStore, ModTag, ModType, ModValue};

use super::super::setup::Env;
use super::super::skill::minions::listed_mods;

/// Adds the `EnemyModifier` entries of the actor to its enemy (`CalcPerform.lua:632-645`).
pub(super) fn add_enemy_modifiers(env: &mut Env) {
    for mut modifier in listed_mods(env, "EnemyModifier") {
        if meets_player_conditions(env, &mut modifier) {
            env.enemy_db.add_mod(modifier);
        }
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

/// Removes the conditions on the player, who is the enemy of the enemy, from the tags of an enemy
/// modifier. Returns `false` when the player does not meet them.
fn meets_player_conditions(env: &Env, modifier: &mut Mod) -> bool {
    let cfg = EvalConfig::default();
    let mut met = true;
    modifier.tags.retain(|tag| match tag {
        ModTag::ActorCondition {
            actor: Some(actor),
            var: Some(var),
            neg,
        } if actor == "enemy" => {
            let own = ModTag::Condition {
                var: var.clone(),
                neg: *neg,
            };
            let probe = Mod::flag(&modifier.name).with_tag(own);
            met &= env.db.eval_mod(&probe, &cfg).is_some();
            false
        }
        _ => true,
    });
    met
}
