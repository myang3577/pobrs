//! Chance to take damage from a hit of the configured enemy damage type.

use super::avoidance::apply_unlucky_worst_of;
use super::{TYPE_NAMES, number, unlucky_worst_of};
use crate::calc::output::CalcOutput;
use crate::calc::setup::Env;

pub(super) fn configured_damage_chance(
    env: &Env,
    out: &CalcOutput,
    effective_deflect_multi: f64,
) -> f64 {
    let cat = env.config.text("enemyDamageType").unwrap_or("Average");
    let block_chance = match cat {
        "Melee" | "Untyped" => number(out, "EffectiveBlockChance"),
        "Projectile" | "Spell" | "SpellProjectile" => {
            number(out, &format!("Effective{cat}BlockChance"))
        }
        _ => number(out, "EffectiveAverageBlockChance"),
    } / 100.0;
    let block_fail = 1.0 - block_chance * number(out, "BlockEffect") / 100.0;
    let supp_mult = suppression_multiplier(out, cat);
    let avg_avoid = average_avoidance(env, out, cat);
    100.0 * (block_fail * supp_mult * effective_deflect_multi * (1.0 - avg_avoid / 100.0))
}

fn suppression_multiplier(out: &CalcOutput, cat: &str) -> f64 {
    if !matches!(cat, "Spell" | "SpellProjectile" | "Average") {
        return 1.0;
    }
    let mut sc = number(out, "EffectiveSpellSuppressionChance") / 100.0;
    if sc >= 1.0 {
        return 1.0;
    }
    if cat == "Average" {
        sc /= 2.0;
    }
    1.0 - sc * number(out, "SpellSuppressionEffect") / 100.0
}

/// Average avoidance chance of the damage types when avoidance depends on the type.
fn average_avoidance(env: &Env, out: &CalcOutput, cat: &str) -> f64 {
    if out.flag("specificTypeAvoidance") != Some(true) {
        return 0.0;
    }
    let cap = env.misc("AvoidChanceCap", 75.0);
    let extra = match cat {
        "Projectile" | "SpellProjectile" => number(out, "AvoidProjectilesChance"),
        "Average" => number(out, "AvoidProjectilesChance") / 2.0,
        _ => 0.0,
    };
    let worst = unlucky_worst_of(env);
    let sum: f64 = TYPE_NAMES
        .iter()
        .map(|t| {
            let avoid = (number(out, &format!("Avoid{t}DamageChance")) + extra).min(cap);
            apply_unlucky_worst_of(avoid, worst)
        })
        .sum();
    sum / 5.0
}
