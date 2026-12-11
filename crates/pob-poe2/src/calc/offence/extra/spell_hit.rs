//! Damage multiplier chances and enemy regeneration outputs of spell hits.

use pob_core::mod_db::{ModStore, ModType};

use super::ExtraOffenceInput;
use crate::calc::damage::TYPES;
use crate::calc::offence::accuracy::enemy_block_chance;
use crate::calc::output::CalcOutput;

pub(super) fn record_spell_hit_scaling(inp: &ExtraOffenceInput<'_>, out: &mut CalcOutput) {
    let db = inp.db;
    let pass = &inp.passes[0];
    let cfg = &pass.cfg;
    let crit = pass.crit_chance / 100.0;

    let bonus_crit_dot = (db.sum(ModType::Base, &["CritMultiplier"], cfg) - 50.0)
        * db.sum(ModType::Base, &["CritMultiplierAppliesToDegen"], cfg)
        / 10000.0;
    out.set("BonusCritDotMultiplier", bonus_crit_dot);

    let triple_crit = db
        .sum(ModType::Base, &["TripleDamageChanceOnCrit"], cfg)
        .min(100.0);
    let triple_chance = (db.sum(ModType::Base, &["TripleDamageChance"], cfg)
        + inp
            .env
            .enemy_db
            .sum(ModType::Base, &["SelfTripleDamageChance"], cfg)
        + triple_crit * crit)
        .min(100.0);
    let triple_effect = 2.0 * triple_chance / 100.0;

    let double_crit = db
        .sum(ModType::Base, &["DoubleDamageChanceOnCrit"], cfg)
        .min(100.0);
    let mut double_chance = (db.sum(ModType::Base, &["DoubleDamageChance"], cfg)
        + inp
            .env
            .enemy_db
            .sum(ModType::Base, &["SelfDoubleDamageChance"], cfg)
        + double_crit * crit)
        .min(100.0);
    if triple_chance > 0.0 {
        double_chance = (double_chance - triple_chance * double_chance / 100.0).max(0.0);
    }
    let double_effect = double_chance / 100.0;
    let scaled_effect = 1.0 + double_effect + triple_effect;

    out.set("TripleDamageChanceOnCrit", triple_crit);
    out.set("TripleDamageChance", triple_chance);
    out.set("TripleDamageEffect", triple_effect);
    out.set("DoubleDamageChanceOnCrit", double_crit);
    out.set("DoubleDamageChance", double_chance);
    out.set("DoubleDamageEffect", double_effect);
    out.set("ScaledDamageEffect", scaled_effect);
    out.set("FistOfWarDamageEffect", 1.0);
    out.set("AncestralCallDamageEffect", 1.0);
    out.set("AncestralEmpowermentDamageEffect", 1.0);
    out.set("AncestralEmpowermentCombinedDamageEffect", 1.0);
    out.set("allMult", scaled_effect);

    out.set(
        "EnemyLifeRegen",
        inp.env.enemy_db.sum(ModType::Inc, &["LifeRegen"], cfg),
    );
    out.set(
        "EnemyManaRegen",
        inp.env.enemy_db.sum(ModType::Inc, &["ManaRegen"], cfg),
    );
    out.set(
        "EnemyEnergyShieldRegen",
        inp.env
            .enemy_db
            .sum(ModType::Inc, &["EnergyShieldRegen"], cfg),
    );
    out.set(
        "enemyBlockChance",
        enemy_block_chance(inp.env, db, cfg, false),
    );
}

/// Writes the mitigation of each damage type that the hit deals (`<Type>EffMult`).
pub(super) fn record_effective_mults(inp: &ExtraOffenceInput<'_>, out: &mut CalcOutput) {
    let hits = &inp.passes[0].hits;
    for (index, kind) in TYPES.iter().enumerate() {
        if hits.stored_hit_avg[index] != 0.0 {
            out.set(&format!("{kind}EffMult"), hits.effective_mult(index));
        }
    }
}
