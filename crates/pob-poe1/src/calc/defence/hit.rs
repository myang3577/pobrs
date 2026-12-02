//! Evade chance, physical damage reduction, and maximum hit taken (`CalcDefence` hit stages).

use pob_core::mod_db::{EvalConfig, ModStore, ModType};

use super::{cfg, flag};
use crate::calc::enemy;
use crate::calc::modlib::{hit_chance, modifier, round};
use crate::calc::output::Poe1CalcOutput;
use crate::calc::setup::Env;

const EVADE_CHANCE_CAP: f64 = 95.0;
const DAMAGE_TYPES: [&str; 5] = ["Physical", "Lightning", "Cold", "Fire", "Chaos"];
/// Pinnacle boss damage multiplier (`pinnacleBossDPSMult`) and monster damage factor of the
/// default enemy.
const PINNACLE_DAMAGE_MULT: f64 = 8.0 / 4.40;
const ENEMY_DAMAGE_FACTOR: f64 = 1.5;
const ARMOUR_ITERATIONS: u32 = 64;

fn evade_chances(env: &Env<'_>, out: &mut Poe1CalcOutput) {
    let Some(accuracy) = enemy::table_value(env.constants, "monsterAccuracyTable", env.enemy_level)
    else {
        return;
    };
    let cfg = cfg();
    let (melee, projectile) = if flag(env, "CannotEvade") {
        (0.0, 0.0)
    } else if flag(env, "AlwaysEvade") {
        (100.0, 100.0)
    } else {
        let flat = env.db.sum(ModType::Base, &["EvadeChance"], &cfg);
        let chance = |stat: &str, extra: &str| {
            let evasion = round(out.stat("Evasion") * modifier(&env.db, &cfg, &[stat]));
            let base = 100.0 - (hit_chance(evasion, round(accuracy)) - flat);
            (base * modifier(&env.db, &cfg, &["EvadeChance", extra])).clamp(0.0, EVADE_CHANCE_CAP)
        };
        (
            chance("MeleeEvasion", "MeleeEvadeChance"),
            chance("ProjectileEvasion", "ProjectileEvadeChance"),
        )
    };
    out.set("MeleeEvadeChance", melee);
    out.set("ProjectileEvadeChance", projectile);
}

fn default_enemy_damage(env: &Env<'_>) -> Option<f64> {
    let damage = enemy::table_value(env.constants, "monsterDamageTable", env.enemy_level)?;
    Some(round(damage * ENEMY_DAMAGE_FACTOR * PINNACLE_DAMAGE_MULT))
}

fn damage_taken(env: &Env<'_>, kind: &str) -> f64 {
    let cfg = EvalConfig::default();
    let names = [
        "DamageTaken".to_owned(),
        format!("{kind}DamageTaken"),
        "DamageTakenWhenHit".to_owned(),
        format!("{kind}DamageTakenWhenHit"),
        "ElementalDamageTaken".to_owned(),
        "ElementalDamageTakenWhenHit".to_owned(),
    ];
    let count = if kind == "Physical" || kind == "Chaos" {
        4
    } else {
        6
    };
    let names: Vec<&str> = names[..count].iter().map(String::as_str).collect();
    ((1.0 + env.db.sum(ModType::Inc, &names, &cfg) / 100.0) * env.db.more(&names, &cfg)).max(0.0)
}

/// Armour reduction of a physical hit (`calcs.armourReduction`), in percent.
fn armour_reduction(armour: f64, raw: f64) -> f64 {
    if armour == 0.0 && raw == 0.0 {
        return 0.0;
    }
    round(armour / (armour + raw * 5.0) * 100.0)
}

/// Total reduction of a physical hit of `damage`, in percent.
fn physical_reduction(env: &Env<'_>, out: &Poe1CalcOutput, damage: f64) -> f64 {
    let cfg = cfg();
    let max = out.stat("DamageReductionMax");
    let applies = if flag(env, "ArmourDoesNotApplyToPhysicalDamageTaken") {
        0.0
    } else {
        env.db
            .sum(ModType::Base, &["ArmourAppliesToPhysicalDamageTaken"], &cfg)
            .min(100.0)
    };
    let resist = 1.0 - out.stat("PhysicalResist") / 100.0;
    let armour = if applies > 0.0 {
        armour_reduction(out.stat("Armour") * applies / 100.0, damage * resist).min(max)
    } else {
        0.0
    };
    let overwhelm = env.db.sum(ModType::Base, &["PhysicalEnemyOverwhelm"], &cfg);
    let total = (armour + out.stat("BasePhysicalDamageReduction")).min(max);
    (total - overwhelm).clamp(0.0, max)
}

/// Largest hit of one type that the pool absorbs. Armour makes physical reduction depend on the
/// hit, so the hit is solved by iteration.
fn max_hit(env: &Env<'_>, out: &Poe1CalcOutput, kind: &str, pool: f64) -> f64 {
    let resist = 1.0 - out.stat(&format!("{kind}Resist")).min(100.0) / 100.0;
    let mods = damage_taken(env, kind);
    if kind != "Physical" {
        let reduction = out.stat(&format!("Base{kind}DamageReduction"));
        return round(pool / (resist * (1.0 - reduction / 100.0) * mods).max(f64::EPSILON));
    }
    let mut hit = pool;
    for _ in 0..ARMOUR_ITERATIONS {
        let reduction = physical_reduction(env, out, hit);
        let next = pool / (resist * (1.0 - reduction / 100.0) * mods).max(f64::EPSILON);
        if (next - hit).abs() < 0.5 {
            hit = next;
            break;
        }
        hit = next;
    }
    round(hit)
}

/// Damage that the life, energy shield, and mana pools absorb before death, when a share of the
/// damage hits mana first.
fn total_pool(env: &Env<'_>, out: &Poe1CalcOutput, life_pool: f64) -> f64 {
    let share = (env
        .db
        .sum(ModType::Base, &["DamageTakenFromManaBeforeLife"], &cfg())
        / 100.0)
        .clamp(0.0, 1.0);
    let mana = out.stat("ManaUnreserved");
    if share <= 0.0 || mana <= 0.0 {
        return life_pool;
    }
    let mana_damage = mana / share;
    let life_used = (1.0 - share) * mana_damage;
    if life_pool <= life_used {
        life_pool / (1.0 - share).max(f64::EPSILON)
    } else {
        mana_damage + life_pool - life_used
    }
}

/// Sets `TotalNumberOfHits` and `TotalEHP` from the configured enemy hit damage.
fn total_ehp(env: &Env<'_>, out: &mut Poe1CalcOutput, pool: f64) {
    let mut incoming = 0.0;
    let mut taken = 0.0;
    for kind in DAMAGE_TYPES {
        let raw = env.enemy.damage(kind).unwrap_or(0.0);
        let damage = raw * env.enemy.crit_effect;
        let resist = 1.0 - out.stat(&format!("{kind}Resist")).min(100.0) / 100.0;
        let reduction = if kind == "Physical" {
            physical_reduction(env, out, damage)
        } else {
            out.stat(&format!("Base{kind}DamageReduction"))
        };
        incoming += raw;
        taken += damage * resist * (1.0 - reduction / 100.0) * damage_taken(env, kind);
    }
    if taken <= 0.0 {
        return;
    }
    let hits = total_pool(env, out, pool) / taken;
    out.set("totalEnemyDamageIn", incoming);
    out.set("totalTakenHit", taken);
    out.set("TotalNumberOfHits", hits);
    out.set("TotalEHP", hits * incoming);
}

/// Sets evade chances, `PhysicalDamageReduction`, and the `MaximumHitTaken` stats.
pub(super) fn calculate(env: &Env<'_>, out: &mut Poe1CalcOutput) {
    evade_chances(env, out);
    if let Some(damage) = default_enemy_damage(env) {
        let reduction = physical_reduction(env, out, damage);
        out.set("PhysicalDamageReduction", reduction);
    }
    if env.constants.is_none() {
        return;
    }
    let life = if out.flags.get("ChaosInoculation") == Some(&true) {
        1.0
    } else {
        out.stats
            .get("LifeUnreserved")
            .copied()
            .unwrap_or_else(|| out.stat("Life"))
    };
    let pool = life + out.stat("EnergyShield");
    total_ehp(env, out, pool);
    for kind in DAMAGE_TYPES {
        let hit = max_hit(env, out, kind, pool);
        out.set(&format!("{kind}MaximumHitTaken"), hit);
    }
}
