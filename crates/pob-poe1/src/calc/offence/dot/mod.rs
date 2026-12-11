//! Shared `DoT` multipliers, `Impale`, and skill-based `TotalDot` (`CalcOffence.lua`).

mod ignite;
mod skill_dot;

pub(super) use self::ignite::calc_ignite;
pub(super) use self::skill_dot::{calc_skill_dot, ground_dots};

use pob_core::mod_db::{EvalConfig, ModStore, ModType};

use super::mitigation;
use crate::calc::{output::Poe1CalcOutput, setup::Env};

const IMPALE_STORED_BASE: f64 = 0.1;
pub(in crate::calc) const DOT_DPS_CAP: f64 = 35_791_394.0;

pub(super) fn dot_effective_mult(env: &Env<'_>, cfg: &EvalConfig, kind: &str) -> f64 {
    dot_effective_mult_with_taken_cfg(env, cfg, cfg, kind)
}

fn dot_effective_mult_with_taken_cfg(
    env: &Env<'_>,
    resist_cfg: &EvalConfig,
    taken_cfg: &EvalConfig,
    kind: &str,
) -> f64 {
    let taken = mitigation::dot_damage_taken(env, taken_cfg, kind);
    if kind == "Physical" {
        let cap = env.constants.misc.enemy_physical_damage_reduction_cap;
        let pdr = env
            .enemy_db
            .sum(
                ModType::Base,
                &["PhysicalDamageReduction"],
                &EvalConfig::default(),
            )
            .clamp(0.0, cap);
        return (1.0 - pdr / 100.0) * env.enemy.damage_taken_mult * taken;
    }
    let resist = mitigation::enemy_resistance(env, resist_cfg, kind);
    (1.0 - resist / 100.0) * env.enemy.damage_taken_mult * taken
}

pub(super) fn dot_multiplier(
    db: &dyn ModStore,
    dot_cfg: &EvalConfig,
    specific: &str,
    force_non_crit: bool,
) -> f64 {
    let mut cfg = dot_cfg.clone();
    if force_non_crit {
        cfg.conditions.insert("CriticalStrike".to_owned(), false);
    }
    let val = db
        .override_val(&["DotMultiplier"], &cfg)
        .and_then(|v| v.as_number())
        .unwrap_or_else(|| db.sum(ModType::Base, &["DotMultiplier", specific], &cfg));
    1.0 + val / 100.0
}

#[derive(Clone, Copy)]
pub(super) struct ImpaleInput {
    pub(super) speed: f64,
    pub(super) hit_chance: f64,
    pub(super) crit_chance: f64,
    pub(super) stored_hit_avg: f64,
    pub(super) on_hit: f64,
    pub(super) on_crit: f64,
}

pub(super) fn calc_impale(
    env: &Env<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    input: ImpaleInput,
    out: &mut Poe1CalcOutput,
) -> f64 {
    if input.stored_hit_avg <= 0.0 || (input.on_hit + input.on_crit) <= 0.0 {
        return 0.0;
    }
    let cc = input.crit_chance / 100.0;
    let impale_prob = (input.on_hit / 100.0 * (1.0 - cc) + input.on_crit / 100.0 * cc).min(1.0);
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
    let stored_dmg = IMPALE_STORED_BASE * eff_inc * eff_more;
    let hit_mod = stored_dmg * stacks;
    let cap = env.constants.misc.enemy_physical_damage_reduction_cap;
    let resist = if db.flag(&["IgnoreEnemyImpalePhysicalDamageReduction"], cfg) {
        0.0
    } else {
        let armour_dr =
            mitigation::armour_reduction(env.enemy.armour.max(0.0), hit_mod * input.stored_hit_avg);
        (env.enemy_db.sum(
            ModType::Base,
            &["PhysicalDamageReduction"],
            &EvalConfig::default(),
        ) + db.sum(ModType::Base, &["EnemyImpalePhysicalDamageReduction"], cfg)
            + armour_dr)
            .clamp(0.0, cap)
    };
    let taken = mitigation::impale_damage_taken(env);
    let impale_mult = 1.0 + hit_mod * (1.0 - resist / 100.0) * impale_prob * taken;
    let dps = input.stored_hit_avg * (impale_mult - 1.0) * input.hit_chance / 100.0 * input.speed;
    out.set("ImpaleStacksMax", max_stacks);
    out.set("ImpaleStacks", stacks);
    out.set("ImpaleStoredDamage", stored_dmg * 100.0);
    out.set("ImpaleModifier", impale_mult);
    out.set("ImpaleDPS", dps);
    out.set("WithImpaleDPS", out.stat("TotalDPS") + dps);
    dps
}

/// Sets `WithBleedDPS`, `WithIgniteDPS`, `WithPoisonDPS`, `TotalDot*`, `CombinedAvg`,
/// `CullingDPS`, and `CombinedDPS`.
#[expect(
    clippy::too_many_arguments,
    reason = "final offence aggregation passes the computed ailment DPS scalars cleanly"
)]
pub(super) fn finalize_combined_dps(
    db: &dyn ModStore,
    cfg: &EvalConfig,
    total_dps: f64,
    bleed_dps: f64,
    total_poison_dps: f64,
    ignite_dps: f64,
    impale_dps: f64,
    total_dot: f64,
    hit_speed: f64,
    show_avg: bool,
    out: &mut Poe1CalcOutput,
) -> f64 {
    let ground: f64 = ground_dots(out).iter().sum();
    let total_dot_dps =
        (total_dot + total_poison_dps + ignite_dps + bleed_dps + ground + out.stat("DecayDPS"))
            .min(DOT_DPS_CAP);
    let cull = super::cull::multiplier(db, cfg, out, hit_speed);
    let plain_dps = total_dps + impale_dps + total_dot_dps;
    let base_dps = if show_avg {
        out.stat("AverageDamage")
    } else {
        total_dps
    };
    let poison_avg = out.stat("PoisonDamage") * out.stat("PoisonStacks").max(1.0);
    let mut combined_avg = base_dps;
    if show_avg {
        combined_avg +=
            poison_avg + out.stat("IgniteDamage") + out.stat("BleedDamage") + impale_dps;
    }

    for (key, avg_val, dps_val) in [
        ("WithBleedDPS", out.stat("BleedDamage"), bleed_dps),
        ("WithIgniteDPS", out.stat("IgniteDamage"), ignite_dps),
        ("WithPoisonDPS", poison_avg, total_poison_dps),
    ] {
        out.set(key, base_dps + if show_avg { avg_val } else { dps_val });
    }
    if out.stat("TotalDotInstance") > 0.0 {
        out.set("WithDotDPS", base_dps + total_dot);
    }
    out.set("TotalDotDPS", total_dot_dps);
    out.set("CombinedAvg", combined_avg);
    out.set("CullingDPS", plain_dps * (cull - 1.0));
    out.set("CombinedDPS", plain_dps * cull);
    cull
}
