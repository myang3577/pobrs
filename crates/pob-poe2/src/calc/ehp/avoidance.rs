//! Evasion and deflection calculations (`CalcDefence.lua`).

use pob_core::mod_db::{ModStore, ModType};
use pob_data_gen::constants::GameConstantsBundle;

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

fn apply_unlucky_worst_of(mut chance: f64, worst_of: f64) -> f64 {
    if worst_of > 1.0 {
        chance = chance / 100.0 * chance;
        if (worst_of - 4.0).abs() < f64::EPSILON {
            chance = chance / 100.0 * chance;
        }
    }
    chance
}

pub(super) fn evasion(
    env: &Env,
    accuracy: f64,
    max_evade: f64,
    out: &mut CalcOutput,
) -> (f64, f64) {
    let c = cfg();
    let (melee, projectile, spell, spell_projectile) =
        if env.db.flag(&["CannotEvade"], &c) || env.enemy_db.flag(&["CannotBeEvaded"], &c) {
            (0.0, 0.0, 0.0, 0.0)
        } else if env.db.flag(&["AlwaysEvade"], &c) {
            (100.0, 100.0, 100.0, 100.0)
        } else {
            let flat = env.db.sum(ModType::Base, &["EvadeChance"], &c);
            // `calcLib.mod`: (1 + INC / 100) * MORE.
            let enemy_hit_mod = (1.0 + env.enemy_db.sum(ModType::Inc, &["HitChance"], &c) / 100.0)
                * env.enemy_db.more(&["HitChance"], &c);
            let max = env.db.max_val(&["EvadeChanceMax"], &c).unwrap_or(max_evade);
            let base = number(out, "Evasion");
            let chance = |evasion: f64, extra: &[&str]| {
                let mut names = vec!["EvadeChance"];
                names.extend_from_slice(extra);
                ((100.0 - (monster_hit_chance(evasion, accuracy) - flat) * enemy_hit_mod)
                    * modifier(env, &names))
                .clamp(0.0, max)
            };
            let scaled = |name: &str| (base * modifier(env, &[name])).round();
            let sq = |v: f64| {
                if env.db.flag(&["UnluckyEvade"], &c) {
                    v * v / 100.0
                } else {
                    v
                }
            };
            (
                sq(chance(scaled("MeleeEvasion"), &["MeleeEvadeChance"])),
                sq(chance(
                    scaled("ProjectileEvasion"),
                    &["ProjectileEvadeChance"],
                )),
                sq(chance(scaled("SpellEvasion"), &["SpellEvadeChance"])),
                sq(chance(
                    scaled("SpellProjectileEvasion"),
                    &["ProjectileEvadeChance", "SpellProjectileEvadeChance"],
                )),
            )
        };
    let avg = (melee + projectile + spell + spell_projectile) / 4.0;
    let worst_of = super::unlucky_worst_of(env);
    let configured_base = match env.config.text("enemyDamageType").unwrap_or("Average") {
        "Melee" => melee,
        "Projectile" => projectile,
        "Spell" => spell,
        "SpellProjectile" => spell_projectile,
        "Untyped" => 0.0,
        _ => avg,
    };
    let configured_evade = apply_unlucky_worst_of(configured_base, worst_of);
    let configured_not_hit = apply_unlucky_worst_of(configured_base, worst_of);
    for (name, value) in [
        ("MeleeEvadeChance", melee),
        ("ProjectileEvadeChance", projectile),
        ("SpellEvadeChance", spell),
        ("SpellProjectileEvadeChance", spell_projectile),
        ("EvadeChance", melee),
        ("AverageEvadeChance", avg),
        ("AverageNotHitChance", avg),
        ("ConfiguredNotHitChance", configured_not_hit),
    ] {
        out.set(name, value);
    }
    (configured_evade, configured_not_hit)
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

pub(super) fn deflection(
    env: &Env,
    enemy_acc: f64,
    constants: &GameConstantsBundle,
    out: &mut CalcOutput,
) -> (f64, f64) {
    let c = cfg();
    let eva = number(out, "Evasion");
    let arm = number(out, "Armour");
    let eva_gain = env.db.sum(ModType::Base, &["EvasionGainAsDeflection"], &c);
    let arm_gain = env.db.sum(ModType::Base, &["ArmourGainAsDeflection"], &c);
    let rating = env.db.sum(ModType::Base, &["DeflectionRating"], &c)
        + (eva * eva_gain / 100.0 + arm * arm_gain / 100.0) * modifier(env, &["DeflectionRating"]);
    let cap = constants
        .misc_constants
        .get("DeflectionChanceCap")
        .copied()
        .unwrap_or(95.0);
    let mut chance = deflect_chance(rating, enemy_acc, cap);
    if env.db.flag(&["DeflectIsLucky"], &c) {
        let not_deflect = 1.0 - chance / 100.0;
        chance = (1.0 - not_deflect * not_deflect) * 100.0;
    }
    let base_effect = constants
        .misc_constants
        .get("DeflectEffect")
        .copied()
        .unwrap_or(40.0);
    let effect =
        (base_effect + env.db.sum(ModType::Base, &["DeflectEffect"], &c)).clamp(0.0, 100.0);
    out.set("DeflectionRating", rating);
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
