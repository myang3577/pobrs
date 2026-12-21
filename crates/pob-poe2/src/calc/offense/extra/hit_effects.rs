//! Damage multiplier chances and enemy regeneration of the hits of one pass
//! (`CalcOffence.lua:4370-4407`).

use pob_core::mod_db::{ModFlags, ModStore, ModType};

use super::ExtraOffenseInput;
use crate::calc::offense::HandResult;
use crate::calc::offense::accuracy::enemy_block_chance;
use crate::calc::offense::burst;
use crate::calc::offense::hit::damage_effects::damage_effects;
use crate::calc::output::CalcOutput;

/// Writes the hit effects of `pass` in the output table `prefix`: empty for a spell, or the table
/// of a weapon.
pub(super) fn record_hit_effects(
    inp: &ExtraOffenseInput<'_>,
    pass: &HandResult,
    prefix: &str,
    out: &mut CalcOutput,
) {
    let db = inp.db;
    let cfg = &pass.cfg;
    let mut set = |name: &str, value: f64| out.set(&format!("{prefix}{name}"), value);

    let bonus_crit_dot = (db.sum(ModType::Base, &["CritMultiplier"], cfg) - 50.0)
        * db.sum(ModType::Base, &["CritMultiplierAppliesToDegen"], cfg)
        / 10000.0;
    set("BonusCritDotMultiplier", bonus_crit_dot);

    let effects = damage_effects(inp.env, db, cfg, pass.crit_chance);
    set("TripleDamageChanceOnCrit", effects.triple_chance_on_crit);
    set("TripleDamageChance", effects.triple_chance);
    set("TripleDamageEffect", effects.triple_effect);
    set("DoubleDamageChanceOnCrit", effects.double_chance_on_crit);
    set("DoubleDamageChance", effects.double_chance);
    set("DoubleDamageEffect", effects.double_effect);
    set("ScaledDamageEffect", effects.scaled);
    set("FistOfWarDamageEffect", 1.0);
    set("AncestralCallDamageEffect", 1.0);
    set("AncestralEmpowermentDamageEffect", 1.0);
    set("AncestralEmpowermentCombinedDamageEffect", 1.0);
    let aftershock = burst::aftershock_chance(db, cfg, inp.setup);
    if let Some(chance) = aftershock {
        set("AftershockChance", chance);
    }
    set("AftershockEffect", 1.0 + aftershock.unwrap_or(0.0) / 100.0);
    // Only the damage of a hit has the multiplier (`CalcOffence.lua:4370-4407`).
    if cfg.flags.intersects(ModFlags::HIT) && pass.hits.can_deal.contains(&true) {
        set("allMult", effects.scaled);
    }
    let enemy = &inp.env.enemy_db;
    set(
        "EnemyLifeRegen",
        enemy.sum(ModType::Inc, &["LifeRegen"], cfg),
    );
    set(
        "EnemyManaRegen",
        enemy.sum(ModType::Inc, &["ManaRegen"], cfg),
    );
    set(
        "EnemyEnergyShieldRegen",
        enemy.sum(ModType::Inc, &["EnergyShieldRegen"], cfg),
    );
}

/// Writes the block chance of the enemy against a spell. An attack has it in the table of each
/// weapon.
pub(super) fn record_spell_block(inp: &ExtraOffenseInput<'_>, out: &mut CalcOutput) {
    let enemy_block = enemy_block_chance(inp.env, inp.db, &inp.passes[0].cfg, false);
    out.set("enemyBlockChance", enemy_block);
    if enemy_block > 0.0 {
        out.set_flag("enemyHasSpellBlock", true);
    }
}
