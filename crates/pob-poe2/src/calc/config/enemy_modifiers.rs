//! Player modifiers that act on the enemy (`EnemyModifier`) and the Blind penalty of the enemy.

use pob_core::mod_db::{EvalConfig, Mod, ModStore, ModTag, ModType, ModValue};

use super::super::setup::Env;
use super::super::skill::minions::listed_mods;
use super::effects::depends_on_player;

/// Adds the `EnemyModifier` entries of the player to the enemy, and the Blind penalty of the enemy
/// (`CalcPerform.lua:744-754`). The penalty scales with the `BlindEffect` of the enemy.
pub(in crate::calc) fn apply_enemy_modifiers(env: &mut Env) {
    let cfg = EvalConfig::default();
    for mut modifier in listed_mods(env, "EnemyModifier") {
        if meets_player_conditions(env, &mut modifier) {
            env.enemy_db.add_mod(modifier);
        }
    }
    apply_deferred_mods(env);
    apply_covered_in_effects(env);
    // `CalcSetup.lua:87`: the Blind flag follows the Blinded condition, set by config or modifiers.
    env.enemy_db.add_mod(
        Mod::flag("Blind")
            .with_source("Base")
            .with_tag(ModTag::condition("Blinded")),
    );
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

/// Adds the config modifiers of the enemy that depend on the conditions of the player.
fn apply_deferred_mods(env: &mut Env) {
    super::exposure::add_exposure_conditions(env);
    for mut modifier in std::mem::take(&mut env.deferred_enemy_mods) {
        if meets_player_conditions(env, &mut modifier) {
            env.enemy_db.add_mod(modifier);
        }
    }
}

/// Covered in Ash and Covered in Frost increase the damage that the enemy takes
/// (`CalcPerform.lua:891-898`).
fn apply_covered_in_effects(env: &mut Env) {
    for (effect, stat, source) in [
        ("CoveredInAshEffect", "FireDamageTaken", "Covered in Ash"),
        (
            "CoveredInFrostEffect",
            "ColdDamageTaken",
            "Covered in Frost",
        ),
    ] {
        let effect = env
            .with_enemy()
            .sum(ModType::Base, &[effect], &EvalConfig::default());
        if effect > 0.0 {
            env.enemy_db
                .add_mod(Mod::number(stat, ModType::Inc, effect.min(20.0)).with_source(source));
        }
    }
}

/// Removes the conditions on the player, who is the enemy of the enemy, from the tags of an enemy
/// modifier. Returns `false` when the player does not meet them.
fn meets_player_conditions(env: &Env, modifier: &mut Mod) -> bool {
    let cfg = EvalConfig::default();
    let mut met = true;
    modifier.tags.retain(|tag| match tag {
        ModTag::ActorCondition {
            var: Some(var),
            neg,
            ..
        } if depends_on_player(tag) => {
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
