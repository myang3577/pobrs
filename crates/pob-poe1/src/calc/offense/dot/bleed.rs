//! Bleeding damage, duration, and stacks.

use pob_core::mod_db::{EvalConfig, KeywordFlags, ModStore, ModType};

use super::super::ailments::{
    self, HitState, dot_cfg_for, source_range, traced_source_range, weight_ailment,
    weighted_dot_multi,
};
use super::super::hit::misc::Chances;
use super::super::timing;
use super::steps::{self, DamagingDuration, DotScale, Sides, SkillSteps};
use super::{ailment_percent, dot_effective_mult, dot_multiplier};
use crate::calc::breakdown::calcs::offense::ailments::bleed::{self as breakdown, BleedStacks};
use crate::calc::breakdown::calcs::offense::ailments::{self as ailments_breakdown};
use crate::calc::breakdown::offense::AilmentOutput;
use crate::calc::modlib::{modifier, skill_data_flag, skill_data_num};
use crate::calc::output::Poe1CalcOutput;
use crate::calc::setup::Env;

/// Source damage of the bleeding of a hit: the average with the `DoT` multiplier, the range, and
/// the `DoT` multiplier.
type Side = (f64, (f64, f64), f64);

/// The [`Side`] of the bleeding of a hit.
fn side(
    db: &dyn ModStore,
    dot_cfg: &EvalConfig,
    state: &HitState<'_>,
    roll_avg: f64,
    force_non_crit: bool,
) -> Side {
    let (min, max) = source_range(db, dot_cfg, state, 0, 0);
    let multi = dot_multiplier(db, dot_cfg, "PhysicalDotMultiplier", force_non_crit);
    (
        (min + (max - min) * roll_avg / 100.0) * multi,
        (min, max),
        multi,
    )
}

/// The base duration of a bleed and its modifier.
fn bleed_duration(
    env: &Env<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    dot_cfg: &EvalConfig,
) -> (f64, f64) {
    let mut names = vec![
        "EnemyBleedDuration",
        "EnemyAilmentDuration",
        "DamagingAilmentDuration",
    ];
    if skill_data_flag(db, cfg, "bleedIsSkillEffect") {
        names.push("Duration");
    }
    let enemy = &env.enemy_db;
    let self_mod = modifier(
        enemy,
        &EvalConfig::default(),
        &["SelfBleedDuration", "SelfAilmentDuration"],
    );
    let expire = modifier(enemy, dot_cfg, &["BleedExpireRate"]);
    let duration_mod = (modifier(db, dot_cfg, &names) * self_mod / expire).max(0.0);
    let base = ailments::skill_duration(db, cfg, "bleed", env.constants.misc.bleed_duration_base);
    (
        ailments::duration_base(db, "BleedDurationBase", base, dot_cfg),
        duration_mod,
    )
}

/// The duration of bleeding and the number of bleeds on the enemy.
struct BleedStackState {
    max_stacks: f64,
    rate_mod: f64,
    /// Base duration and its modifier, and `debuffDurationMult`.
    duration: (f64, f64, f64),
    stacks: f64,
    potential: f64,
    roll: f64,
}

impl BleedStackState {
    fn duration(&self) -> f64 {
        let (base, modifier, debuff) = self.duration;
        base * modifier / self.rate_mod * debuff
    }
}

/// Sets the duration and the stacks of bleeding.
fn bleed_stacks(
    env: &Env<'_>,
    (db, cfg): (&dyn ModStore, &mut EvalConfig),
    (chances, totems): (Chances, Option<f64>),
    state: &HitState<'_>,
    out: &mut Poe1CalcOutput,
) -> BleedStackState {
    let keywords = KeywordFlags::BLEED | KeywordFlags::PHYSICAL_DOT;
    let max_stacks = db
        .override_val(&["BleedStacksMax"], cfg)
        .and_then(|v| v.as_number())
        .unwrap_or_else(|| db.sum(ModType::Base, &["BleedStacksMax"], cfg))
        .max(1.0);
    let global = EvalConfig::default();
    let enemy_rate = env
        .enemy_db
        .sum(ModType::Inc, &["SelfBleedFaster"], &global);
    let rate_mod = (modifier(db, cfg, &["BleedFaster"]) + enemy_rate / 100.0).max(f64::EPSILON);
    let (base, duration_mod) = bleed_duration(env, db, cfg, &dot_cfg_for(cfg, keywords, true));
    let debuff = timing::debuff_duration_mult(env, cfg);
    let duration = base * duration_mod / rate_mod * debuff;
    out.set("BleedStacksMax", max_stacks);
    out.set("BleedDuration", duration);

    let cc = state.crit_chance / 100.0;
    let chance = (chances.bleed_hit * (1.0 - cc) + chances.bleed_crit * cc) / 100.0;
    let applied =
        state.hit_chance / 100.0 * chance * state.active(duration) * totems.unwrap_or(1.0);
    let configured = env
        .enemy_db
        .sum(ModType::Base, &["Multiplier:BleedStacks"], &global);
    let stacks = if configured > 0.0 {
        configured
    } else {
        applied
    };
    let (potential, roll) = ailments::stack_potential(db, "Bleed", stacks, max_stacks);
    let overridden = db.override_val(&["BleedStackPotentialOverride"], &global);
    if stacks < 1.0 && (overridden.is_none() || potential <= 1.0) {
        cfg.conditions.insert("SingleBleed".to_owned(), true);
    }
    out.set("BleedStackPotential", potential);
    out.set("BleedRollAverage", roll);
    let time = out.stats.get("HitTime").or_else(|| out.stats.get("Time"));
    let time = time.copied().unwrap_or(0.0);
    if let Some(b) = out.skill_breakdown() {
        let steps = BleedStacks {
            overridden: overridden
                .and_then(|v| v.as_number())
                .map(|v| v / max_stacks),
            hit_chance: state.hit_chance,
            chance,
            duration: (state.speed > 0.0).then_some((duration, time)),
            dps_multiplier: state.dps_multiplier,
            totems,
            max_stacks,
            stacks,
            potential,
            roll,
        };
        breakdown::stacks(b, &steps);
    }
    BleedStackState {
        max_stacks,
        rate_mod,
        duration: (base, duration_mod, debuff),
        stacks,
        potential,
        roll,
    }
}

/// Sets the source damage and the `DoT` multipliers of the bleeding of hits and of critical
/// strikes. The crit pass comes last (`CalcOffence.lua:4563-4585`).
fn record_sides(out: &mut Poe1CalcOutput, hit: Side, crit: Side) {
    out.set("BleedPhysicalMin", crit.1.0);
    out.set("BleedPhysicalMax", crit.1.1);
    out.set("BleedDotMulti", hit.2);
    out.set("CritBleedDotMulti", crit.2);
}

/// Sets the outputs of bleeding. Returns its DPS. A single bleeding changes the conditions of
/// `cfg` (`CalcOffence.lua:4509`).
pub(in crate::calc::offense) fn calc_bleed(
    env: &Env<'_>,
    (db, cfg): (&dyn ModStore, &mut EvalConfig),
    chances: Chances,
    state: &HitState<'_>,
    totems: Option<f64>,
    AilmentOutput { out, breakdown }: AilmentOutput<'_>,
) -> f64 {
    if (chances.bleed_hit + chances.bleed_crit) <= 0.0
        || db.flag(&["DealNoPhysical", "DealNoDamage"], cfg)
    {
        return 0.0;
    }
    let stack = bleed_stacks(env, (db, cfg), (chances, totems), state, out);
    let keywords = KeywordFlags::BLEED | KeywordFlags::PHYSICAL_DOT;
    let crit_dot_cfg = dot_cfg_for(cfg, keywords, true);
    let never_crit = db.flag(&["AilmentsAreNeverFromCrit"], cfg);
    let hit_dot_cfg = dot_cfg_for(cfg, keywords, false);
    let hit = side(db, &hit_dot_cfg, state, stack.roll, true);
    let crit = side(db, &crit_dot_cfg, state, stack.roll, never_crit);
    record_sides(out, hit, crit);
    let cc = state.crit_chance / 100.0;
    let ailment_crit = 100.0 * (1.0 - (1.0 - cc).powf(stack.potential.max(1.0)));
    let (chance_out, base_avg) = weight_ailment(
        ailment_crit,
        chances.bleed_hit,
        chances.bleed_crit,
        hit.0,
        crit.0,
    );
    out.set("BleedChance", chance_out);
    let percent = skill_data_num(db, cfg, "bleedBasePercent")
        .unwrap_or(env.constants.misc.bleed_percent_base);
    let percent = ailment_percent(db, cfg, "Bleed", percent);
    let base_dps = base_avg * percent / 100.0 * state.ailment_effect;
    let sides = Sides {
        chances: (chances.bleed_hit, chances.bleed_crit),
        crit_chance: ailment_crit,
        hit,
        crit,
    };
    if out.breakdown().is_some() {
        source_breakdowns(db, &hit_dot_cfg, state, (&sides, stack.roll), out);
    }
    if base_dps <= 0.0 {
        return 0.0;
    }
    let dot_multi = weighted_dot_multi(
        (hit.2, crit.2),
        chances.bleed_hit,
        chances.bleed_crit,
        state.skill_crit_chance / 100.0,
        ailment_crit / 100.0,
    );
    out.set("BleedDotMulti", dot_multi);
    let effect_mod = modifier(db, &crit_dot_cfg, &["AilmentEffect"]);
    let eff_mult = dot_effective_mult(env, &crit_dot_cfg, "Physical");
    out.set("BleedStacks", stack.stacks);
    if env.mode.effective() {
        out.set("BleedEffMult", eff_mult);
    }
    let applied_stacks = stack.stacks.min(stack.max_stacks);
    let rate_mod = stack.rate_mod;
    if let Some(b) = breakdown {
        b.add_ailment_dps_components(
            (base_dps, effect_mod, rate_mod, eff_mult, applied_stacks),
            env.constants.misc.dot_dps_cap,
        );
    }
    let uncapped = base_dps * effect_mod * rate_mod * applied_stacks * eff_mult;
    let dps = uncapped.min(env.constants.misc.dot_dps_cap);
    out.set("BaseBleedDPS", uncapped);
    out.set("BleedDPS", dps);
    out.set("BleedDamage", uncapped * stack.duration());
    if out.breakdown().is_some() {
        let scale = DotScale {
            name: "Bleed",
            base: base_dps,
            percent: (percent, 100.0),
            effect_mod,
            rate: (rate_mod, "damage rate modifier"),
            stacks: (applied_stacks, Some("avg bleed stacks")),
            eff_mult,
            dps: (uncapped, dps),
        };
        dps_breakdowns((env, &crit_dot_cfg), state, (&sides, &stack), &scale, out);
    }
    dps
}

/// `breakdown.BleedDotMulti`, the damage of `breakdown.BleedDPS`, and the skill breakdowns of
/// bleeding.
fn dps_breakdowns(
    (env, crit_dot_cfg): (&Env<'_>, &EvalConfig),
    state: &HitState<'_>,
    (sides, stack): (&Sides, &BleedStackState),
    scale: &DotScale,
    out: &mut Poe1CalcOutput,
) {
    let steps = steps::dps_steps(sides, scale, state, env.constants.misc.dot_dps_cap);
    if let Some(b) = out.breakdown() {
        sides.crit_dot(b, "BleedDotMulti", state.skill_crit_chance);
        breakdown::dps(b, scale.percent.0, state.effects, &steps);
    }
    let (base, modifier, debuff) = stack.duration;
    let duration = DamagingDuration {
        base,
        modifier,
        rate: scale.rate,
        debuff,
        total: stack.duration(),
    };
    let skill = SkillSteps {
        ailment: "Bleed",
        kind: "Physical",
        source: false,
        eff_mult: scale.eff_mult,
        duration,
        usual_duration: base,
    };
    steps::skill_steps(env, crit_dot_cfg, &skill, out);
}

/// `breakdown.BleedPhysical`, the source damage of `breakdown.BleedDPS`, and `BleedChance` of a
/// pass, and `BleedDPS` of the skill.
fn source_breakdowns(
    db: &dyn ModStore,
    hit_dot_cfg: &EvalConfig,
    state: &HitState<'_>,
    (sides, roll): (&Sides, f64),
    out: &mut Poe1CalcOutput,
) {
    let (_, lines, rows) = traced_source_range(db, hit_dot_cfg, state, 0, 0);
    if let Some(b) = out.breakdown() {
        ailments_breakdown::source_damage(b, "BleedPhysical", lines, rows);
        breakdown::note(b);
        ailments_breakdown::application(b, state.pass, "Bleed", &sides.application());
    }
    let steps = sides.derivation(roll, state.crit_chance);
    if let Some(b) = out.skill_breakdown() {
        breakdown::derivation(b, &steps);
    }
}
