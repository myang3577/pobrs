//! Resistances, blocking, suppression, movement, and regeneration (`CalcDefence`).

use pob_core::mod_db::{ModStore, ModType};

use super::{cfg, flag};
use crate::calc::modlib::{modifier, round};
use crate::calc::output::Poe1CalcOutput;
use crate::calc::setup::Env;

const MAX_RESIST_CAP: f64 = 90.0;
const RESIST_FLOOR: f64 = -200.0;
const DAMAGE_REDUCTION_CAP: f64 = 90.0;
const TEMPORAL_CHAINS_CAP: f64 = 75.0;
const ES_RECHARGE_BASE: f64 = 2000.0 / 60.0 / 100.0;

/// Sets `<Element>Resist`, `ResistTotal`, `ResistOverCap`, `ResistOver75`, and the maximum.
pub(super) fn resistances(env: &mut Env<'_>, out: &mut Poe1CalcOutput) {
    let cfg = cfg();
    for element in ["Fire", "Cold", "Lightning", "Chaos"] {
        let names_of = |suffix: &str| {
            let mut names = vec![format!("{element}{suffix}")];
            if element != "Chaos" {
                names.push(format!("Elemental{suffix}"));
            }
            names
        };
        let resist = names_of("Resist");
        let resist: Vec<&str> = resist.iter().map(String::as_str).collect();
        let max_names = names_of("ResistMax");
        let max_names: Vec<&str> = max_names.iter().map(String::as_str).collect();
        let max = env
            .db
            .override_val(&[&format!("{element}ResistMax")], &cfg)
            .and_then(|v| v.as_number())
            .unwrap_or_else(|| MAX_RESIST_CAP.min(env.db.sum(ModType::Base, &max_names, &cfg)))
            .trunc();
        let total = env
            .db
            .override_val(&[&format!("{element}Resist")], &cfg)
            .and_then(|v| v.as_number())
            .unwrap_or_else(|| {
                let base = env.db.sum(ModType::Base, &resist, &cfg);
                base * modifier(&env.db, &cfg, &resist).max(0.0)
            })
            .trunc();
        out.set(
            &format!("{element}Resist"),
            total.min(max).max(RESIST_FLOOR),
        );
        out.set(&format!("{element}ResistTotal"), total);
        out.set(&format!("{element}ResistOverCap"), (total - max).max(0.0));
        env.db
            .state
            .set_stat(&format!("{element}ResistOverCap"), (total - max).max(0.0));
        out.set(
            &format!("{element}ResistOver75"),
            (total.min(max) - 75.0).max(0.0),
        );
        out.set(&format!("{element}ResistMax"), max);
        out.set(
            &format!("Missing{element}Resist"),
            (max - total.min(max)).max(0.0),
        );
        env.db.state.set_stat(
            &format!("{element}Resist"),
            out.stat(&format!("{element}Resist")),
        );
    }
}

/// Sets block, spell block, and spell suppression chances.
pub(super) fn blocking(env: &mut Env<'_>, out: &mut Poe1CalcOutput) {
    let cfg = cfg();
    let sum = |names: &[&str]| env.db.sum(ModType::Base, names, &cfg);
    let max = sum(&["BlockChanceMax"]);
    let spell_max = if flag(env, "SpellBlockChanceMaxIsBlockChanceMax") {
        max
    } else {
        sum(&["SpellBlockChanceMax"])
    };
    let inc = env.db.sum(ModType::Inc, &["BlockChance"], &cfg);
    let more = env.db.more(&["BlockChance"], &cfg);
    let shield = env
        .item("Weapon 2")
        .and_then(|item| item.defences)
        .map_or(0.0, |d| d.block);
    let block = if flag(env, "MaxBlockIfNotBlockedRecently") {
        max
    } else {
        round((shield + sum(&["BlockChance"])) * (1.0 + inc / 100.0) * more).min(max)
    };
    let spell = if flag(env, "SpellBlockChanceIsBlockChance") {
        block.min(spell_max)
    } else {
        round(sum(&["SpellBlockChance"]) * (1.0 + inc / 100.0) * more).min(spell_max)
    };
    out.set("BlockChanceMax", max);
    out.set("SpellBlockChanceMax", spell_max);
    out.set("ShieldBlockChance", shield);
    out.set("BlockChance", block);
    out.set("SpellBlockChance", spell);
    out.set("BlockChanceOverCap", 0.0);
    let suppression = env
        .db
        .override_val(&["SpellSuppressionChance"], &cfg)
        .and_then(|v| v.as_number())
        .unwrap_or_else(|| sum(&["SpellSuppressionChance"]));
    out.set("SpellSuppressionChance", suppression.min(100.0));
}

/// Sets movement speed, action speed, and base damage reduction.
pub(super) fn misc(env: &mut Env<'_>, out: &mut Poe1CalcOutput) {
    let cfg = cfg();
    let sum = |name: &str| env.db.sum(ModType::Base, &[name], &cfg);
    let inc = |name: &str| env.db.sum(ModType::Inc, &[name], &cfg);
    let chains = inc("TemporalChainsActionSpeed").max(-TEMPORAL_CHAINS_CAP);
    let action = (1.0 + (chains + inc("ActionSpeed")) / 100.0)
        .max(env.db.max_val(&["MinimumActionSpeed"], &cfg).unwrap_or(0.0) / 100.0);
    let mut movement = env
        .db
        .override_val(&["MovementSpeed"], &cfg)
        .and_then(|v| v.as_number())
        .unwrap_or_else(|| modifier(&env.db, &cfg, &["MovementSpeed"]));
    if flag(env, "MovementSpeedCannotBeBelowBase") {
        movement = movement.max(1.0);
    }
    out.set("ActionSpeedMod", action);
    out.set("MovementSpeedMod", movement);
    out.set("EffectiveMovementSpeedMod", movement * action);
    out.set("DamageReductionMax", DAMAGE_REDUCTION_CAP);
    let physical = sum("PhysicalDamageReduction").clamp(0.0, DAMAGE_REDUCTION_CAP);
    out.set("BasePhysicalDamageReduction", physical);
    let elemental = sum("ElementalDamageReduction").max(0.0);
    for kind in ["Fire", "Cold", "Lightning"] {
        let reduction = (sum(&format!("{kind}DamageReduction")) + elemental).max(0.0);
        out.set(
            &format!("Base{kind}DamageReduction"),
            reduction.min(DAMAGE_REDUCTION_CAP),
        );
    }
    let chaos = sum("ChaosDamageReduction").clamp(0.0, DAMAGE_REDUCTION_CAP);
    out.set("BaseChaosDamageReduction", chaos);
}

/// Sets life, mana, and energy shield regeneration and energy shield recharge.
pub(super) fn regeneration(env: &mut Env<'_>, out: &mut Poe1CalcOutput) {
    let cfg = cfg();
    for (resource, key) in [
        ("Mana", "ManaRegen"),
        ("Life", "LifeRegen"),
        ("EnergyShield", "EnergyShieldRegen"),
    ] {
        let pool = out.stat(resource);
        let regen = if flag(env, &format!("No{key}")) || flag(env, &format!("CannotGain{resource}"))
        {
            0.0
        } else {
            let base = env.db.sum(ModType::Base, &[key], &cfg)
                + pool * env.db.sum(ModType::Base, &[&format!("{key}Percent")], &cfg) / 100.0;
            let inc = env.db.sum(ModType::Inc, &[key], &cfg);
            round(base * (1.0 + inc / 100.0) * env.db.more(&[key], &cfg) * 10.0) / 10.0
        };
        out.set(key, regen);
    }
    let recharge = if flag(env, "NoEnergyShieldRecharge") || flag(env, "CannotGainEnergyShield") {
        0.0
    } else {
        let inc = env.db.sum(ModType::Inc, &["EnergyShieldRecharge"], &cfg);
        let more = env.db.more(&["EnergyShieldRecharge"], &cfg);
        round(out.stat("EnergyShield") * ES_RECHARGE_BASE * (1.0 + inc / 100.0) * more)
    };
    out.set("EnergyShieldRecharge", recharge);
}
