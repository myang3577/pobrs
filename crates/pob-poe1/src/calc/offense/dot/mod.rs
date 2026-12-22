//! Shared `DoT` multipliers, `Impale`, and skill-based `TotalDot` (`CalcOffence.lua`).

mod bleed;
mod combined;
mod hands;
mod ignite;
mod poison;
mod skill_dot;
mod steps;

pub(super) use self::bleed::calc_bleed;
pub(super) use self::combined::{finalize_combined_dps, show_average, show_average_flag};
pub(super) use self::hands::combine as combine_hands;
pub(super) use self::ignite::calc_ignite;
pub(super) use self::poison::calc_poison;
pub(super) use self::skill_dot::{calc_skill_dot, ground_dots};

use pob_core::mod_db::{EvalConfig, ModStore, ModType};

use super::mitigation;
use crate::calc::breakdown::calcs::offense::damage::Resistance;
use crate::calc::breakdown::calcs::offense::impale::{
    self as impale_breakdown, ImpaleHand, ImpaleSteps,
};
use crate::calc::{modlib, output::Poe1CalcOutput, setup::Env};

/// The share `base` of the source damage that the ailment `ailment` deals. A monster template
/// changes it for its ailments, and the skills of the monster add to that change.
fn ailment_percent(db: &dyn ModStore, cfg: &EvalConfig, ailment: &str, base: f64) -> f64 {
    let monster = db.sum(ModType::Base, &[&format!("Monster{ailment}Damage")], cfg);
    base * (1.0 + monster / 100.0)
}

pub(super) fn dot_effective_mult(env: &Env<'_>, cfg: &EvalConfig, kind: &str) -> f64 {
    dot_effective_mult_with_taken_cfg(env, cfg, cfg, kind)
}

fn dot_effective_mult_with_taken_cfg(
    env: &Env<'_>,
    resist_cfg: &EvalConfig,
    taken_cfg: &EvalConfig,
    kind: &str,
) -> f64 {
    if !env.mode.effective() {
        return 1.0;
    }
    dot_resistance(env, resist_cfg, taken_cfg, kind).mult
}

/// The enemy resistance against damage over time of `kind`, with the steps that
/// `breakdown.effMult` shows.
pub(super) fn dot_resistance(
    env: &Env<'_>,
    resist_cfg: &EvalConfig,
    taken_cfg: &EvalConfig,
    kind: &str,
) -> Resistance {
    let (taken_inc, taken_more) = mitigation::dot_damage_taken_mods(env, taken_cfg, kind);
    let taken = (1.0 + taken_inc / 100.0) * taken_more;
    let resist = if kind == "Physical" {
        let cap = env.constants.misc.enemy_physical_damage_reduction_cap;
        env.enemy_db
            .sum(
                ModType::Base,
                &["PhysicalDamageReduction"],
                &EvalConfig::default(),
            )
            .clamp(0.0, cap)
    } else {
        mitigation::enemy_resistance(env, resist_cfg, kind)
    };
    let yours = format!("Enemy{kind}ResistEqualToYours");
    let source = (kind != "Physical" && env.db.flag(&[&yours], &EvalConfig::default()))
        .then(|| format!("Your {kind} Resistance"));
    Resistance {
        resist,
        taken_inc,
        taken_more,
        source,
        use_res: true,
        effective: resist,
        inverted: -resist,
        mult: (1.0 - resist / 100.0) * taken,
        ..Resistance::default()
    }
}

pub(super) fn dot_multiplier(
    db: &dyn ModStore,
    dot_cfg: &EvalConfig,
    specific: &str,
    force_non_crit: bool,
) -> f64 {
    1.0 + dot_multiplier_percent(db, dot_cfg, specific, force_non_crit) / 100.0
}

/// The `DoT` multiplier in percent.
fn dot_multiplier_percent(
    db: &dyn ModStore,
    dot_cfg: &EvalConfig,
    specific: &str,
    force_non_crit: bool,
) -> f64 {
    let mut cfg = dot_cfg.clone();
    if force_non_crit {
        cfg.conditions.insert("CriticalStrike".to_owned(), false);
    }
    db.override_val(&["DotMultiplier"], &cfg)
        .and_then(|v| v.as_number())
        .unwrap_or_else(|| db.sum(ModType::Base, &["DotMultiplier", specific], &cfg))
}

/// Sets the impale outputs of one hand. Returns the damage that a hit adds to the impales on the
/// enemy, with the chance to hit.
pub(super) fn impale_hit(
    env: &Env<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    (on_hit, on_crit): (f64, f64),
    out: &mut Poe1CalcOutput,
) -> f64 {
    let stored_hit_avg = out.stat("impaleStoredHitAvg");
    // Upstream needs only a skill that can deal physical damage (`CalcOffence.lua:5647`).
    if db.flag(&["DealNoPhysical", "DealNoDamage"], cfg) || (on_hit + on_crit) <= 0.0 {
        return 0.0;
    }
    let cc = out.stat("CritChance") / 100.0;
    let impale_prob = (on_hit / 100.0 * (1.0 - cc) + on_crit / 100.0 * cc).min(1.0);
    let max_stacks = db.sum(ModType::Base, &["ImpaleStacksMax"], cfg)
        * (1.0 + db.sum(ModType::Base, &["ImpaleAdditionalDurationChance"], cfg) / 100.0);
    // The buff pass sets the default and the cap on the enemy (`normalize_impale_stacks`).
    let stacks = env
        .enemy_db
        .sum(ModType::Base, &["Multiplier:ImpaleStacks"], cfg)
        .min(max_stacks);
    let bleed_bonus = db.sum(ModType::Inc, &["ImpaleEffectOnBleed"], cfg)
        * (db.sum(ModType::Base, &["BleedChance"], cfg) / 100.0).min(1.0);
    let eff_inc = 1.0 + (db.sum(ModType::Inc, &["ImpaleEffect"], cfg) + bleed_bonus) / 100.0;
    let eff_more = (db.more(&["ImpaleEffect"], cfg) * 100.0).round() / 100.0;
    let stored_dmg = env.constants.misc.impale_stored_damage_base * eff_inc * eff_more;
    let hit_mod = stored_dmg * stacks;
    let cap = env.constants.misc.enemy_physical_damage_reduction_cap;
    let resist = if db.flag(&["IgnoreEnemyImpalePhysicalDamageReduction"], cfg) {
        0.0
    } else {
        let armor_dr = mitigation::armor_reduction(
            modlib::value(&env.enemy_db, &EvalConfig::default(), "Armour").max(0.0),
            hit_mod * stored_hit_avg,
        );
        (env.enemy_db.sum(
            ModType::Base,
            &["PhysicalDamageReduction"],
            &EvalConfig::default(),
        ) + db.sum(ModType::Base, &["EnemyImpalePhysicalDamageReduction"], cfg)
            + armor_dr)
            .clamp(0.0, cap)
    };
    let taken = mitigation::impale_damage_taken(env);
    let impale_mult = 1.0 + hit_mod * (1.0 - resist / 100.0) * impale_prob * taken;
    out.set("ImpaleStacksMax", max_stacks);
    out.set("ImpaleStacks", stacks);
    out.set("ImpaleStoredDamage", stored_dmg * 100.0);
    out.set("ImpaleModifier", impale_mult);
    if let Some(b) = out.breakdown() {
        let steps = ImpaleSteps {
            effect: eff_inc * eff_more,
            stored: stored_dmg,
            stacks,
            chance: impale_prob,
            resist,
            taken,
            modifier: impale_mult - 1.0,
        };
        impale_breakdown::modifier(b, &steps);
    }
    impale_hit_damage(out)
}

/// The values of the damage of the impales of the outputs of one weapon.
pub(super) fn impale_hand(out: &Poe1CalcOutput) -> ImpaleHand {
    ImpaleHand {
        stored_hit: out.stat("impaleStoredHitAvg"),
        hit_chance: out.stat("HitChance"),
        modifier: out.stats.get("ImpaleModifier").copied().unwrap_or(1.0),
    }
}

/// Damage of a hit to the impales of the outputs.
fn impale_hit_damage(out: &Poe1CalcOutput) -> f64 {
    let modifier = out.stats.get("ImpaleModifier").copied().unwrap_or(1.0);
    out.stat("impaleStoredHitAvg") * (modifier - 1.0) * out.stat("HitChance") / 100.0
}
