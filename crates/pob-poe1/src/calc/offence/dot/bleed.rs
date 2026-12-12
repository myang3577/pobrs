//! Bleeding damage, duration, and stacks.

use pob_core::mod_db::{EvalConfig, KeywordFlags, ModStore, ModType};

use pob_core::breakdown::ailment::{Application, DamagingDuration};
use pob_core::breakdown::lua_format::ne;

use super::super::ailments::{
    self, HitState, dot_cfg_for, source_range, traced_source_range, weight_ailment,
};
use super::super::hit::misc::Chances;
use super::super::timing;
use super::{DOT_DPS_CAP, dot_effective_mult, dot_multiplier, dot_resistance};
use crate::calc::breakdown::calcs::offence::ailments::bleed::{self as breakdown, BleedStacks};
use crate::calc::breakdown::calcs::offence::ailments::{
    self as ailments_breakdown, AilmentDps, Derivation,
};
use crate::calc::breakdown::calcs::offence::damage as damage_breakdown;
use crate::calc::breakdown::offence::AilmentOutput;
use crate::calc::modlib::{modifier, skill_data_flag, skill_data_num};
use crate::calc::output::Poe1CalcOutput;
use crate::calc::setup::Env;

const BLEED_DURATION_BASE: f64 = 5.0;
const BLEED_PERCENT_BASE: f64 = 70.0;

/// Source damage of the bleeding of a hit: the average with the `DoT` multiplier, the range, and
/// the `DoT` multiplier.
fn side(
    db: &dyn ModStore,
    dot_cfg: &EvalConfig,
    state: &HitState<'_>,
    roll_avg: f64,
    force_non_crit: bool,
) -> (f64, (f64, f64), f64) {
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
    let base = ailments::skill_duration(db, cfg, "bleed", BLEED_DURATION_BASE);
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

/// Sets the outputs of bleeding. Returns its DPS. A single bleeding changes the conditions of
/// `cfg` (`CalcOffence.lua:4509`).
pub(in crate::calc::offence) fn calc_bleed(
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
    let percent = skill_data_num(db, cfg, "bleedBasePercent").unwrap_or(BLEED_PERCENT_BASE);
    let base_dps = base_avg * percent / 100.0 * state.ailment_effect;
    let sources = BleedSources {
        hit,
        crit,
        ailment_crit,
        percent,
        roll: stack.roll,
    };
    if out.breakdown().is_some() {
        source_breakdowns(db, (&hit_dot_cfg, chances), state, &sources, out);
    }
    if base_dps <= 0.0 {
        return 0.0;
    }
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
            DOT_DPS_CAP,
        );
    }
    let uncapped = base_dps * effect_mod * rate_mod * applied_stacks * eff_mult;
    let dps = uncapped.min(DOT_DPS_CAP);
    out.set("BleedDPS", dps);
    out.set("BleedDamage", uncapped * stack.duration());
    if out.breakdown().is_some() {
        let scale = |value: f64| value * effect_mod * rate_mod * applied_stacks * eff_mult;
        let (low, high) = sources.range(chances, state);
        let (low, high) = (scale(low), scale(high));
        let steps = AilmentDps {
            name: "Bleed",
            base: base_dps,
            effect_mod,
            rate: (rate_mod, "damage rate modifier"),
            stacks: Some((applied_stacks, "avg bleed stacks")),
            eff_mult,
            dps: (uncapped, dps),
            min: (low, low.min(DOT_DPS_CAP)),
            max: (high, high.min(DOT_DPS_CAP)),
        };
        let used = (env, &crit_dot_cfg, chances);
        dps_breakdowns(used, state, (&stack, &sources), &steps, out);
    }
    dps
}

/// `breakdown.BleedDotMulti` and the damage of `breakdown.BleedDPS` of a pass, and
/// `BleedEffMult` and `BleedDuration` of the skill.
fn dps_breakdowns(
    (env, dot_cfg, chances): (&Env<'_>, &EvalConfig, Chances),
    state: &HitState<'_>,
    (stack, sources): (&BleedStackState, &BleedSources),
    steps: &AilmentDps,
    out: &mut Poe1CalcOutput,
) {
    if let Some(b) = out.breakdown() {
        let crit_chances = (state.skill_crit_chance, sources.ailment_crit);
        let bleed_chances = (chances.bleed_hit, chances.bleed_crit);
        let multis = (sources.hit.2, sources.crit.2);
        ailments_breakdown::crit_dot(b, "BleedDotMulti", multis, bleed_chances, crit_chances);
        breakdown::dps(b, sources.percent, state.effects, steps);
    }
    let resistance = (env.mode.effective() && ne(steps.eff_mult, 1.0))
        .then(|| dot_resistance(env, dot_cfg, dot_cfg, "Physical"));
    let (base, modifier, debuff) = stack.duration;
    let duration = DamagingDuration {
        base,
        modifier,
        rate: (stack.rate_mod, "damage rate modifier"),
        debuff,
        total: stack.duration(),
    };
    let Some(b) = out.skill_breakdown() else {
        return;
    };
    if let Some(mut res) = resistance {
        res.source = None;
        b.set("BleedEffMult", damage_breakdown::eff_mult("Physical", &res));
    }
    if ne(duration.total, base) {
        ailments_breakdown::damaging_duration(b, "BleedDuration", &duration);
    }
}

/// The source damage of bleeding: average, range, and `DoT` multiplier of hits and of critical
/// strikes.
struct BleedSources {
    hit: (f64, (f64, f64), f64),
    crit: (f64, (f64, f64), f64),
    /// Critical strike chance of the bleeds.
    ailment_crit: f64,
    percent: f64,
    /// Average roll of the strongest bleed.
    roll: f64,
}

impl BleedSources {
    /// The lowest and the highest base damage per second.
    fn range(&self, chances: Chances, state: &HitState<'_>) -> (f64, f64) {
        let ((min, _), multi) = (self.hit.1, self.hit.2);
        let low = Application {
            chances: (chances.bleed_hit, chances.bleed_crit),
            crit_chance: self.ailment_crit,
            damage: (min * multi, 0.0),
            source_mult: 1.0,
        };
        let high = Application {
            crit_chance: 100.0,
            damage: (self.hit.1.1 * multi, self.crit.1.1 * self.crit.2),
            ..low
        };
        (
            low.base() * self.percent / 100.0,
            high.base() * self.percent / 100.0 * state.ailment_effect,
        )
    }
}

/// `breakdown.BleedPhysical`, the source damage of `breakdown.BleedDPS`, `BleedChance`, and
/// `BleedDotMulti` of a pass, and `BleedDPS` of the skill.
fn source_breakdowns(
    db: &dyn ModStore,
    (hit_dot_cfg, chances): (&EvalConfig, Chances),
    state: &HitState<'_>,
    sources: &BleedSources,
    out: &mut Poe1CalcOutput,
) {
    let (_, lines, rows) = traced_source_range(db, hit_dot_cfg, state, 0, 0);
    let (hit, crit) = (sources.hit, sources.crit);
    let app = Application {
        chances: (chances.bleed_hit, chances.bleed_crit),
        crit_chance: sources.ailment_crit,
        damage: (hit.0, crit.0),
        source_mult: 1.0,
    };
    if let Some(b) = out.breakdown() {
        ailments_breakdown::source_damage(b, "BleedPhysical", lines, rows);
        breakdown::note(b);
        ailments_breakdown::application(b, state.pass, "Bleed", &app);
    }
    let steps = Derivation {
        range: crit.1,
        roll: sources.roll,
        hit: (hit.2, hit.0),
        crit: (crit.2, crit.0),
        same: !ne(hit.0, crit.0) || state.crit_chance == 0.0,
    };
    if let Some(b) = out.skill_breakdown() {
        breakdown::derivation(b, &steps);
    }
}
