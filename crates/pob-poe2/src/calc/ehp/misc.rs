//! Damage reduction, avoidance, and threshold outputs (`CalcDefence.lua:1908-2100`, `2740-2775`).

use pob_core::mod_db::{ModStore, ModType};

use super::super::output::CalcOutput;
use super::super::setup::Env;
use super::{TYPE_NAMES, cfg, is_ele, number};

/// Default `data.misc.AvoidChanceCap`.
const AVOID_CHANCE_CAP: f64 = 75.0;
/// Default `data.misc.DamageReductionCap`.
const DAMAGE_REDUCTION_CAP: f64 = 90.0;

fn sum(env: &Env, names: &[&str]) -> f64 {
    env.db.sum(ModType::Base, names, &cfg())
}

fn flag(env: &Env, name: &str) -> bool {
    env.db.flag(&[name], &cfg())
}

fn damage_reduction(env: &Env, out: &mut CalcOutput) {
    let global_max = env
        .db
        .max_val(&["DamageReductionMax"], &cfg())
        .unwrap_or_else(|| env.misc("DamageReductionCap", DAMAGE_REDUCTION_CAP));
    out.set("DamageReductionMax", global_max);
    for (idx, name) in TYPE_NAMES.iter().enumerate() {
        let type_max = env
            .db
            .max_val(&[&format!("{name}DamageReductionMax")], &cfg())
            .unwrap_or_else(|| env.misc("DamageReductionCap", DAMAGE_REDUCTION_CAP))
            .min(global_max);
        out.set(&format!("{name}DamageReductionMax"), type_max);
        let mut names = vec![format!("{name}DamageReduction")];
        if is_ele(idx) {
            names.push("ElementalDamageReduction".to_owned());
        }
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        let base = sum(env, &names).max(0.0).min(type_max);
        let when_hit = (base + sum(env, &[&format!("{name}DamageReductionWhenHit")])).min(type_max);
        out.set(&format!("Base{name}DamageReduction"), base);
        out.set(&format!("Base{name}DamageReductionWhenHit"), when_hit);
    }
}

/// A chance that an immunity flag sets to 100.
fn avoid_or_immune(env: &Env, immune: &[&str], avoid: &[&str]) -> f64 {
    if env.db.flag(immune, &cfg()) {
        100.0
    } else {
        sum(env, avoid).min(100.0)
    }
}

fn avoidance(env: &Env, out: &mut CalcOutput) {
    let cap = env.misc("AvoidChanceCap", AVOID_CHANCE_CAP);
    let mut specific = false;
    for name in TYPE_NAMES {
        let chance = sum(env, &[&format!("Avoid{name}DamageChance")]).min(cap);
        specific |= chance > 0.0;
        out.set(&format!("Avoid{name}DamageChance"), chance);
    }
    out.set_flag("specificTypeAvoidance", specific);
    for name in ["AvoidProjectilesChance", "AvoidAllDamageFromHitsChance"] {
        out.set(name, sum(env, &[name]).min(cap));
    }
    out.set(
        "BlindAvoidChance",
        avoid_or_immune(env, &["BlindImmune"], &["AvoidBlind"]),
    );
    out.set(
        "ImpaleAvoidChance",
        avoid_or_immune(env, &["ImpaleImmune"], &["AvoidImpale"]),
    );
    for ailment in ["Bleed", "Poison"] {
        let chance = avoid_or_immune(
            env,
            &[&format!("{ailment}Immune")],
            &[&format!("Avoid{ailment}"), "AvoidAilments"],
        );
        out.set(&format!("{ailment}AvoidChance"), chance.floor());
    }
    let shock_applies = flag(env, "ShockAvoidAppliesToElementalAilments");
    for ailment in ["Ignite", "Chill", "Freeze", "Shock"] {
        let extra = if shock_applies && ailment != "Shock" {
            sum(env, &["AvoidShock"])
        } else {
            0.0
        };
        let chance = if env.db.flag(
            &[&format!("{ailment}Immune"), "ElementalAilmentImmune"],
            &cfg(),
        ) {
            100.0
        } else {
            (sum(
                env,
                &[
                    &format!("Avoid{ailment}"),
                    "AvoidAilments",
                    "AvoidElementalAilments",
                ],
            ) + extra)
                .min(100.0)
        };
        out.set(&format!("{ailment}AvoidChance"), chance.floor());
    }
    let curse = avoid_or_immune(env, &["CurseImmune"], &["AvoidCurse"]);
    out.set("CurseAvoidChance", curse);
    out.set(
        "SilenceAvoidChance",
        if flag(env, "SilenceImmune") {
            100.0
        } else {
            curse
        },
    );
}

fn stun_threshold(env: &Env, out: &mut CalcOutput) {
    let life = number(out, "Life");
    let es = number(out, "EnergyShield");
    let mut base = if flag(env, "StunThresholdBasedOnEnergyShieldInsteadOfLife") {
        es * sum(env, &["StunThresholdEnergyShieldPercent"]) / 100.0
    } else if flag(env, "StunThresholdBasedOnManaInsteadOfLife") {
        number(out, "Mana") * sum(env, &["StunThresholdManaPercent"]) / 100.0
    } else if flag(env, "ChaosInoculation") {
        sum(env, &["Life"])
    } else {
        life
    };
    if flag(env, "AddESToStunThreshold") {
        base += es * sum(env, &["ESToStunThresholdPercent"]) / 100.0;
    }
    let inc = 1.0 + env.db.sum(ModType::Inc, &["StunThreshold"], &cfg()) / 100.0;
    let more = env.db.more(&["StunThreshold"], &cfg());
    out.set(
        "StunThreshold",
        (base + sum(env, &["StunThreshold"])) * inc * more,
    );
}

/// Writes the damage reduction, avoidance, ailment threshold and stun threshold outputs. Needs
/// the life, mana and energy shield outputs.
pub(in crate::calc) fn emit_misc_defence(env: &Env, out: &mut CalcOutput) {
    damage_reduction(env, out);
    avoidance(env, out);
    out.set(
        "AilmentThreshold",
        env.db.combine(&["AilmentThreshold"], &cfg()),
    );
    stun_threshold(env, out);
}

/// Writes `StunAvoidChance`: energy shield above the total hit taken halves the stun chance.
pub(super) fn stun_avoid_chance(env: &Env, out: &mut CalcOutput, total_taken_hit: f64) {
    let mut not_avoided = if flag(env, "StunImmune") {
        0.0
    } else {
        100.0 - sum(env, &["AvoidStun"]).min(100.0)
    };
    if number(out, "EnergyShield") > total_taken_hit && !flag(env, "EnergyShieldProtectsMana") {
        not_avoided *= 0.5;
    }
    out.set("StunAvoidChance", 100.0 - not_avoided);
}
