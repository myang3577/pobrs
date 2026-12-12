//! Evasion and deflection calculations (`CalcDefence.lua`).

use pob_core::BreakdownUnit::Percent;
use pob_core::breakdown::StatBreakdown;
use pob_core::mod_db::{ModStore, ModType};

use super::super::breakdown::calcs::defence as calcs;
use super::super::breakdown::defence as breakdown;
use super::super::output::CalcOutput;
use super::super::setup::Env;
use super::{cfg, modifier, number};

fn monster_hit_chance(evasion: f64, accuracy: f64) -> f64 {
    if accuracy < 0.0 {
        return 5.0;
    }
    let denom = evasion + 4.0 * accuracy;
    if denom <= 0.0 {
        return 100.0;
    }
    ((1.0 - 0.95 * evasion / denom) * 100.0)
        .round()
        .clamp(5.0, 100.0)
}

pub(super) fn apply_unlucky_worst_of(mut chance: f64, worst_of: f64) -> f64 {
    if worst_of > 1.0 {
        chance = chance / 100.0 * chance;
        if (worst_of - 4.0).abs() < f64::EPSILON {
            chance = chance / 100.0 * chance;
        }
    }
    chance
}

/// Evade chance against unspecialized, melee, projectile, spell, and spell projectile hits.
fn evade_chances(
    env: &Env,
    accuracy: f64,
    max_evade: f64,
    out: &CalcOutput,
    mut detail: Option<&mut StatBreakdown>,
) -> (f64, [f64; 4]) {
    let c = cfg();
    if env.db.flag(&["CannotEvade"], &c) || env.enemy_db.flag(&["CannotBeEvaded"], &c) {
        if let Some(b) = detail {
            b.add_components(&[("Evasion disabled", 0.0, Percent)]);
        }
        return (0.0, [0.0; 4]);
    }
    if env.db.flag(&["AlwaysEvade"], &c) {
        if let Some(b) = detail {
            b.add_components(&[("Always evade", 100.0, Percent)]);
        }
        return (100.0, [100.0; 4]);
    }
    let flat = env.db.sum(ModType::Base, &["EvadeChance"], &c);
    // `calcLib.mod`: (1 + INC / 100) * MORE.
    let enemy_hit_mod = (1.0 + env.enemy_db.sum(ModType::Inc, &["HitChance"], &c) / 100.0)
        * env.enemy_db.more(&["HitChance"], &c);
    let max = env.db.max_val(&["EvadeChanceMax"], &c).unwrap_or(max_evade);
    let base = number(out, "Evasion");
    let unlucky = env.db.flag(&["UnluckyEvade"], &c);
    let mut base_evade =
        (100.0 - (monster_hit_chance(base, accuracy) - flat) * enemy_hit_mod).min(max);
    if unlucky {
        base_evade = base_evade * base_evade / 100.0;
    }
    let mut chance = |evasion_name: &str, extra: &[&str]| {
        let evasion = (base * modifier(env, &[evasion_name])).round();
        let mut names = vec!["EvadeChance"];
        names.extend_from_slice(extra);
        let factor = modifier(env, &names);
        if evasion_name == "MeleeEvasion"
            && let Some(b) = detail.as_deref_mut()
        {
            breakdown::capture_evasion(
                b,
                env,
                (evasion, accuracy, flat, enemy_hit_mod, factor, max),
                unlucky,
            );
        }
        let value = ((100.0 - (monster_hit_chance(evasion, accuracy) - flat) * enemy_hit_mod)
            * factor)
            .clamp(0.0, max);
        if unlucky {
            value * value / 100.0
        } else {
            value
        }
    };
    (
        base_evade,
        [
            chance("MeleeEvasion", &["MeleeEvadeChance"]),
            chance("ProjectileEvasion", &["ProjectileEvadeChance"]),
            chance("SpellEvasion", &["SpellEvadeChance"]),
            chance(
                "SpellProjectileEvasion",
                &["ProjectileEvadeChance", "SpellProjectileEvadeChance"],
            ),
        ],
    )
}

/// Value of the configured enemy damage type from the values of each type.
fn configured_value(category: &str, by_type: [f64; 4], untyped: f64, average: f64) -> f64 {
    match category {
        "Melee" => by_type[0],
        "Projectile" => by_type[1],
        "Spell" => by_type[2],
        "SpellProjectile" => by_type[3],
        "Untyped" => untyped,
        _ => average,
    }
}

pub(super) fn evasion(
    env: &Env,
    accuracy: f64,
    max_evade: f64,
    out: &mut CalcOutput,
    mut detail: Option<&mut StatBreakdown>,
) -> (f64, f64) {
    let (base_evade, [melee, projectile, spell, spell_projectile]) = evade_chances(
        env,
        accuracy,
        max_evade,
        out,
        detail
            .as_deref_mut()
            .filter(|b| b.stat_key == "MeleeEvadeChance"),
    );
    let split = (melee - projectile).abs() > f64::EPSILON
        && (melee - spell).abs() > f64::EPSILON
        && (melee - spell_projectile).abs() > f64::EPSILON;
    record_evade_chance(
        env,
        accuracy,
        (base_evade, split),
        [melee, projectile, spell, spell_projectile],
        out,
    );
    let (eff_atk_dodge, eff_spell_dodge, eff_supp) = dodge_and_suppression(
        env,
        out,
        detail.filter(|b| b.stat_key == "SpellSuppressionChance"),
    );
    let avoid_all = number(out, "AvoidAllDamageFromHitsChance");
    let avoid_proj = if out.flag("specificTypeAvoidance") == Some(true) {
        0.0
    } else {
        number(out, "AvoidProjectilesChance")
    };
    let not_hit = |evade: f64, dodge: f64, proj: f64| {
        100.0
            - (1.0 - evade / 100.0)
                * (1.0 - dodge / 100.0)
                * (1.0 - avoid_all / 100.0)
                * (1.0 - proj / 100.0)
                * 100.0
    };
    let melee_nh = not_hit(melee, eff_atk_dodge, 0.0);
    let proj_nh = not_hit(projectile, eff_atk_dodge, avoid_proj);
    let spell_nh = not_hit(spell, eff_spell_dodge, 0.0);
    let spell_proj_nh = not_hit(spell_projectile, eff_spell_dodge, avoid_proj);
    let untyped_nh = 100.0 - (1.0 - avoid_all / 100.0) * 100.0;
    let avg_nh = (melee_nh + proj_nh + spell_nh + spell_proj_nh) / 4.0;
    let avg_evade = (melee + projectile + spell_nh + spell_proj_nh) / 4.0;

    let worst_of = super::unlucky_worst_of(env);
    let cat = env.config.text("enemyDamageType").unwrap_or("Average");
    let configured_evade_base = configured_value(
        cat,
        [melee, projectile, spell, spell_projectile],
        0.0,
        avg_evade,
    );
    let configured_nh_base = configured_value(
        cat,
        [melee_nh, proj_nh, spell_nh, spell_proj_nh],
        untyped_nh,
        avg_nh,
    );
    let configured_evade = apply_unlucky_worst_of(configured_evade_base, worst_of);
    let configured_not_hit = apply_unlucky_worst_of(configured_nh_base, worst_of);
    let _ = eff_supp;
    for (name, value) in [
        ("MeleeEvadeChance", melee),
        ("ProjectileEvadeChance", projectile),
        ("SpellEvadeChance", spell),
        ("SpellProjectileEvadeChance", spell_projectile),
        ("MeleeNotHitChance", melee_nh),
        ("ProjectileNotHitChance", proj_nh),
        ("SpellNotHitChance", spell_nh),
        ("SpellProjectileNotHitChance", spell_proj_nh),
        ("UntypedNotHitChance", untyped_nh),
        ("AverageEvadeChance", avg_evade),
        ("AverageNotHitChance", avg_nh),
        ("ConfiguredEvadeChance", configured_evade),
        ("ConfiguredNotHitChance", configured_not_hit),
    ] {
        out.set(name, value);
    }
    (configured_evade, configured_not_hit)
}

fn lucky_unlucky(env: &Env, mut chance: f64, prefix: &str) -> f64 {
    let c = cfg();
    let effective = env.mode.effective();
    let mut luck = (if effective && env.db.flag(&[&format!("{prefix}IsLucky")], &c) {
        2.0
    } else {
        1.0
    }) / (if effective && env.db.flag(&[&format!("{prefix}IsUnlucky")], &c) {
        2.0
    } else {
        1.0
    }) / super::unlucky_worst_of(env);
    while (luck - 1.0).abs() > 1e-9 {
        if luck > 1.0 {
            luck /= 2.0;
            chance = (1.0 - (1.0 - chance / 100.0).powi(2)) * 100.0;
        } else {
            luck *= 2.0;
            chance = chance / 100.0 * chance;
        }
    }
    chance
}

fn dodge_and_suppression(
    env: &Env,
    out: &mut CalcOutput,
    detail: Option<&mut StatBreakdown>,
) -> (f64, f64, f64) {
    let c = cfg();
    let supp_base = env.db.sum(ModType::Base, &["SpellSuppressionChance"], &c);
    let supp_total = match env.db.override_val(&["SpellSuppressionChance"], &c) {
        Some(pob_core::mod_db::ModValue::Number(n)) => n,
        _ => supp_base,
    };
    let supp_cap = env.misc.suppression_chance_cap;
    let supp = supp_total.min(supp_cap);
    if let Some(b) = detail {
        breakdown::capture_suppression(b, env, supp_cap);
    }
    let supp_eff = (env.misc.suppression_effect
        + env.db.sum(ModType::Base, &["SpellSuppressionEffect"], &c))
    .max(0.0);
    let eff_supp = if env.enemy_db.flag(&["CannotBeSuppressed"], &c) {
        0.0
    } else {
        lucky_unlucky(env, supp, "SpellSuppressionChance")
    };
    out.set("SpellSuppressionChance", supp);
    out.set("SpellSuppressionEffect", supp_eff);
    out.set("EffectiveSpellSuppressionChance", eff_supp);
    out.set(
        "SpellSuppressionChanceOverCap",
        (supp_total - supp_cap).max(0.0),
    );

    let atk_total = env.db.sum(ModType::Base, &["AttackDodgeChance"], &c);
    let spell_extra = if env.db.flag(&["ConvertSpellSuppressionToSpellDodge"], &c) {
        supp_base / 2.0
    } else {
        0.0
    };
    let spell_total = env.db.sum(ModType::Base, &["SpellDodgeChance"], &c) + spell_extra;
    let atk_max = env.misc.dodge_chance_cap;
    let spell_max = match env.db.override_val(&["SpellDodgeChanceMax"], &c) {
        Some(pob_core::mod_db::ModValue::Number(n)) => n,
        _ => env.db.sum(ModType::Base, &["SpellDodgeChanceMax"], &c),
    };
    let enemy_red = env.enemy_db.sum(ModType::Base, &["reduceEnemyDodge"], &c);
    let no_dodge = env.enemy_db.flag(&["CannotBeDodged"], &c);
    let atk_dodge = atk_total.min(atk_max);
    let spell_dodge = spell_total.min(spell_max);
    let mut eff_atk = if no_dodge {
        0.0
    } else {
        (atk_total - enemy_red).clamp(0.0, atk_max)
    };
    let mut eff_spell = if no_dodge {
        0.0
    } else {
        (spell_total - enemy_red).clamp(0.0, spell_max)
    };
    if env.mode.effective() && env.db.flag(&["DodgeChanceIsUnlucky"], &c) {
        eff_atk = eff_atk / 100.0 * eff_atk;
        eff_spell = eff_spell / 100.0 * eff_spell;
    }
    if let Some(b) = out.breakdown() {
        calcs::pools::dodge(
            b,
            [atk_total, atk_max, atk_total],
            [spell_total, spell_max, spell_total],
        );
    }
    out.set("AttackDodgeChance", atk_dodge);
    out.set("EffectiveAttackDodgeChance", eff_atk);
    out.set("AttackDodgeChanceOverCap", (atk_total - atk_max).max(0.0));
    out.set("SpellDodgeChance", spell_dodge);
    out.set("EffectiveSpellDodgeChance", eff_spell);
    out.set(
        "SpellDodgeChanceOverCap",
        (spell_total - spell_max).max(0.0),
    );
    (eff_atk, eff_spell, eff_supp)
}

/// Sets `EvadeChance`: the melee evade chance when the chances of all hit types are not different.
fn record_evade_chance(
    env: &Env,
    accuracy: f64,
    (base_evade, split): (f64, bool),
    chances: [f64; 4],
    out: &mut CalcOutput,
) {
    let c = cfg();
    let fixed = env.db.flag(&["CannotEvade", "AlwaysEvade"], &c)
        || env.enemy_db.flag(&["CannotBeEvaded"], &c);
    if fixed {
        out.set("EvadeChance", base_evade);
        return;
    }
    if split {
        out.set_flag("splitEvade", true);
        out.set("EvadeChance", base_evade);
    } else {
        out.set("EvadeChance", chances[0]);
        out.set_flag("noSplitEvade", true);
    }
    evade_breakdown(env, accuracy, chances, out);
}

/// Records the breakdowns of the evade chances of each hit type.
fn evade_breakdown(env: &Env, accuracy: f64, chances: [f64; 4], out: &mut CalcOutput) {
    let evade_chance = number(out, "EvadeChance");
    let evasions = ["Melee", "Projectile", "Spell", "SpellProjectile"]
        .map(|kind| number(out, &format!("{kind}Evasion")));
    if let Some(b) = out.breakdown() {
        let pairs = std::array::from_fn(|i| (evasions[i], chances[i]));
        calcs::avoidance::evade(b, &enemy_lines(env, accuracy), evade_chance, pairs);
    }
}

/// The enemy level and accuracy of the evade and deflect breakdowns.
fn enemy_lines(env: &Env, accuracy: f64) -> calcs::avoidance::Enemy {
    calcs::avoidance::Enemy {
        level: f64::from(env.enemy_level),
        configured: env.config.number("enemyLevel").is_some(),
        accuracy,
    }
}

fn deflect_chance(deflection: f64, accuracy: f64, cap: f64) -> f64 {
    if deflection < 1.0 {
        return 0.0;
    }
    let denom = accuracy + deflection * 0.12;
    if denom <= 0.0 {
        return cap.max(0.0);
    }
    let chance_to_not_deflect = accuracy / denom * 150.0 - 50.0;
    (100.0 - chance_to_not_deflect.round()).clamp(0.0, cap)
}

pub(super) fn deflection(env: &Env, enemy_acc: f64, out: &mut CalcOutput) -> (f64, f64) {
    let c = cfg();
    let eva = number(out, "Evasion");
    let arm = number(out, "Armour");
    let eva_gain = env.db.sum(ModType::Base, &["EvasionGainAsDeflection"], &c);
    let arm_gain = env.db.sum(ModType::Base, &["ArmourGainAsDeflection"], &c);
    let rating = env.db.sum(ModType::Base, &["DeflectionRating"], &c)
        + (eva * eva_gain / 100.0 + arm * arm_gain / 100.0) * modifier(env, &["DeflectionRating"]);
    let mut chance = deflect_chance(rating, enemy_acc, env.misc.deflection_chance_cap);
    if env.db.flag(&["DeflectIsLucky"], &c) {
        let not_deflect = 1.0 - chance / 100.0;
        chance = (1.0 - not_deflect * not_deflect) * 100.0;
    }
    let effect = (env.misc.deflect_effect + env.db.sum(ModType::Base, &["DeflectEffect"], &c))
        .clamp(0.0, 100.0);
    out.set("DeflectionRating", rating);
    if let Some(b) = out.breakdown() {
        calcs::avoidance::deflect(b, &enemy_lines(env, enemy_acc), chance);
    }
    out.set("DeflectChance", chance);
    out.set("DeflectEffect", effect);
    let deflect_multi = if (chance - 100.0).abs() < f64::EPSILON {
        1.0 - effect / 100.0
    } else {
        1.0
    };
    let effective_deflect_multi = if chance < 100.0 {
        1.0 - chance * effect / 10_000.0
    } else {
        1.0
    };
    (deflect_multi, effective_deflect_multi)
}
