//! Damage multiplier chances and enemy regeneration outputs of spell hits.

use pob_core::mod_db::{ModFlags, ModStore, ModType};

use super::ExtraOffenceInput;
use crate::calc::offence::accuracy::enemy_block_chance;
use crate::calc::offence::hit::damage_effects::damage_effects;
use crate::calc::output::CalcOutput;

pub(super) fn record_spell_hit_scaling(inp: &ExtraOffenceInput<'_>, out: &mut CalcOutput) {
    let db = inp.db;
    let pass = &inp.passes[0];
    let cfg = &pass.cfg;

    let bonus_crit_dot = (db.sum(ModType::Base, &["CritMultiplier"], cfg) - 50.0)
        * db.sum(ModType::Base, &["CritMultiplierAppliesToDegen"], cfg)
        / 10000.0;
    out.set("BonusCritDotMultiplier", bonus_crit_dot);

    let effects = damage_effects(inp.env, db, cfg, pass.crit_chance);
    out.set("TripleDamageChanceOnCrit", effects.triple_chance_on_crit);
    out.set("TripleDamageChance", effects.triple_chance);
    out.set("TripleDamageEffect", effects.triple_effect);
    out.set("DoubleDamageChanceOnCrit", effects.double_chance_on_crit);
    out.set("DoubleDamageChance", effects.double_chance);
    out.set("DoubleDamageEffect", effects.double_effect);
    out.set("ScaledDamageEffect", effects.scaled);
    out.set("FistOfWarDamageEffect", 1.0);
    out.set("AncestralCallDamageEffect", 1.0);
    out.set("AncestralEmpowermentDamageEffect", 1.0);
    out.set("AncestralEmpowermentCombinedDamageEffect", 1.0);
    // Only the damage of a hit has the multiplier (`CalcOffence.lua:4370-4407`).
    if cfg.flags.intersects(ModFlags::HIT) && pass.hits.can_deal.contains(&true) {
        out.set("allMult", effects.scaled);
    }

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
    let enemy_block = enemy_block_chance(inp.env, db, cfg, false);
    out.set("enemyBlockChance", enemy_block);
    if enemy_block > 0.0 {
        out.set_flag("enemyHasSpellBlock", true);
    }
}
