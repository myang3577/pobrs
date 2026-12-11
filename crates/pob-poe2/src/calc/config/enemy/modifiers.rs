//! Player modifiers that act on the enemy (`EnemyModifier`) and the Blind penalties.

use pob_core::mod_db::{EvalConfig, Mod, ModStore, ModTag, ModType};

use crate::calc::config::effects::depends_on_player;
use crate::calc::setup::Env;
use crate::calc::skill::minions::listed_mods;

/// Adds the `EnemyModifier` entries of the actor to its enemy (`CalcPerform.lua:632-645`).
pub(in crate::calc::config) fn add_enemy_modifiers(env: &mut Env) {
    for mut modifier in listed_mods(env, "EnemyModifier") {
        if meets_player_conditions(env, &mut modifier) {
            env.enemy_db.add_mod(modifier);
        }
    }
}

/// Adds the `EnemyModifier` entries of the player to the enemy, and the Blind penalties
/// (`CalcPerform.lua:744-754`).
pub(in crate::calc) fn apply_enemy_modifiers(env: &mut Env) {
    add_enemy_modifiers(env);
    apply_deferred_mods(env);
    apply_covered_in_effects(env);
    super::super::condition_effects::apply_blind(&mut env.enemy_db);
    super::super::condition_effects::apply_blind(&mut env.db);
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
