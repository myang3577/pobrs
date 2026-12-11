//! Poison damage, duration, and stacks.

use pob_core::mod_db::{EvalConfig, KeywordFlags, ModStore, ModType};

use super::super::ailments::{
    HitState, dot_cfg_for, duration_base, skill_duration, source_range, weight_ailment,
};
use super::super::damage::TYPE_FLAGS;
use super::super::{hit::misc::Chances, timing};
use super::{DOT_DPS_CAP, dot_effective_mult, dot_multiplier};
use crate::calc::breakdown::offence::AilmentOutput;
use crate::calc::{modlib::modifier, output::Poe1CalcOutput, setup::Env, weapon::DAMAGE_TYPES};

const POISON_DURATION_BASE: f64 = 2.0;
const POISON_PERCENT_BASE: f64 = 0.3;

fn poison_source_sum(
    db: &dyn ModStore,
    dot_cfg: &EvalConfig,
    cfg: &EvalConfig,
    state: &HitState<'_>,
    non_chaos_mult: f64,
    emit: Option<&mut Poe1CalcOutput>,
) -> (f64, f64) {
    let mut emit = emit;
    let mut total_min = 0.0;
    let mut total_max = 0.0;
    if !db.flag(&["DealNoChaos", "DealNoDamage"], cfg) {
        let (min, max) = source_range(db, dot_cfg, state, 4, 0);
        if let Some(out) = emit.as_deref_mut() {
            out.set("PoisonChaosMin", min);
            out.set("PoisonChaosMax", max);
        }
        total_min += min;
        total_max += max;
    }
    if !db.flag(&["DealNoPhysical", "DealNoDamage"], cfg) {
        let (min, max) = source_range(db, dot_cfg, state, 0, TYPE_FLAGS[4]);
        if let Some(out) = emit.as_deref_mut() {
            out.set("PoisonPhysicalMin", min);
            out.set("PoisonPhysicalMax", max);
        }
        total_min += min * non_chaos_mult;
        total_max += max * non_chaos_mult;
    }
    for (idx, flag_name) in [
        (1usize, "LightningCanPoison"),
        (2usize, "ColdCanPoison"),
        (3usize, "FireCanPoison"),
    ] {
        let kind = DAMAGE_TYPES[idx];
        if db.flag(&[flag_name, "AllDamageCanPoison"], cfg)
            && !db.flag(&[&format!("DealNo{kind}"), "DealNoDamage"], cfg)
        {
            let (min, max) = source_range(db, dot_cfg, state, idx, TYPE_FLAGS[4]);
            if let Some(out) = emit.as_deref_mut() {
                out.set(&format!("Poison{kind}Min"), min);
                out.set(&format!("Poison{kind}Max"), max);
            }
            total_min += min * non_chaos_mult;
            total_max += max * non_chaos_mult;
        }
    }
    (total_min, total_max)
}

fn poison_side_avg(
    db: &dyn ModStore,
    dot_cfg: &EvalConfig,
    cfg: &EvalConfig,
    state: &HitState<'_>,
    non_chaos_mult: f64,
    force_non_crit: bool,
    emit: Option<&mut Poe1CalcOutput>,
) -> (f64, f64) {
    let (min, max) = poison_source_sum(db, dot_cfg, cfg, state, non_chaos_mult, emit);
    let multi = dot_multiplier(db, dot_cfg, "ChaosDotMultiplier", force_non_crit);
    (f64::midpoint(min, max) * multi, multi)
}

fn poison_duration(
    env: &Env<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    dot_cfg: &EvalConfig,
    rate_mod: f64,
) -> f64 {
    let dur_mod = modifier(
        db,
        dot_cfg,
        &[
            "EnemyPoisonDuration",
            "EnemyAilmentDuration",
            "DamagingAilmentDuration",
        ],
    )
    .max(0.0);
    let base = skill_duration(db, cfg, "poison", POISON_DURATION_BASE);
    duration_base(db, "PoisonDurationBase", base, dot_cfg) * dur_mod / rate_mod
        * timing::debuff_duration_mult(env, cfg)
}

/// Number of poisons that one poisoning hit inflicts.
fn poisons_per_hit(db: &dyn ModStore, cfg: &EvalConfig) -> f64 {
    if db.flag(&["CannotMultiplePoison"], cfg) {
        return 1.0;
    }
    let chance = db.sum(ModType::Base, &["AdditionalPoisonChance"], cfg) / 100.0;
    1.0 + chance.min(1.0) + db.sum(ModType::Base, &["AdditionalPoisonStacks"], cfg)
}

pub(in crate::calc::offence) fn calc_poison(
    env: &Env<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    chances: Chances,
    state: &HitState<'_>,
    emit_parts: bool,
    AilmentOutput { out, breakdown }: AilmentOutput<'_>,
) -> f64 {
    if (chances.poison_hit + chances.poison_crit + chances.chaos_poison) <= 0.0
        || db.flag(&["DealNoChaos", "DealNoDamage"], cfg)
    {
        return 0.0;
    }
    let hit_dot_cfg = dot_cfg_for(cfg, KeywordFlags::POISON | KeywordFlags::CHAOS_DOT, false);
    let crit_dot_cfg = dot_cfg_for(cfg, KeywordFlags::POISON | KeywordFlags::CHAOS_DOT, true);
    let rate_mod = modifier(db, cfg, &["PoisonFaster"]).max(f64::EPSILON);
    let duration = poison_duration(env, db, cfg, &crit_dot_cfg, rate_mod);
    out.set("PoisonDuration", duration);

    let chaos_has_dmg = out.stat("ChaosHitAverage") > 0.0;
    let extra_c = if chaos_has_dmg {
        chances.chaos_poison
    } else {
        0.0
    };
    let on_hit = (chances.poison_hit + extra_c).min(100.0);
    let on_crit = (chances.poison_crit + extra_c).min(100.0);
    let cc = state.crit_chance / 100.0;
    let poison_prob = (on_hit * (1.0 - cc) + on_crit * cc) / 100.0;
    let additional = poisons_per_hit(db, cfg);
    let stacks = state.hit_chance / 100.0
        * poison_prob
        * additional
        * state.active(duration)
        * state.quantity;
    let never_crit = db.flag(&["AilmentsAreNeverFromCrit"], cfg);

    let hit_mult = if chaos_has_dmg && chances.chaos_poison > 0.0 && on_hit > 0.0 {
        chances.poison_hit / on_hit
    } else {
        1.0
    };
    let crit_mult = if chaos_has_dmg && chances.chaos_poison > 0.0 && on_crit > 0.0 {
        chances.poison_crit / on_crit
    } else {
        1.0
    };

    let (hit_avg, hit_multi) = poison_side_avg(db, &hit_dot_cfg, cfg, state, hit_mult, true, None);
    let (crit_avg, crit_multi) = poison_side_avg(
        db,
        &crit_dot_cfg,
        cfg,
        state,
        crit_mult,
        never_crit,
        emit_parts.then_some(&mut *out),
    );
    if emit_parts {
        out.set("PoisonDotMulti", hit_multi);
        out.set("CritPoisonDotMulti", crit_multi);
    }
    let (chance_out, base_avg) =
        weight_ailment(state.crit_chance, on_hit, on_crit, hit_avg, crit_avg);
    out.set("PoisonChance", chance_out);
    let base_dps = base_avg * POISON_PERCENT_BASE * state.ailment_effect;
    if base_dps <= 0.0 {
        return 0.0;
    }
    if emit_parts {
        let (_, dot_multi) =
            weight_ailment(state.crit_chance, on_hit, on_crit, hit_multi, crit_multi);
        out.set("PoisonDotMulti", dot_multi);
    }
    let effect_mod = modifier(db, &crit_dot_cfg, &["AilmentEffect"]);
    let eff_mult = dot_effective_mult(env, &crit_dot_cfg, "Chaos");
    out.set("PoisonEffMult", eff_mult);
    if let Some(b) = breakdown {
        b.add_ailment_dps_components((base_dps, effect_mod, rate_mod, eff_mult, 1.0), DOT_DPS_CAP);
    }
    let single_dps = (base_dps * effect_mod * rate_mod * eff_mult).min(DOT_DPS_CAP);
    record_damage(state, (single_dps, duration, stacks), out)
}

/// Sets the damage outputs. Returns the DPS of all poisons.
fn record_damage(
    state: &HitState<'_>,
    (dps, duration, stacks): (f64, f64, f64),
    out: &mut Poe1CalcOutput,
) -> f64 {
    out.set("PoisonDPS", dps);
    out.set("PoisonDamage", dps * duration);
    out.set("PoisonStacks", stacks);
    let active = if state.show_average {
        out.set("TotalPoisonAverageDamage", dps * duration);
        1.0
    } else {
        stacks
    };
    let total = (dps * active * state.quantity).min(DOT_DPS_CAP);
    out.set("TotalPoisonDPS", total);
    total
}
