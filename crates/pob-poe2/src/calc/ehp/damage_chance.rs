//! Chance to take damage from a hit of the configured enemy damage type.

use super::avoidance::apply_unlucky_worst_of;
use super::{TYPE_COUNT, TYPE_NAMES, number, unlucky_worst_of};
use crate::calc::output::CalcOutput;
use crate::calc::setup::Env;

pub(super) struct DamageChanceInfo {
    pub configured_damage_chance: f64,
    pub per_type_mult: [f64; TYPE_COUNT],
    pub gain_on_hit: [f64; 4],
}

pub(super) fn configured_damage_chance(
    env: &Env,
    out: &CalcOutput,
    effective_deflect_multi: f64,
) -> DamageChanceInfo {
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
    let common = block_fail * supp_mult * effective_deflect_multi;
    let per_type_avoid = per_type_avoidance(env, out, cat);
    let avg_avoid = per_type_avoid.iter().sum::<f64>() / 5.0;
    DamageChanceInfo {
        configured_damage_chance: 100.0 * common * (1.0 - avg_avoid / 100.0),
        per_type_mult: std::array::from_fn(|i| common * (1.0 - per_type_avoid[i] / 100.0)),
        gain_on_hit: gain_on_hit(env, out, cat, block_chance),
    }
}

fn gain_on_hit(env: &Env, out: &CalcOutput, category: &str, block: f64) -> [f64; 4] {
    if env.config.flag("DisableEHPGainOnBlock") == Some(true) {
        return [0.0; 4];
    }
    let spell_share = match category {
        "Average" => 0.5,
        "Spell" | "SpellProjectile" => 1.0,
        _ => 0.0,
    };
    let suppress = number(out, "EffectiveSpellSuppressionChance") / 100.0 * spell_share;
    [
        number(out, "LifeOnBlock") * block + number(out, "LifeOnSuppress") * suppress,
        number(out, "ManaOnBlock") * block,
        (number(out, "EnergyShieldOnBlock")
            + number(out, "EnergyShieldOnSpellBlock") * spell_share)
            * block
            + number(out, "EnergyShieldOnSuppress") * suppress,
        number(out, "WardOnBlock") * block,
    ]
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

/// Avoidance chance per damage type when avoidance depends on the type.
fn per_type_avoidance(env: &Env, out: &CalcOutput, cat: &str) -> [f64; TYPE_COUNT] {
    if out.flag("specificTypeAvoidance") != Some(true) {
        return [0.0; TYPE_COUNT];
    }
    let cap = env.misc("AvoidChanceCap", 75.0);
    let extra = match cat {
        "Projectile" | "SpellProjectile" => number(out, "AvoidProjectilesChance"),
        "Average" => number(out, "AvoidProjectilesChance") / 2.0,
        _ => 0.0,
    };
    let worst = unlucky_worst_of(env);
    std::array::from_fn(|i| {
        let avoid = (number(out, &format!("Avoid{}DamageChance", TYPE_NAMES[i])) + extra).min(cap);
        apply_unlucky_worst_of(avoid, worst)
    })
}
