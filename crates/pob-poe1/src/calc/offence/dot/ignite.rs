//! Ignite damage, duration, and burning ground.

use pob_core::mod_db::{EvalConfig, KeywordFlags, ModStore, ModType};

use super::super::ailments::{
    HitState, dot_cfg_for, duration_base, source_range, stack_potential, weight_ailment,
    weighted_ignite_dot_multi,
};
use super::super::damage::TYPE_FLAGS;
use super::super::hit::misc::Chances;
use super::{DOT_DPS_CAP, dot_effective_mult, dot_multiplier};
use crate::calc::breakdown::offence::AilmentOutput;
use crate::calc::modlib::modifier;
use crate::calc::output::Poe1CalcOutput;
use crate::calc::setup::Env;
use crate::calc::weapon::DAMAGE_TYPES;

const IGNITE_DURATION_BASE: f64 = 4.0;
const IGNITE_PERCENT_BASE: f64 = 0.9;

/// Damage type index with the minimum and maximum ignite source damage of that type.
type IgniteRanges = Vec<(usize, f64, f64)>;

fn ignite_source_sum(
    db: &dyn ModStore,
    dot_cfg: &EvalConfig,
    cfg: &EvalConfig,
    state: &HitState<'_>,
) -> (f64, f64, IgniteRanges) {
    let mut total_min = 0.0;
    let mut total_max = 0.0;
    let mut ranges = Vec::new();
    for (idx, can_flag, cannot_flag, extra) in [
        (3usize, None, Some("FireCannotIgnite"), 0u8),
        (0usize, Some("PhysicalCanIgnite"), None, TYPE_FLAGS[3]),
        (1usize, Some("LightningCanIgnite"), None, TYPE_FLAGS[3]),
        (2usize, Some("ColdCanIgnite"), None, TYPE_FLAGS[3]),
        (4usize, Some("ChaosCanIgnite"), None, TYPE_FLAGS[3]),
    ] {
        let allowed = match can_flag {
            Some(f) => db.flag(&[f, "AllDamageCanIgnite"], cfg),
            None => cannot_flag.is_none_or(|f| !db.flag(&[f], cfg)),
        };
        if allowed
            && !db.flag(
                &[&format!("DealNo{}", DAMAGE_TYPES[idx]), "DealNoDamage"],
                cfg,
            )
        {
            let (min, max) = source_range(db, dot_cfg, state, idx, extra);
            ranges.push((idx, min, max));
            total_min += min;
            total_max += max;
        }
    }
    (total_min, total_max, ranges)
}

fn ignite_side(
    db: &dyn ModStore,
    dot_cfg: &EvalConfig,
    cfg: &EvalConfig,
    state: &HitState<'_>,
    roll_avg: f64,
    force_non_crit: bool,
) -> (f64, f64, f64, f64, IgniteRanges) {
    let (min, max, ranges) = ignite_source_sum(db, dot_cfg, cfg, state);
    let multi = dot_multiplier(db, dot_cfg, "FireDotMultiplier", force_non_crit);
    let avg = (min + (max - min) * roll_avg / 100.0) * multi;
    (avg, multi, min, max, ranges)
}

fn ignite_duration(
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
            "EnemyIgniteDuration",
            "EnemyAilmentDuration",
            "EnemyElementalAilmentDuration",
            "DamagingAilmentDuration",
        ],
    )
    .max(0.0);
    duration_base(db, "IgniteDurationBase", IGNITE_DURATION_BASE, dot_cfg)
        * dur_mod
        * modifier(
            &env.enemy_db,
            &EvalConfig::default(),
            &[
                "SelfIgniteDuration",
                "SelfAilmentDuration",
                "SelfElementalAilmentDuration",
            ],
        )
        .max(0.0)
        / rate_mod
        * super::super::timing::debuff_duration_mult(env, cfg)
}

/// Number of hits of which an ignite is active. A skill with a cooldown ignites once for each
/// use (`CalcOffence.lua:5083`).
fn active_hits(state: &HitState<'_>, duration: f64, out: &Poe1CalcOutput) -> f64 {
    if state.on_death {
        return state.dps_multiplier;
    }
    let Some(cooldown) = state.ignite_cooldown else {
        return state.active(duration);
    };
    let time = |name: &str| out.stats.get(name).copied();
    // A spell that never triggers has no time.
    let use_time = time("HitTime").or_else(|| time("Time"));
    let interval = cooldown.max(use_time.unwrap_or(f64::INFINITY));
    if interval > 0.0 {
        duration / interval * state.dps_multiplier
    } else {
        state.active(duration)
    }
}

fn record_ignite_burning_ground(
    env: &Env<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    per_stack: f64,
    out: &mut Poe1CalcOutput,
) {
    let ground = ["IgniteDpsAsBurningGround"];
    let no_skill = EvalConfig::default();
    let ground_percent = db
        .max_val(&ground, &no_skill)
        .unwrap_or(0.0)
        .max(env.enemy_db.max_val(&ground, &no_skill).unwrap_or(0.0));
    if ground_percent > 0.0 {
        let fire_effective = dot_effective_mult(env, cfg, "Fire");
        out.set(
            "BurningGroundDPS",
            (per_stack * fire_effective * ground_percent / 100.0).min(DOT_DPS_CAP),
        );
        out.set_flag("BurningGroundFromIgnite", true);
    }
}

fn max_ignite_stacks(db: &dyn ModStore, cfg: &EvalConfig) -> f64 {
    if db.flag(&["IgniteCanStack"], cfg) {
        db.override_val(&["IgniteStacks"], cfg)
            .and_then(|v| v.as_number())
            .unwrap_or_else(|| 1.0 + db.sum(ModType::Base, &["IgniteStacks"], cfg))
            .max(1.0)
    } else {
        1.0
    }
}

pub(in crate::calc::offence) fn calc_ignite(
    env: &Env<'_>,
    is_attack: bool,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    chances: Chances,
    state: &HitState<'_>,
    AilmentOutput { out, breakdown }: AilmentOutput<'_>,
) -> f64 {
    let ignite_to_chaos = db.flag(&["IgniteToChaos"], cfg);
    let blocked = db.flag(&["DealNoFire", "DealNoDamage"], cfg)
        || (ignite_to_chaos && db.flag(&["DealNoChaos"], cfg));
    if (chances.ignite_hit + chances.ignite_crit) <= 0.0 || blocked {
        return 0.0;
    }
    let hit_dot_cfg = dot_cfg_for(cfg, KeywordFlags::IGNITE | KeywordFlags::FIRE_DOT, false);
    let crit_dot_cfg = dot_cfg_for(cfg, KeywordFlags::IGNITE | KeywordFlags::FIRE_DOT, true);
    let enemy_rate = env.enemy_db.sum(
        ModType::Inc,
        &["SelfIgniteBurnFaster"],
        &EvalConfig::default(),
    );
    let rate_mod = ((modifier(db, cfg, &["IgniteBurnFaster"]) + enemy_rate / 100.0)
        / modifier(db, cfg, &["IgniteBurnSlower"]).max(f64::EPSILON))
    .max(f64::EPSILON);
    let duration = ignite_duration(env, db, cfg, &crit_dot_cfg, rate_mod);
    let max_stacks = max_ignite_stacks(db, cfg);
    out.set("IgniteDuration", duration);
    out.set("IgniteStacksMax", max_stacks);

    let cc = state.crit_chance / 100.0;
    let chance_per_hit = chances.ignite_hit * (1.0 - cc) + chances.ignite_crit * cc;
    out.set("IgniteChancePerHit", chance_per_hit);
    let active = active_hits(state, duration, out);
    let stacks = state.hit_chance / 100.0 * (chance_per_hit / 100.0) * active;
    let (potential, roll_avg) = stack_potential(db, "Ignite", stacks, max_stacks);
    out.set("IgniteStackPotential", potential);
    out.set("IgniteRollAverage", roll_avg);
    let never_crit = db.flag(&["AilmentsAreNeverFromCrit"], cfg);

    let (hit_avg, hit_multi, _, _, _) = ignite_side(db, &hit_dot_cfg, cfg, state, roll_avg, true);
    let (crit_avg, crit_multi, total_min, total_max, ranges) =
        ignite_side(db, &crit_dot_cfg, cfg, state, roll_avg, never_crit);
    if !is_attack {
        out.set("IgniteDotMulti", hit_multi);
        out.set("CritIgniteDotMulti", crit_multi);
        out.set("IgniteTotalMin", total_min);
        out.set("IgniteTotalMax", total_max);
        for (idx, min, max) in ranges {
            out.set(&format!("Ignite{}Min", DAMAGE_TYPES[idx]), min);
            out.set(&format!("Ignite{}Max", DAMAGE_TYPES[idx]), max);
        }
    }
    let ailment_crit = 100.0 * (1.0 - (1.0 - cc).powf(stacks.max(1.0)));
    let (chance_out, base_avg) = weight_ailment(
        ailment_crit,
        chances.ignite_hit,
        chances.ignite_crit,
        hit_avg,
        crit_avg,
    );
    out.set("IgniteChance", chance_out);
    let base_dps = base_avg * IGNITE_PERCENT_BASE * state.ailment_effect;
    if base_dps <= 0.0 {
        return 0.0;
    }
    if !is_attack {
        out.set(
            "IgniteDotMulti",
            weighted_ignite_dot_multi(
                hit_multi,
                crit_multi,
                chances.ignite_hit,
                chances.ignite_crit,
                cc,
                ailment_crit / 100.0,
            ),
        );
    }
    let effect_mod = modifier(db, &crit_dot_cfg, &["AilmentEffect"]);
    let eff_kind = if ignite_to_chaos { "Chaos" } else { "Fire" };
    let eff_mult = dot_effective_mult(env, &crit_dot_cfg, eff_kind);
    if env.mode.effective() {
        out.set("IgniteEffMult", eff_mult);
    }
    let per_stack = base_dps * effect_mod * rate_mod;
    let applied_stacks = stacks.min(max_stacks);
    if let Some(b) = breakdown {
        b.add_ailment_dps_components(
            (base_dps, effect_mod, rate_mod, eff_mult, applied_stacks),
            DOT_DPS_CAP,
        );
    }
    let dps = (per_stack * applied_stacks * eff_mult).min(DOT_DPS_CAP);
    out.set("IgniteDPS", dps);
    out.set("IgniteDamage", dps * duration);
    if db.flag(&["IgniteCanStack"], cfg) {
        out.set("TotalIgniteDPS", dps);
    }
    record_ignite_burning_ground(env, db, &crit_dot_cfg, per_stack, out);
    dps
}
