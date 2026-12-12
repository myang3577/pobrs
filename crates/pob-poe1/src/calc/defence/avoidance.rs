//! Status immunities, ailment avoidance, effects and durations on self, and recovery on block
//! (`CalcDefence.lua:1570`).

use pob_core::mod_db::{Mod, ModStore, ModTag, ModType};

use super::super::breakdown::calcs::defence as calcs;
use super::super::{modlib::modifier, output::Poe1CalcOutput, setup::Env};
use super::{cfg, flag};

const AILMENTS: [&str; 9] = [
    "Bleed", "Poison", "Ignite", "Chill", "Freeze", "Shock", "Scorch", "Brittle", "Sap",
];
const NON_ELEMENTAL: [&str; 2] = ["Bleed", "Poison"];

fn sum(env: &Env<'_>, names: &[&str]) -> f64 {
    env.db.sum(ModType::Base, names, &cfg())
}

fn inc(env: &Env<'_>, names: &[&str]) -> f64 {
    env.db.sum(ModType::Inc, names, &cfg())
}

fn more(env: &Env<'_>, names: &[&str]) -> f64 {
    env.db.more(names, &cfg())
}

fn is_elemental_ailment(ailment: &str) -> bool {
    !NON_ELEMENTAL.contains(&ailment)
}

/// Recovery on block and suppression.
fn recovery(env: &Env<'_>, out: &mut Poe1CalcOutput) {
    let outside_leech = flag(env, "CannotRecoverLifeOutsideLeech");
    for name in ["LifeOnBlock", "LifeOnSuppress"] {
        out.set(
            name,
            if outside_leech {
                0.0
            } else {
                sum(env, &[name])
            },
        );
    }
    for name in [
        "ManaOnBlock",
        "EnergyShieldOnBlock",
        "EnergyShieldOnSpellBlock",
        "EnergyShieldOnSuppress",
    ] {
        out.set(name, sum(env, &[name]));
    }
}

/// `ArmourDefense`, including the Foulborn Ancestral Vision spell suppression conversion.
fn armour_defense(env: &mut Env<'_>, out: &mut Poe1CalcOutput) {
    if flag(env, "SpellSuppressionAppliesToChanceToDefendWithArmour") {
        let chance = sum(env, &["SpellSuppressionChance"]);
        let max_of = |env: &Env<'_>, name: &str| env.db.max_val(&[name], &cfg()).unwrap_or(0.0);
        let percent = max_of(
            env,
            "SpellSuppressionAppliesToChanceToDefendWithArmourPercent",
        );
        let armour = max_of(
            env,
            "SpellSuppressionAppliesToChanceToDefendWithArmourPercentArmour",
        ) - 100.0;
        let average = ((percent * chance) / 100.0).min(1.0) * armour;
        let minimum = ((percent * chance) / 100.0).floor().min(1.0) * armour;
        let source = "Chance to Defend from Spell Suppression";
        let max_mod = |value: f64| Mod::number("ArmourDefense", ModType::Max, value);
        env.db.add_mod(
            max_mod(armour)
                .with_tag(ModTag::condition("ArmourMax"))
                .with_source(source),
        );
        env.db.add_mod(
            max_mod(average)
                .with_tag(ModTag::condition("ArmourAvg"))
                .with_source(source),
        );
        env.db.add_mod(
            max_mod(minimum)
                .with_tag(ModTag::not_condition("ArmourMax"))
                .with_tag(ModTag::not_condition("ArmourAvg"))
                .with_source(source),
        );
    }
    let defense = env.db.max_val(&["ArmourDefense"], &cfg()).unwrap_or(0.0) / 100.0;
    out.set("ArmourDefense", defense);
    if defense > 0.0 {
        out.set("RawArmourDefense", (1.0 + defense) * 100.0);
    }
}

/// Avoidance of ailments, curses, blind, impale, and the matching immunities.
fn avoidance(env: &mut Env<'_>, out: &mut Poe1CalcOutput) {
    let immune = |env: &Env<'_>, name: &str| flag(env, name);
    out.set(
        "BlindAvoidChance",
        if immune(env, "BlindImmune") {
            100.0
        } else {
            sum(env, &["AvoidBlind"]).min(100.0)
        },
    );
    out.set(
        "ImpaleAvoidChance",
        if immune(env, "ImpaleImmune") {
            100.0
        } else {
            sum(env, &["AvoidImpale"]).min(100.0)
        },
    );
    for (key, name) in [
        ("CorruptedBloodImmunity", "CorruptedBloodImmune"),
        ("MaimImmunity", "MaimImmune"),
        ("HinderImmunity", "HinderImmune"),
        ("KnockbackImmunity", "KnockbackImmune"),
    ] {
        out.set_flag(key, immune(env, name));
    }
    if flag(env, "SpellSuppressionAppliesToAilmentAvoidance") {
        let percent = sum(env, &["SpellSuppressionAppliesToAilmentAvoidancePercent"]) / 100.0;
        let chance = sum(env, &["SpellSuppressionChance"]);
        env.db.add_mod(
            Mod::number(
                "AvoidElementalAilments",
                ModType::Base,
                (percent * chance).floor(),
            )
            .with_source("Ancestral Vision"),
        );
    }
    ailment_avoidance(env, out);
    let curse = if flag(env, "CurseImmune") {
        100.0
    } else {
        sum(env, &["AvoidCurse"]).min(100.0)
    };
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

fn ailment_avoidance(env: &Env<'_>, out: &mut Poe1CalcOutput) {
    let shock_applies = flag(env, "ShockAvoidAppliesToElementalAilments");
    for ailment in AILMENTS {
        let elemental = is_elemental_ailment(ailment);
        let immune = flag(env, &format!("{ailment}Immune"))
            || (elemental && flag(env, "ElementalAilmentImmune"));
        let avoid = format!("Avoid{ailment}");
        let mut names = vec![avoid.as_str(), "AvoidAilments"];
        if elemental {
            names.push("AvoidElementalAilments");
        }
        let mut base = sum(env, &names);
        if shock_applies && elemental && ailment != "Shock" {
            base += sum(env, &["AvoidShock"]);
        }
        let chance = if immune {
            100.0
        } else {
            base.min(100.0).floor()
        };
        out.set(&format!("{ailment}AvoidChance"), chance);
    }
}

/// Effect of curses, exposure, and withers on self, light radius, and blind effect.
fn effects_on_self(env: &mut Env<'_>, out: &mut Poe1CalcOutput) {
    out.set(
        "LightRadiusMod",
        modifier(&env.db, &cfg(), &["LightRadius"]),
    );
    if let Some(b) = out.breakdown()
        && let Some(lines) = calcs::avoidance::modifier(&env.db, &cfg(), &["LightRadius"])
    {
        b.set("LightRadiusMod", lines);
    }
    let light_radius = inc(env, &["LightRadius"]).max(0.0);
    out.set("LightRadiusInc", light_radius);
    env.db.state.set_stat("LightRadiusInc", light_radius);
    let on_self = |name: &str| more(env, &[name]) * (100.0 + inc(env, &[name]));
    out.set("CurseEffectOnSelf", on_self("CurseEffectOnSelf").max(0.0));
    out.set("ExposureEffectOnSelf", on_self("ExposureEffectOnSelf"));
    out.set("WitherEffectOnSelf", on_self("WitherEffectOnSelf"));
    if env.enemy_db.flag(&["Blind"], &cfg()) {
        out.set(
            "BlindEffectMod",
            modifier(&env.enemy_db, &cfg(), &["BlindEffect", "BuffEffectOnSelf"]) * 100.0,
        );
    }
}

/// `10000 / (100 + rate)`. A rate of -100% or less would give an infinite or negative
/// duration, so it gives 0 instead.
fn expiration_scale(rate: f64) -> f64 {
    if 100.0 + rate <= 0.0 {
        0.0
    } else {
        10_000.0 / (100.0 + rate)
    }
}

/// Ailment duration on self (`Self<Ailment>Duration`) and the debuff expiration rate.
fn durations(env: &Env<'_>, out: &mut Poe1CalcOutput) {
    let rate = sum(env, &["SelfDebuffExpirationRate"]);
    let modifier_pct = expiration_scale(rate);
    out.set("DebuffExpirationRate", rate);
    out.set("DebuffExpirationModifier", modifier_pct);
    out.set_flag(
        "showDebuffExpirationModifier",
        (modifier_pct - 100.0).abs() > f64::EPSILON,
    );
    let blind = ["SelfBlindDuration"];
    out.set(
        "SelfBlindDuration",
        more(env, &blind) * (100.0 + inc(env, &blind)) * modifier_pct / 100.0,
    );
    let ignite_to_all = flag(env, "IgniteDurationAppliesToElementalAilments");
    for ailment in NON_ELEMENTAL
        .into_iter()
        .chain(AILMENTS.into_iter().skip(2))
    {
        let own = format!("Self{ailment}Duration");
        let elemental = is_elemental_ailment(ailment);
        let mut names = vec![own.as_str(), "SelfAilmentDuration"];
        if elemental {
            names.push("SelfElementalAilmentDuration");
        }
        let borrow = ignite_to_all && elemental && ailment != "Ignite";
        let mut more_v = more(env, &names);
        let mut inc_v = inc(env, &names);
        if borrow {
            more_v *= more(env, &["SelfIgniteDuration"]);
            inc_v += inc(env, &["SelfIgniteDuration"]);
        }
        let expiration = rate + sum(env, &[&format!("Self{ailment}DebuffExpirationRate")]);
        out.set(
            &own,
            (100.0 + inc_v) * more_v * expiration_scale(expiration) / 100.0,
        );
    }
    ailment_effects(env, out);
}

/// Ailment effect on self (`Self<Ailment>Effect`).
fn ailment_effects(env: &Env<'_>, out: &mut Poe1CalcOutput) {
    for ailment in AILMENTS {
        let own = modifier(&env.db, &cfg(), &[&format!("Self{ailment}Effect")]);
        let enemy_name = format!("Enemy{ailment}Effect");
        let enemy = if flag(env, &format!("Condition:{ailment}edSelf")) {
            modifier(&env.db, &cfg(), &[&enemy_name])
        } else {
            modifier(&env.enemy_db, &cfg(), &[&enemy_name])
        };
        out.set(&format!("Self{ailment}Effect"), own * enemy * 100.0);
    }
}

/// Sets the outputs of `CalcDefence.lua:1586-1700` that earlier stages do not set.
pub(super) fn calculate(env: &mut Env<'_>, out: &mut Poe1CalcOutput) {
    recovery(env, out);
    armour_defense(env, out);
    avoidance(env, out);
    effects_on_self(env, out);
    durations(env, out);
}
