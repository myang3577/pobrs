//! Poison damage, duration, and stacks.

use pob_core::mod_db::{EvalConfig, KeywordFlags, ModStore, ModType};

use pob_core::breakdown::lua_format::ne;

use super::super::ailments::{
    HitState, dot_cfg_for, duration_base, skill_duration, source_range, weight_ailment,
};
use super::super::damage::TYPE_FLAGS;
use super::super::{hit::misc::Chances, timing};
use super::steps::{self, DamagingDuration, DotScale, Sides, SkillSteps};
use super::{ailment_percent, dot_effective_mult, dot_multiplier};
use crate::calc::breakdown::calcs::offense::ailments::poison::{self as breakdown, PoisonStacks};
use crate::calc::breakdown::calcs::offense::ailments::{self as ailments_breakdown, AilmentDps};
use crate::calc::breakdown::offense::AilmentOutput;
use crate::calc::modlib::{modifier, skill_data_flag, skill_data_num};
use crate::calc::{output::Poe1CalcOutput, setup::Env, weapon::DAMAGE_TYPES};

/// The damage types that poison, with the type flags of their conversion path, in the order of
/// the sum of their damage.
fn poison_sources(db: &dyn ModStore, cfg: &EvalConfig) -> Vec<(usize, u8)> {
    let mut sources = Vec::new();
    if !db.flag(&["DealNoChaos", "DealNoDamage"], cfg) {
        sources.push((4, 0));
    }
    if !db.flag(&["DealNoPhysical", "DealNoDamage"], cfg) {
        sources.push((0, TYPE_FLAGS[4]));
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
            sources.push((idx, TYPE_FLAGS[4]));
        }
    }
    sources
}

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
    for (idx, extra) in poison_sources(db, cfg) {
        let (min, max) = source_range(db, dot_cfg, state, idx, extra);
        if let Some(out) = emit.as_deref_mut() {
            out.set(&format!("Poison{}Min", DAMAGE_TYPES[idx]), min);
            out.set(&format!("Poison{}Max", DAMAGE_TYPES[idx]), max);
        }
        let mult = if idx == 4 { 1.0 } else { non_chaos_mult };
        total_min += min * mult;
        total_max += max * mult;
    }
    (total_min, total_max)
}

/// Source damage of the poisons of a hit: the average with the `DoT` multiplier, the range, and
/// the `DoT` multiplier.
fn poison_side_avg(
    db: &dyn ModStore,
    dot_cfg: &EvalConfig,
    cfg: &EvalConfig,
    state: &HitState<'_>,
    non_chaos_mult: f64,
    force_non_crit: bool,
    emit: Option<&mut Poe1CalcOutput>,
) -> (f64, (f64, f64), f64) {
    let (min, max) = poison_source_sum(db, dot_cfg, cfg, state, non_chaos_mult, emit);
    let multi = dot_multiplier(db, dot_cfg, "ChaosDotMultiplier", force_non_crit);
    (f64::midpoint(min, max) * multi, (min, max), multi)
}

/// The base duration of a poison and its modifier.
fn poison_duration(
    env: &Env<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    dot_cfg: &EvalConfig,
) -> (f64, f64) {
    let mut names = vec![
        "EnemyPoisonDuration",
        "EnemyAilmentDuration",
        "DamagingAilmentDuration",
    ];
    if skill_data_flag(db, cfg, "poisonIsSkillEffect") {
        names.push("Duration");
    }
    let self_mod = modifier(
        &env.enemy_db,
        &EvalConfig::default(),
        &["SelfPoisonDuration", "SelfAilmentDuration"],
    );
    let dur_mod = (modifier(db, dot_cfg, &names) * self_mod).max(0.0);
    let base = skill_duration(db, cfg, "poison", env.constants.misc.poison_duration_base);
    (
        duration_base(db, "PoisonDurationBase", base, dot_cfg),
        dur_mod,
    )
}

/// Number of active poisons. A stack limit counts the poisons of the hit that reaches it. Gives
/// the limit, and the number without it when the limit applies.
fn limited_stacks(
    db: &dyn ModStore,
    cfg: &EvalConfig,
    state: &HitState<'_>,
    per_hit: f64,
    stacks: f64,
) -> (f64, Option<(f64, Option<f64>)>) {
    let Some(limit) = db.min_val(&["PoisonStackLimit"], cfg) else {
        return (stacks, None);
    };
    if state.speed > 0.0 && limit > 0.0 && stacks > limit {
        let max = (limit / per_hit).ceil() * per_hit;
        (stacks.min(max), Some((limit, Some(stacks.max(max)))))
    } else {
        (stacks, Some((limit, None)))
    }
}

/// Number of poisons that one poisoning hit inflicts.
fn poisons_per_hit(db: &dyn ModStore, cfg: &EvalConfig) -> f64 {
    if db.flag(&["CannotMultiplePoison"], cfg) {
        return 1.0;
    }
    let chance = db.sum(ModType::Base, &["AdditionalPoisonChance"], cfg) / 100.0;
    1.0 + chance.min(1.0) + db.sum(ModType::Base, &["AdditionalPoisonStacks"], cfg)
}

/// Chances in percent of a hit to poison.
struct PoisonChance {
    on_hit: f64,
    on_crit: f64,
    /// Share of the poisons that damage other than chaos inflicts, on hit and on critical strike.
    non_chaos: (f64, f64),
}

impl PoisonChance {
    /// Chaos damage has its own chance to poison. The outputs then show the total chances.
    fn new(chances: Chances, out: &mut Poe1CalcOutput) -> Self {
        let own = (chances.poison_hit, chances.poison_crit);
        let chaos = chances.chaos_poison;
        if chaos <= 0.0 || out.stat("ChaosHitAverage") <= 0.0 {
            return Self {
                on_hit: own.0,
                on_crit: own.1,
                non_chaos: (1.0, 1.0),
            };
        }
        let total = |chance: f64| (chance + chaos).min(100.0);
        let (on_hit, on_crit) = (total(own.0), total(own.1));
        out.set("PoisonChanceOnHit", on_hit);
        out.set("PoisonChanceOnCrit", on_crit);
        Self {
            on_hit,
            on_crit,
            non_chaos: (own.0 / on_hit, own.1 / on_crit),
        }
    }
}

/// The duration of poison and the number of poisons on the enemy.
struct PoisonStackState {
    rate_mod: f64,
    /// Base duration and its modifier, and `debuffDurationMult`.
    duration: (f64, f64, f64),
    chance: PoisonChance,
    stacks: f64,
}

impl PoisonStackState {
    fn duration(&self) -> f64 {
        let (base, modifier, debuff) = self.duration;
        base * modifier / self.rate_mod * debuff
    }
}

/// Sets the duration and the stacks of poison.
fn poison_stacks(
    env: &Env<'_>,
    (db, cfg): (&dyn ModStore, &mut EvalConfig),
    chances: Chances,
    state: &HitState<'_>,
    out: &mut Poe1CalcOutput,
) -> PoisonStackState {
    let keywords = KeywordFlags::POISON | KeywordFlags::CHAOS_DOT;
    let global = EvalConfig::default();
    let enemy_rate = env
        .enemy_db
        .sum(ModType::Inc, &["SelfPoisonFaster"], &global);
    let rate_mod = (modifier(db, cfg, &["PoisonFaster"]) + enemy_rate / 100.0).max(f64::EPSILON);
    let (base, duration_mod) = poison_duration(env, db, cfg, &dot_cfg_for(cfg, keywords, true));
    let debuff = timing::debuff_duration_mult(env, cfg);
    let duration = base * duration_mod / rate_mod * debuff;
    out.set("PoisonDuration", duration);

    let chance = PoisonChance::new(chances, out);
    let cc = state.crit_chance / 100.0;
    let poison_prob = (chance.on_hit * (1.0 - cc) + chance.on_crit * cc) / 100.0;
    let per_hit = poisons_per_hit(db, cfg);
    let stack_multiplier = skill_data_num(db, cfg, "stackMultiplier").unwrap_or(1.0);
    let stacks = state.hit_chance / 100.0
        * poison_prob
        * per_hit
        * state.active(duration)
        * stack_multiplier
        * state.quantity;
    let (stacks, limit) = limited_stacks(db, cfg, state, per_hit, stacks);
    let configured = env.config.number("multiplierPoisonOnEnemy").unwrap_or(0.0);
    if stacks < per_hit && configured == 0.0 {
        cfg.conditions.insert("NonPoisonedOnly".to_owned(), true);
    }
    let non_poisoned = db.get_condition("NonPoisonedOnly", cfg);
    if let Some(b) = out.skill_breakdown() {
        let steps = PoisonStacks {
            duration,
            chance: poison_prob,
            hit_chance: state.hit_chance,
            per_hit,
            hits: state.hits,
            dps_multiplier: state.dps_multiplier,
            stack_multiplier,
            quantity: state.quantity,
            stacks,
            non_poisoned,
            limit,
        };
        breakdown::stacks(b, &steps);
    }
    PoisonStackState {
        rate_mod,
        duration: (base, duration_mod, debuff),
        chance,
        stacks: if non_poisoned {
            stacks.min(per_hit)
        } else {
            stacks
        },
    }
}

pub(in crate::calc::offense) fn calc_poison(
    env: &Env<'_>,
    (db, cfg): (&dyn ModStore, &mut EvalConfig),
    chances: Chances,
    state: &HitState<'_>,
    AilmentOutput { out, breakdown }: AilmentOutput<'_>,
) -> f64 {
    if (chances.poison_hit + chances.poison_crit + chances.chaos_poison) <= 0.0
        || db.flag(&["DealNoChaos", "DealNoDamage"], cfg)
    {
        return 0.0;
    }
    let stack = poison_stacks(env, (db, cfg), chances, state, out);
    let (on_hit, on_crit) = (stack.chance.on_hit, stack.chance.on_crit);
    let keywords = KeywordFlags::POISON | KeywordFlags::CHAOS_DOT;
    let hit_dot_cfg = dot_cfg_for(cfg, keywords, false);
    let crit_dot_cfg = dot_cfg_for(cfg, keywords, true);
    let never_crit = db.flag(&["AilmentsAreNeverFromCrit"], cfg);
    let (hit_mult, crit_mult) = stack.chance.non_chaos;
    let hit = poison_side_avg(db, &hit_dot_cfg, cfg, state, hit_mult, true, None);
    let crit = poison_side_avg(
        db,
        &crit_dot_cfg,
        cfg,
        state,
        crit_mult,
        never_crit,
        Some(&mut *out),
    );
    let (hit_multi, crit_multi) = (hit.2, crit.2);
    out.set("PoisonDotMulti", hit_multi);
    out.set("CritPoisonDotMulti", crit_multi);
    let (chance_out, base_avg) = weight_ailment(state.crit_chance, on_hit, on_crit, hit.0, crit.0);
    out.set("PoisonChance", chance_out);
    let percent = ailment_percent(db, cfg, "Poison", env.constants.misc.poison_percent_base);
    let base_dps = base_avg * percent * state.ailment_effect;
    let sides = Sides {
        chances: (on_hit, on_crit),
        crit_chance: state.crit_chance,
        hit,
        crit,
    };
    if out.breakdown().is_some() {
        let sources = poison_sources(db, cfg);
        steps::source_tables(db, (&hit_dot_cfg, &sources), state, "Poison", out);
        if let Some(b) = out.skill_breakdown() {
            ailments_breakdown::mode(b, "PoisonDPS", state.pass);
        }
        if let Some(b) = out.breakdown() {
            ailments_breakdown::application(b, state.pass, "Poison", &sides.application());
        }
    }
    if base_dps <= 0.0 {
        return 0.0;
    }
    let skill_crit = state.skill_crit_chance;
    let (_, dot_multi) = weight_ailment(skill_crit, on_hit, on_crit, hit_multi, crit_multi);
    out.set("PoisonDotMulti", dot_multi);
    let effect_mod = modifier(db, &crit_dot_cfg, &["AilmentEffect"]);
    let eff_mult = dot_effective_mult(env, &crit_dot_cfg, "Chaos");
    if env.mode.effective() {
        out.set("PoisonEffMult", eff_mult);
    }
    if let Some(b) = breakdown {
        b.add_ailment_dps_components(
            (base_dps, effect_mod, stack.rate_mod, eff_mult, 1.0),
            env.constants.misc.dot_dps_cap,
        );
    }
    let single_dps =
        (base_dps * effect_mod * stack.rate_mod * eff_mult).min(env.constants.misc.dot_dps_cap);
    if out.breakdown().is_some() {
        let scale = DotScale {
            name: "Poison",
            base: base_dps,
            percent: (percent, 1.0),
            effect_mod,
            rate: (stack.rate_mod, "damage rate modifier"),
            stacks: (1.0, None),
            eff_mult,
            dps: (single_dps, single_dps),
        };
        let steps = steps::dps_steps(&sides, &scale, state, env.constants.misc.dot_dps_cap);
        dps_breakdowns((env, &crit_dot_cfg), state, (&stack, &sides), &steps, out);
    }
    record_damage(
        state,
        (single_dps, stack.duration(), stack.stacks),
        env.constants.misc.dot_dps_cap,
        out,
    )
}

/// `breakdown.PoisonDotMulti`, the damage of `breakdown.PoisonDPS`, `TotalPoisonDPS`, and
/// `PoisonDamage` of a pass, and `PoisonEffMult` and `PoisonDuration` of the skill.
fn dps_breakdowns(
    (env, dot_cfg): (&Env<'_>, &EvalConfig),
    state: &HitState<'_>,
    (stack, sides): (&PoisonStackState, &Sides),
    steps: &AilmentDps,
    out: &mut Poe1CalcOutput,
) {
    let single = steps.dps.1;
    let duration = stack.duration();
    if let Some(b) = out.breakdown() {
        let crit_chances = (state.skill_crit_chance, state.skill_crit_chance);
        let multis = (sides.hit.2, sides.crit.2);
        ailments_breakdown::crit_dot(b, "PoisonDotMulti", multis, sides.chances, crit_chances);
        breakdown::dps(b, state.effects.ruthless, steps);
        let stacks = stack.stacks;
        if !state.show_average && ne(stacks, 1.0) {
            let total = single * stacks;
            breakdown::total(
                b,
                (single, stacks),
                (total, total.min(env.constants.misc.dot_dps_cap)),
            );
        }
        let names = ("PoisonDamage", "poison");
        let label = state.pass.label;
        ailments_breakdown::stack_damage(b, names, label, (single, duration), single * duration);
    }
    let (base, modifier, debuff) = stack.duration;
    let duration = DamagingDuration {
        base,
        modifier,
        rate: (stack.rate_mod, "damage rate modifier"),
        debuff,
        total: duration,
    };
    let skill = SkillSteps {
        ailment: "Poison",
        kind: "Chaos",
        source: true,
        eff_mult: steps.eff_mult,
        duration,
        usual_duration: env.constants.misc.poison_duration_base,
    };
    steps::skill_steps(env, dot_cfg, &skill, out);
}

/// Sets the damage outputs. Returns the DPS of all poisons.
fn record_damage(
    state: &HitState<'_>,
    (dps, duration, stacks): (f64, f64, f64),
    dot_dps_cap: f64,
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
    let total = (dps * active * state.quantity).min(dot_dps_cap);
    out.set("TotalPoisonDPS", total);
    total
}
