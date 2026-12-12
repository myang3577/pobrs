//! Ignite damage, duration, and burning ground.

use pob_core::mod_db::{EvalConfig, KeywordFlags, ModStore, ModType};

use super::super::ailments::{
    HitState, dot_cfg_for, duration_base, source_range, stack_potential, weight_ailment,
    weighted_ignite_dot_multi,
};
use super::super::damage::TYPE_FLAGS;
use super::super::hit::misc::Chances;
use super::steps::{self, DamagingDuration, DotScale, Sides, SkillSteps};
use super::{DOT_DPS_CAP, dot_effective_mult, dot_multiplier};
use crate::calc::breakdown::calcs::offence::ailments::ignite::{
    self as breakdown, IgniteStacks, IgniteUses,
};
use crate::calc::breakdown::calcs::offence::ailments::{self as ailments_breakdown, AilmentDps};
use crate::calc::breakdown::offence::AilmentOutput;
use crate::calc::modlib::modifier;
use crate::calc::output::Poe1CalcOutput;
use crate::calc::setup::Env;
use crate::calc::weapon::DAMAGE_TYPES;

const IGNITE_DURATION_BASE: f64 = 4.0;
const IGNITE_PERCENT_BASE: f64 = 0.9;

/// Damage type index with the minimum and maximum ignite source damage of that type.
type IgniteRanges = Vec<(usize, f64, f64)>;

/// The damage types that ignite, with the type flags of their conversion path, in the order of
/// the sum of their damage.
fn ignite_sources(db: &dyn ModStore, cfg: &EvalConfig) -> Vec<(usize, u8)> {
    let mut sources = Vec::new();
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
            sources.push((idx, extra));
        }
    }
    sources
}

fn ignite_source_sum(
    db: &dyn ModStore,
    dot_cfg: &EvalConfig,
    cfg: &EvalConfig,
    state: &HitState<'_>,
) -> (f64, f64, IgniteRanges) {
    let mut total_min = 0.0;
    let mut total_max = 0.0;
    let mut ranges = Vec::new();
    for (idx, extra) in ignite_sources(db, cfg) {
        let (min, max) = source_range(db, dot_cfg, state, idx, extra);
        ranges.push((idx, min, max));
        total_min += min;
        total_max += max;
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

/// The base duration of an ignite, and the modifiers of the player and of the enemy.
fn ignite_duration(env: &Env<'_>, db: &dyn ModStore, dot_cfg: &EvalConfig) -> (f64, f64, f64) {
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
    let enemy_mod = modifier(
        &env.enemy_db,
        &EvalConfig::default(),
        &[
            "SelfIgniteDuration",
            "SelfAilmentDuration",
            "SelfElementalAilmentDuration",
        ],
    )
    .max(0.0);
    (
        duration_base(db, "IgniteDurationBase", IGNITE_DURATION_BASE, dot_cfg),
        dur_mod,
        enemy_mod,
    )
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

/// Sets the burning ground of ignites. Gives its share of the damage of an ignite, the effective
/// DPS modifier of fire, and its damage per second.
fn record_ignite_burning_ground(
    env: &Env<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    per_stack: f64,
    out: &mut Poe1CalcOutput,
) -> Option<(f64, f64, f64)> {
    let ground = ["IgniteDpsAsBurningGround"];
    let no_skill = EvalConfig::default();
    let ground_percent = db
        .max_val(&ground, &no_skill)
        .unwrap_or(0.0)
        .max(env.enemy_db.max_val(&ground, &no_skill).unwrap_or(0.0));
    if ground_percent <= 0.0 {
        return None;
    }
    let fire_effective = dot_effective_mult(env, cfg, "Fire");
    let dps = (per_stack * fire_effective * ground_percent / 100.0).min(DOT_DPS_CAP);
    out.set("BurningGroundDPS", dps);
    out.set_flag("BurningGroundFromIgnite", true);
    Some((ground_percent, fire_effective, dps))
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

/// The duration of ignite and the number of ignites on the enemy.
struct IgniteStackState {
    rate_mod: f64,
    /// Base duration, the modifiers of the player and of the enemy, and `debuffDurationMult`.
    duration: (f64, f64, f64, f64),
    max_stacks: f64,
    stacks: f64,
    roll: f64,
}

impl IgniteStackState {
    fn duration(&self) -> f64 {
        let (base, player, enemy, debuff) = self.duration;
        base * player * enemy / self.rate_mod * debuff
    }
}

/// Sets the duration and the stacks of ignite.
fn ignite_stacks(
    env: &Env<'_>,
    (db, cfg): (&dyn ModStore, &EvalConfig),
    chances: Chances,
    state: &HitState<'_>,
    out: &mut Poe1CalcOutput,
) -> IgniteStackState {
    let crit_dot_cfg = dot_cfg_for(cfg, KeywordFlags::IGNITE | KeywordFlags::FIRE_DOT, true);
    let enemy_rate = env.enemy_db.sum(
        ModType::Inc,
        &["SelfIgniteBurnFaster"],
        &EvalConfig::default(),
    );
    let rate_mod = ((modifier(db, cfg, &["IgniteBurnFaster"]) + enemy_rate / 100.0)
        / modifier(db, cfg, &["IgniteBurnSlower"]).max(f64::EPSILON))
    .max(f64::EPSILON);
    let (base, player, enemy) = ignite_duration(env, db, &crit_dot_cfg);
    let debuff = super::super::timing::debuff_duration_mult(env, cfg);
    let duration = base * player * enemy / rate_mod * debuff;
    let max_stacks = max_ignite_stacks(db, cfg);
    out.set("IgniteDuration", duration);
    out.set("IgniteStacksMax", max_stacks);

    let cc = state.crit_chance / 100.0;
    let chance_per_hit = chances.ignite_hit * (1.0 - cc) + chances.ignite_crit * cc;
    out.set("IgniteChancePerHit", chance_per_hit);
    let active = active_hits(state, duration, out);
    let stacks = state.hit_chance / 100.0 * (chance_per_hit / 100.0) * active;
    let (potential, roll) = stack_potential(db, "Ignite", stacks, max_stacks);
    out.set("IgniteStackPotential", potential);
    out.set("IgniteRollAverage", roll);
    if out.skill_breakdown().is_some() {
        let time = out.stats.get("HitTime").or_else(|| out.stats.get("Time"));
        let time = time.copied().unwrap_or(f64::INFINITY);
        let uses = match state.ignite_cooldown {
            _ if state.on_death => IgniteUses::OnDeath,
            Some(cooldown) => IgniteUses::Cooldown(duration, cooldown, time),
            None if state.speed > 0.0 => IgniteUses::Speed(duration, time),
            None => IgniteUses::Once,
        };
        let overridden = db
            .override_val(&["IgniteStackPotentialOverride"], &EvalConfig::default())
            .and_then(|v| v.as_number());
        let steps = IgniteStacks {
            overridden,
            hit_chance: state.hit_chance,
            chance: chance_per_hit / 100.0,
            uses,
            dps_multiplier: state.dps_multiplier,
            max_stacks,
            stacks,
            potential,
            roll,
        };
        if let Some(b) = out.skill_breakdown() {
            breakdown::stacks(b, &steps);
        }
    }
    IgniteStackState {
        rate_mod,
        duration: (base, player, enemy, debuff),
        max_stacks,
        stacks,
        roll,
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
    let crit_dot_cfg = dot_cfg_for(cfg, KeywordFlags::IGNITE | KeywordFlags::FIRE_DOT, true);
    let stack = ignite_stacks(env, (db, cfg), chances, state, out);
    let stacks = stack.stacks;
    let sides = ignite_sides((db, cfg), (chances, &stack), (state, is_attack), out);
    let (hit_multi, crit_multi, ailment_crit) = (sides.hit.2, sides.crit.2, sides.crit_chance);
    let cc = state.crit_chance / 100.0;
    let (chance_out, base_avg) = weight_ailment(
        ailment_crit,
        chances.ignite_hit,
        chances.ignite_crit,
        sides.hit.0,
        sides.crit.0,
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
    let rate_mod = stack.rate_mod;
    let per_stack = base_dps * effect_mod * rate_mod;
    let applied_stacks = stacks.min(stack.max_stacks);
    if let Some(b) = breakdown {
        b.add_ailment_dps_components(
            (base_dps, effect_mod, rate_mod, eff_mult, applied_stacks),
            DOT_DPS_CAP,
        );
    }
    let uncapped = per_stack * applied_stacks * eff_mult;
    let dps = uncapped.min(DOT_DPS_CAP);
    let duration = stack.duration();
    out.set("IgniteDPS", dps);
    out.set("IgniteDamage", dps * duration);
    let stacking = db.flag(&["IgniteCanStack"], cfg);
    if stacking {
        out.set("TotalIgniteDPS", dps);
    }
    let ground = record_ignite_burning_ground(env, db, &crit_dot_cfg, per_stack, out);
    if out.breakdown().is_some() {
        let scale = DotScale {
            name: "Ignite",
            base: base_dps,
            percent: (IGNITE_PERCENT_BASE, 1.0),
            effect_mod,
            rate: (rate_mod, "burn rate modifier"),
            stacks: (applied_stacks, Some("avg ignite stacks")),
            eff_mult,
            dps: (uncapped, dps),
        };
        let steps = steps::dps_steps(&sides, &scale, state);
        let ground = ground.map(|(percent, fire, ground)| (per_stack, percent, fire, ground));
        let used = (env, &crit_dot_cfg, eff_kind);
        dps_breakdowns(
            used,
            (state, stacking),
            (&stack, &sides),
            (&steps, ground),
            out,
        );
    }
    dps
}

/// The source damage of the ignites of hits and of critical strikes. Sets the source damage of a
/// skill that is not an attack, and the breakdowns of the source damage.
fn ignite_sides(
    (db, cfg): (&dyn ModStore, &EvalConfig),
    (chances, stack): (Chances, &IgniteStackState),
    (state, is_attack): (&HitState<'_>, bool),
    out: &mut Poe1CalcOutput,
) -> Sides {
    let hit_dot_cfg = dot_cfg_for(cfg, KeywordFlags::IGNITE | KeywordFlags::FIRE_DOT, false);
    let crit_dot_cfg = dot_cfg_for(cfg, KeywordFlags::IGNITE | KeywordFlags::FIRE_DOT, true);
    let never_crit = db.flag(&["AilmentsAreNeverFromCrit"], cfg);
    let roll_avg = stack.roll;
    let (hit_avg, hit_multi, hit_min, hit_max, _) =
        ignite_side(db, &hit_dot_cfg, cfg, state, roll_avg, true);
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
    let cc = state.crit_chance / 100.0;
    let sides = Sides {
        chances: (chances.ignite_hit, chances.ignite_crit),
        crit_chance: 100.0 * (1.0 - (1.0 - cc).powf(stack.stacks.max(1.0))),
        hit: (hit_avg, (hit_min, hit_max), hit_multi),
        crit: (crit_avg, (total_min, total_max), crit_multi),
    };
    if out.breakdown().is_some() {
        let sources = ignite_sources(db, cfg);
        steps::source_tables(db, (&hit_dot_cfg, &sources), state, "Ignite", out);
        let derivation = sides.derivation(roll_avg, state.crit_chance);
        if let Some(b) = out.skill_breakdown() {
            breakdown::derivation(b, &derivation);
        }
        if let Some(b) = out.breakdown() {
            ailments_breakdown::application(b, state.pass, "Ignite", &sides.application());
        }
    }
    sides
}

/// `breakdown.IgniteDotMulti`, the damage of `breakdown.IgniteDPS`, and `IgniteDamage` of a
/// pass, and `IgniteEffMult`, `BurningGroundDPS`, and `IgniteDuration` of the skill. `ground`
/// has the damage per second of an ignite, the share of the burning ground, the effective DPS
/// modifier of fire, and the damage per second of the burning ground.
fn dps_breakdowns(
    (env, dot_cfg, kind): (&Env<'_>, &EvalConfig, &str),
    (state, stacking): (&HitState<'_>, bool),
    (stack, sides): (&IgniteStackState, &Sides),
    (steps, ground): (&AilmentDps, Option<(f64, f64, f64, f64)>),
    out: &mut Poe1CalcOutput,
) {
    let duration = stack.duration();
    let dps = steps.dps.1;
    if let Some(b) = out.breakdown() {
        breakdown::dps(b, state.effects.ruthless, steps);
        sides.crit_dot(b, "IgniteDotMulti", state.skill_crit_chance);
        if stacking {
            let names = ("IgniteDamage", "ignite");
            let label = state.pass.label;
            ailments_breakdown::stack_damage(b, names, label, (dps, duration), dps * duration);
        }
    }
    if let Some((per_stack, percent, fire, ground)) = ground
        && let Some(b) = out.skill_breakdown()
    {
        breakdown::burning_ground(b, (per_stack, percent), fire, ground);
    }
    let (base, player, enemy, debuff) = stack.duration;
    let duration = DamagingDuration {
        base,
        modifier: player * enemy,
        rate: (stack.rate_mod, "burn rate modifier"),
        debuff,
        total: duration,
    };
    let skill = SkillSteps {
        ailment: "Ignite",
        kind,
        source: true,
        eff_mult: steps.eff_mult,
        duration,
        usual_duration: IGNITE_DURATION_BASE,
    };
    steps::skill_steps(env, dot_cfg, &skill, out);
}
