//! Chance to evade the attacks of the enemy.

use pob_core::BreakdownUnit::Percent;
use pob_core::breakdown::StatBreakdown;
use pob_core::mod_db::{ModStore, ModType};

use super::super::{cfg, flag};
use super::ward;
use crate::calc::breakdown::calcs::defence::avoidance::{self as calcs, Evade};
use crate::calc::breakdown::defence as breakdown;
use crate::calc::modlib::{hit_chance, modifier, round};
use crate::calc::output::Poe1CalcOutput;
use crate::calc::setup::Env;

/// A chance that does not depend on the evasion rating, with its name.
fn fixed_chance(env: &Env<'_>) -> Option<(&'static str, f64)> {
    if flag(env, "CannotEvade") || env.enemy_db.flag(&["CannotBeEvaded"], &cfg()) {
        Some(("Evasion disabled", 0.0))
    } else if flag(env, "AlwaysEvade") {
        Some(("Always evade", 100.0))
    } else {
        None
    }
}

/// Chances in percent to evade attacks, melee attacks, and projectile attacks, with the enemy
/// accuracy and the evasion against melee and projectile attacks.
fn rated_chances(
    env: &Env<'_>,
    out: &Poe1CalcOutput,
    mut detail: Option<&mut StatBreakdown>,
) -> ((f64, f64, f64), (f64, f64, f64)) {
    let cfg = cfg();
    let accuracy = env
        .constants
        .monster_tables
        .accuracy
        .at_level(env.enemy_level);
    let flat = env.db.sum(ModType::Base, &["EvadeChance"], &cfg);
    let max = env.constants.misc.evade_chance_cap;
    let acc = round(
        (accuracy + env.enemy_db.sum(ModType::Base, &["Accuracy"], &cfg))
            * modifier(&env.enemy_db, &cfg, &["Accuracy"]),
    );
    let enemy_hit = modifier(&env.enemy_db, &cfg, &["HitChance"]);
    let ward = ward::evasion(env, out);
    let base = |evasion| 100.0 - (hit_chance(evasion, acc) - flat) * enemy_hit;
    let mut stats = [0.0; 2];
    let mut chance = |stat: &str, extra: &str, index: usize| {
        let evasion = ward.unwrap_or_else(|| {
            round(out.stat("Evasion") * modifier(&env.db, &cfg, &[stat])).max(0.0)
        });
        stats[index] = evasion;
        let factor = modifier(&env.db, &cfg, &["EvadeChance", extra]);
        if extra == "MeleeEvadeChance"
            && let Some(b) = detail.as_deref_mut()
        {
            breakdown::capture_evasion(b, env, (evasion, acc, flat, enemy_hit, factor, max));
        }
        (base(evasion) * factor).clamp(0.0, max)
    };
    let chances = (
        base(ward.unwrap_or_else(|| out.stat("Evasion"))),
        chance("MeleeEvasion", "MeleeEvadeChance", 0),
        chance("ProjectileEvasion", "ProjectileEvadeChance", 1),
    );
    (chances, (acc, stats[0], stats[1]))
}

pub(super) fn evade_chances(
    env: &Env<'_>,
    out: &mut Poe1CalcOutput,
    detail: Option<&mut StatBreakdown>,
) {
    let (evade, melee, projectile) = if let Some((name, chance)) = fixed_chance(env) {
        if let Some(b) = detail {
            b.add_components(&[(name, chance, Percent)]);
        }
        (chance, chance, chance)
    } else {
        let ((evade, melee, projectile), (accuracy, melee_stat, projectile_stat)) =
            rated_chances(env, out, detail);
        let split = (melee - projectile).abs() >= f64::EPSILON;
        let shown = if split { "splitEvade" } else { "noSplitEvade" };
        out.set_flag(shown, true);
        let evade = if split { evade } else { melee };
        if let Some(b) = out.breakdown() {
            let lines = Evade {
                level: f64::from(env.enemy_level),
                level_configured: env.config.input_number("enemyLevel").is_some(),
                accuracy,
                chance: evade,
                melee: (melee_stat, melee),
                projectile: (projectile_stat, projectile),
            };
            calcs::evade(b, &lines);
        }
        (evade, melee, projectile)
    };
    out.set("MeleeEvadeChance", melee);
    out.set("ProjectileEvadeChance", projectile);
    out.set("EvadeChance", evade);
    if env.enemy.damage_type != "DamageOverTime" {
        out.set("AverageEvadeChance", (melee + projectile) / 4.0);
    }
}
