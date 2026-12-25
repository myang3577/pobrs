//! Damage reduction, avoidance, and threshold outputs (`CalcDefence.lua:1908-2100`, `2740-2775`).

mod thresholds;

use pob_core::breakdown::lua_format::ne;
use pob_core::breakdown::offense;
use pob_core::mod_db::{ModStore, ModType};

pub(super) use self::thresholds::stun_avoid_chance;
use super::super::breakdown::calcs::defense as calcs;
use super::super::output::CalcOutput;
use super::super::setup::Env;
use super::{TYPE_NAMES, cfg, is_ele, number};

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
        .unwrap_or(env.misc.damage_reduction_cap);
    out.set("DamageReductionMax", global_max);
    for (idx, name) in TYPE_NAMES.iter().enumerate() {
        let type_max = env
            .db
            .max_val(&[&format!("{name}DamageReductionMax")], &cfg())
            .unwrap_or(env.misc.damage_reduction_cap)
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
fn avoid_or_immune(db: &dyn ModStore, immune: &[&str], avoid: &[&str]) -> f64 {
    if db.flag(immune, &cfg()) {
        100.0
    } else {
        db.sum(ModType::Base, avoid, &cfg()).min(100.0)
    }
}

/// Avoidance and ailment immunity. Their modifiers can depend on conditions of the enemy, such as
/// immunity to the damaging ailments of blinded enemies.
fn avoidance(env: &Env, out: &mut CalcOutput) {
    let db = env.with_enemy();
    let sum = |names: &[&str]| db.sum(ModType::Base, names, &cfg());
    let cap = env.misc.avoid_chance_cap;
    let mut specific = false;
    for name in TYPE_NAMES {
        let chance = sum(&[&format!("Avoid{name}DamageChance")]).min(cap);
        specific |= chance > 0.0;
        out.set(&format!("Avoid{name}DamageChance"), chance);
    }
    out.set_flag("specificTypeAvoidance", specific);
    for name in ["AvoidProjectilesChance", "AvoidAllDamageFromHitsChance"] {
        out.set(name, sum(&[name]).min(cap));
    }
    out.set(
        "BlindAvoidChance",
        avoid_or_immune(&db, &["BlindImmune"], &["AvoidBlind"]),
    );
    out.set(
        "ImpaleAvoidChance",
        avoid_or_immune(&db, &["ImpaleImmune"], &["AvoidImpale"]),
    );
    for ailment in ["Bleed", "Poison"] {
        let chance = avoid_or_immune(
            &db,
            &[&format!("{ailment}Immune")],
            &[&format!("Avoid{ailment}"), "AvoidAilments"],
        );
        out.set(&format!("{ailment}AvoidChance"), chance.floor());
    }
    let shock_applies = db.flag(&["ShockAvoidAppliesToElementalAilments"], &cfg());
    for ailment in ["Ignite", "Chill", "Freeze", "Shock"] {
        let extra = if shock_applies && ailment != "Shock" {
            sum(&["AvoidShock"])
        } else {
            0.0
        };
        let chance = if db.flag(
            &[&format!("{ailment}Immune"), "ElementalAilmentImmune"],
            &cfg(),
        ) {
            100.0
        } else {
            (sum(&[
                &format!("Avoid{ailment}"),
                "AvoidAilments",
                "AvoidElementalAilments",
            ]) + extra)
                .min(100.0)
        };
        out.set(&format!("{ailment}AvoidChance"), chance.floor());
    }
    status_immunities(env, out);
    let curse = avoid_or_immune(&db, &["CurseImmune"], &["AvoidCurse"]);
    out.set("CurseAvoidChance", curse);
    out.set(
        "SilenceAvoidChance",
        if db.flag(&["SilenceImmune"], &cfg()) {
            100.0
        } else {
            curse
        },
    );
}

/// Writes the status immunity outputs. Upstream stores booleans, and a false value is not an
/// output (`CalcDefence.lua:1979-1982`).
fn status_immunities(env: &Env, out: &mut CalcOutput) {
    for (output, immune) in [
        ("CorruptedBloodImmunity", "CorruptedBloodImmune"),
        ("MaimImmunity", "MaimImmune"),
        ("HinderImmunity", "HinderImmune"),
        ("KnockbackImmunity", "KnockbackImmune"),
    ] {
        if flag(env, immune) {
            out.set_flag(output, true);
        }
    }
}

/// Effect of Blind on the enemy (`CalcDefence.lua:1940`).
fn blind_effect(env: &Env, out: &mut CalcOutput) {
    let c = cfg();
    if !env.enemy_db.flag(&["Blind"], &c) {
        return;
    }
    let inc = env
        .enemy_db
        .sum(ModType::Inc, &["BlindEffect", "BuffEffectOnSelf"], &c);
    let more = env.enemy_db.more(&["BlindEffect", "BuffEffectOnSelf"], &c);
    out.set("BlindEffectMod", (1.0 + inc / 100.0) * more * 100.0);
}

/// Writes the damage reduction, avoidance, ailment threshold and stun threshold outputs. Needs
/// the life, mana and energy shield outputs.
pub(in crate::calc) fn emit_misc_defense(env: &Env, out: &mut CalcOutput) {
    damage_reduction(env, out);
    avoidance(env, out);
    blind_effect(env, out);
    thresholds::ailment_threshold(env, out);
    thresholds::stun_threshold(env, out);
    effects_on_self(env, out);
    limits_and_radii(env, out);
    lowest_values(env, out);
}

/// Rounded evasion variants, lowest attribute, and lowest of two pools.
fn lowest_values(env: &Env, out: &mut CalcOutput) {
    let attributes = ["Str", "Dex", "Int"].map(|name| number(out, name));
    out.set(
        "LowestAttribute",
        attributes.into_iter().fold(f64::INFINITY, f64::min),
    );
    let evasion = number(out, "Evasion");
    for name in [
        "MeleeEvasion",
        "ProjectileEvasion",
        "SpellEvasion",
        "SpellProjectileEvasion",
    ] {
        out.set(name, (evasion * calc_mod(env, &[name])).round().max(0.0));
    }
    out.set(
        "LowestOfArmourAndEvasion",
        number(out, "Armour").min(evasion),
    );
    out.set(
        "LowestOfMaximumLifeAndMaximumMana",
        number(out, "Life").min(number(out, "Mana")),
    );
    let swap = sum(env, &["WeaponSwapSpeed"]);
    let swap_mod = calc_mod(env, &["WeaponSwapSpeed"]);
    out.set("WeaponSwapSpeedMod", swap_mod);
    out.set(
        "WeaponSwapSpeed",
        if swap_mod > 0.0 {
            swap / swap_mod
        } else {
            f64::INFINITY
        },
    );
}

/// `(1 + inc / 100) * more` of `calcLib.mod`.
fn calc_mod(env: &Env, names: &[&str]) -> f64 {
    (1.0 + env.db.sum(ModType::Inc, names, &cfg()) / 100.0) * env.db.more(names, &cfg())
}

/// `more * (100 + inc)`: effect of a hostile effect on the character, in percent.
fn effect_percent(env: &Env, name: &str) -> f64 {
    env.db.more(&[name], &cfg()) * (100.0 + env.db.sum(ModType::Inc, &[name], &cfg()))
}

/// `breakdown.LightRadiusMod = breakdown.mod(modDB, nil, "LightRadius")`: only when both the
/// increased and the more modifiers change it.
fn light_radius_breakdown(env: &Env, out: &mut CalcOutput) {
    if let Some(b) = out.breakdown() {
        let inc = env.db.sum(ModType::Inc, &["LightRadius"], &cfg());
        let more = env.db.more(&["LightRadius"], &cfg());
        if inc != 0.0 && ne(more, 1.0) {
            b.set("LightRadiusMod", offense::mod_lines(inc, more));
        } else {
            b.remove("LightRadiusMod");
        }
    }
}

/// Ailment duration on self and ailment effect on self (`CalcDefence.lua:2011-2049`).
fn effects_on_self(env: &Env, out: &mut CalcOutput) {
    out.set("LightRadiusMod", calc_mod(env, &["LightRadius"]));
    light_radius_breakdown(env, out);
    out.set(
        "CurseEffectOnSelf",
        effect_percent(env, "CurseEffectOnSelf").max(0.0),
    );
    out.set(
        "ExposureEffectOnSelf",
        effect_percent(env, "ExposureEffectOnSelf"),
    );
    out.set(
        "WitherEffectOnSelf",
        effect_percent(env, "WitherEffectOnSelf"),
    );
    let rate = sum(env, &["SelfDebuffExpirationRate"]);
    let denom = 100.0 + rate;
    let modifier = if denom > 0.0 {
        10000.0 / denom
    } else {
        f64::INFINITY
    };
    out.set("DebuffExpirationRate", rate);
    out.set("DebuffExpirationModifier", modifier);
    out.set_flag(
        "showDebuffExpirationModifier",
        (modifier - 100.0).abs() > 0.0,
    );
    out.set(
        "SelfBlindDuration",
        effect_percent(env, "SelfBlindDuration") * modifier / 100.0,
    );
    let ignite_to_all = flag(env, "IgniteDurationAppliesToElementalAilments");
    for ailment in ["Bleed", "Poison", "Ignite", "Chill", "Freeze", "Shock"] {
        let elemental = !matches!(ailment, "Bleed" | "Poison");
        let own = format!("Self{ailment}Duration");
        let mut names = vec![own.as_str(), "SelfAilmentDuration"];
        if elemental {
            names.push("SelfElementalAilmentDuration");
        }
        let spread = elemental && ignite_to_all && ailment != "Ignite";
        let mut more = env.db.more(&names, &cfg());
        let mut inc = 100.0 + env.db.sum(ModType::Inc, &names, &cfg());
        if spread {
            more *= env.db.more(&["SelfIgniteDuration"], &cfg());
            inc += env.db.sum(ModType::Inc, &["SelfIgniteDuration"], &cfg());
        }
        let own_rate = sum(env, &[&format!("Self{ailment}DebuffExpirationRate")]);
        let ailment_denom = 100.0 + rate + own_rate;
        let duration = if ailment_denom > 0.0 {
            inc * 100.0 * more / ailment_denom
        } else {
            f64::INFINITY
        };
        out.set(&own, duration);
        let magnitude = [
            &format!("Enemy{ailment}Magnitude") as &str,
            "AilmentMagnitude",
        ];
        let store = if flag(env, &format!("Condition:{ailment}edSelf")) {
            &env.db
        } else {
            &env.enemy_db
        };
        let applied = (1.0 + store.sum(ModType::Inc, &magnitude, &cfg()) / 100.0)
            * store.more(&magnitude, &cfg());
        out.set(
            &format!("Self{ailment}Effect"),
            100.0 * calc_mod(env, &[&format!("Self{ailment}Effect")]) * applied,
        );
    }
}

/// Radii of one buff area: base, scaled by modifiers, and the final floored radius.
struct BuffRadius {
    base: f64,
    scaled: f64,
    finalized: f64,
}

fn buff_radius(env: &Env, key: &str) -> BuffRadius {
    let radius_key = format!("{key}Radius");
    let area_key = format!("{key}Area");
    let c = cfg();
    let base = env.db.sum(ModType::Base, &[&radius_key], &c);
    let scaled = match env.db.override_val(&[&radius_key], &c) {
        Some(pob_core::mod_db::ModValue::Number(n)) => n,
        _ => base * calc_mod(env, &[&radius_key]),
    };
    let base_area = std::f64::consts::PI * scaled * scaled;
    let scaled_area = match env.db.override_val(&[&area_key], &c) {
        Some(pob_core::mod_db::ModValue::Number(n)) => n,
        _ => base_area * calc_mod(env, &[&area_key]),
    };
    BuffRadius {
        base,
        scaled,
        finalized: (scaled_area / std::f64::consts::PI).max(0.0).sqrt().floor(),
    }
}

/// Sets the `EnemyInPresence` and `Surrounded` conditions (`CalcPerform.lua:521-527`).
pub(in crate::calc) fn apply_proximity_conditions(env: &mut Env) {
    let distance = env.db.get_multiplier("enemyDistance", &cfg()).max(0.0);
    let minimum = env
        .db
        .sum(ModType::Base, &["SurroundedMinimum"], &cfg())
        .max(1.0);
    let in_presence = buff_radius(env, "Presence").finalized >= distance;
    let surrounded = minimum <= 1.0 && buff_radius(env, "Surrounded").finalized >= distance;
    env.db.state.set_condition("EnemyInPresence", in_presence);
    env.db.state.set_condition("Surrounded", surrounded);
}

/// Computes buff radius, meters, and modifier (`calcBuffRadius` in `CalcPerform.lua:203-221`).
fn calc_buff_radius(env: &Env, out: &mut CalcOutput, key: &str) {
    let radius_key = format!("{key}Radius");
    let mod_key = format!("{key}Mod");
    let radius = buff_radius(env, key);
    out.set(&radius_key, radius.finalized);
    out.set(&format!("{radius_key}Metres"), radius.finalized / 10.0);
    if radius.base != 0.0 && (radius.scaled / radius.base - 1.0).abs() > f64::EPSILON {
        out.set(&mod_key, radius.scaled / radius.base);
    }
    if let Some(b) = out.breakdown() {
        let parts = calcs::attributes::BuffRadius {
            base: radius.base,
            inc: env.db.sum(ModType::Inc, &[&radius_key], &cfg()),
            more: env.db.more(&[&radius_key], &cfg()),
            scaled: radius.scaled,
            area_mod: calc_mod(env, &[&format!("{key}Area")]),
            total: radius.finalized,
        };
        calcs::attributes::buff_radius(b, key, &parts);
    }
}

/// Curse and mark limits, presence and surrounded radii (`CalcPerform.lua`).
fn limits_and_radii(env: &Env, out: &mut CalcOutput) {
    let curse_limit = if flag(env, "CurseLimitIsMaximumPowerCharges") {
        number(out, "PowerChargesMax")
    } else {
        sum(env, &["EnemyCurseLimit"])
    };
    out.set("EnemyCurseLimit", curse_limit);
    out.set("EnemyMarkLimit", sum(env, &["EnemyMarkLimit"]));
    for key in ["Presence", "Surrounded"] {
        calc_buff_radius(env, out, key);
    }
}
