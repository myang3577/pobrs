//! Hit stats of the main skill that other stats build on: base damage ranges, critical strike
//! effect, double and triple damage, ailment and knockback chances, and enemy regeneration.

use pob_core::mod_db::{EvalConfig, ModFlags, ModStore, ModType};

use super::damage::{base_range, double_triple};
use super::skill::MainSkill;
use crate::calc::output::Poe1CalcOutput;
use crate::calc::setup::Env;
use crate::calc::weapon::DAMAGE_TYPES;

/// Elemental ailments that `CalcOffence.lua` handles beside ignite.
const AILMENTS: [&str; 6] = ["Chill", "Freeze", "Shock", "Scorch", "Brittle", "Sap"];

pub(super) fn calculate(
    env: &Env<'_>,
    skill: &MainSkill<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    out: &mut Poe1CalcOutput,
) {
    let sum = |name: &str| db.sum(ModType::Base, &[name], cfg);
    let hit = cfg.flags.contains(ModFlags::HIT);
    for (index, kind) in DAMAGE_TYPES.iter().enumerate() {
        let (min, max) = base_range(env, skill, db, cfg, index);
        out.set(&format!("{kind}MinBase"), min);
        out.set(&format!("{kind}MaxBase"), max);
    }
    let crit = out.stat("CritChance") / 100.0;
    out.set("CritEffect", 1.0 - crit + crit * out.stat("CritMultiplier"));
    out.set(
        "BonusCritDotMultiplier",
        (sum("CritMultiplier") - 50.0) * sum("CritMultiplierAppliesToDegen") / 10_000.0,
    );
    let (double, triple) = double_triple(env, db, cfg, out.stat("CritChance"));
    out.set("DoubleDamageChance", double);
    out.set("TripleDamageChance", triple);
    out.set(
        "DoubleDamageChanceOnCrit",
        sum("DoubleDamageChanceOnCrit").min(100.0),
    );
    out.set(
        "TripleDamageChanceOnCrit",
        sum("TripleDamageChanceOnCrit").min(100.0),
    );
    out.set("DoubleDamageEffect", double / 100.0);
    out.set("TripleDamageEffect", 2.0 * triple / 100.0);
    out.set(
        "ScaledDamageEffect",
        1.0 + double / 100.0 + 2.0 * triple / 100.0,
    );
    ailment_chances(db, cfg, out);
    let knockback = if hit && !db.flag(&["CannotKnockback"], cfg) {
        sum("EnemyKnockbackChance")
    } else {
        0.0
    };
    out.set("KnockbackChanceOnHit", knockback);
    out.set("KnockbackChanceOnCrit", knockback);
    for resource in ["Life", "Mana", "EnergyShield"] {
        let regen = env
            .enemy_db
            .sum(ModType::Inc, &[&format!("{resource}Regen")], cfg);
        out.set(&format!("Enemy{resource}Regen"), regen);
    }
}

/// Chances of the elemental ailments on hit and on critical strike.
fn ailment_chances(db: &dyn ModStore, cfg: &EvalConfig, out: &mut Poe1CalcOutput) {
    let hit = cfg.flags.contains(ModFlags::HIT);
    for ailment in AILMENTS {
        let chance = if ailment == "Chill" {
            100.0
        } else {
            db.sum(ModType::Base, &[&format!("Enemy{ailment}Chance")], cfg)
        };
        let allowed = hit && !db.flag(&[&format!("Cannot{ailment}")], cfg);
        let on_hit = if allowed { chance.min(100.0) } else { 0.0 };
        let on_crit = if !allowed {
            0.0
        } else if db.flag(&[&format!("CritsDontAlways{ailment}")], cfg)
            || (matches!(ailment, "Scorch" | "Brittle" | "Sap")
                && !db.flag(&["CritAlwaysAltAilments"], cfg))
        {
            on_hit
        } else {
            100.0
        };
        out.set(&format!("{ailment}ChanceOnHit"), on_hit);
        out.set(&format!("{ailment}ChanceOnCrit"), on_crit);
    }
}
