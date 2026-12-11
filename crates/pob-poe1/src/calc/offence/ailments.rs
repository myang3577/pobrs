//! Damaging ailments (`Bleed`, `Poison`, `Ignite`), `Impale`, `TotalDot`, and `CombinedDPS`
//! (`Modules/CalcOffence.lua`).

use pob_core::breakdown::StatBreakdown;
use pob_core::mod_db::{EvalConfig, KeywordFlags, ModFlags, ModStore, ModType};

use super::conversion::ConversionTable;
use super::damage::{DamageCalc, base_range};
use super::dot::{
    DOT_DPS_CAP, ImpaleInput, calc_ignite, calc_impale, calc_poison, calc_skill_dot,
    dot_effective_mult, dot_multiplier, finalize_combined_dps,
};
use super::hit::hit_pass::quantity_multiplier;
use super::hit::misc::{Chances, read_chances};
use super::skill::MainSkill;
use super::timing;
use crate::calc::breakdown::offence::AilmentOutput;
use crate::calc::modlib::{modifier, skill_data_flag};
use crate::calc::output::Poe1CalcOutput;
use crate::calc::setup::Env;

const BLEED_DURATION_BASE: f64 = 5.0;
const BLEED_PERCENT_BASE: f64 = 70.0;

#[derive(Debug, Clone, Copy, Default)]
pub(super) struct AilmentSummary {
    pub(super) bleed_dps: f64,
    pub(super) ignite_dps: f64,
    pub(super) total_poison_dps: f64,
    pub(super) impale_dps: f64,
    pub(super) total_dot: f64,
    /// Whether the `DoT` of several gems stacks (`skillFlags.DotCanStack`).
    pub(super) dot_can_stack: bool,
    /// `CullMultiplier` of the skill.
    pub(super) cull_multiplier: f64,
}

pub(super) struct HitState<'a> {
    pub(super) speed: f64,
    pub(super) hit_chance: f64,
    pub(super) crit_chance: f64,
    /// Effect of warcries and Fist of War on the damage of ailments.
    pub(super) exerted: f64,
    /// Number of copies of the skill that hit at the same time.
    pub(super) quantity: f64,
    /// The skill triggers when the player dies.
    pub(super) on_death: bool,
    /// DPS multiplier of the skill, which `speed` includes.
    pub(super) dps_multiplier: f64,
    /// The skill shows the damage of one use instead of its DPS.
    pub(super) show_average: bool,
    table: &'a ConversionTable,
    base: [(f64, f64); 5],
}

impl HitState<'_> {
    /// Number of hits of which an ailment with the duration is active. A skill without a cast
    /// time, attack time, or cooldown is used once.
    pub(super) fn active(&self, duration: f64) -> f64 {
        if self.speed > 0.0 {
            duration * self.speed
        } else {
            self.dps_multiplier
        }
    }
}

pub(in crate::calc) fn dot_cfg_for(
    cfg: &EvalConfig,
    kw: KeywordFlags,
    is_crit: bool,
) -> EvalConfig {
    let melee_hit = if cfg.flags.contains(ModFlags::MELEE) {
        ModFlags::MELEE_HIT
    } else {
        ModFlags::NONE
    };
    let mut dot_cfg = cfg.clone();
    dot_cfg.flags =
        ModFlags::DOT | ModFlags::AILMENT | (cfg.flags & ModFlags::POE1_WEAPON_MASK) | melee_hit;
    let base_kw = KeywordFlags::from_bits(cfg.keyword_flags.bits() & !KeywordFlags::HIT.bits());
    dot_cfg.keyword_flags = base_kw | kw | KeywordFlags::AILMENT;
    dot_cfg
        .conditions
        .insert("CriticalStrike".to_owned(), is_crit);
    dot_cfg
}

pub(super) fn source_range(
    db: &dyn ModStore,
    dot_cfg: &EvalConfig,
    state: &HitState<'_>,
    kind_idx: usize,
    extra_flags: u8,
) -> (f64, f64) {
    let calc = DamageCalc {
        db,
        cfg: dot_cfg,
        table: state.table,
        base: state.base,
    };
    let (min, max) = calc.damage(kind_idx, extra_flags, false);
    let kept = state.table.kept[kind_idx];
    (min * kept, max * kept)
}

pub(super) fn weight_ailment(
    crit_chance_pct: f64,
    on_hit: f64,
    on_crit: f64,
    hit_val: f64,
    crit_val: f64,
) -> (f64, f64) {
    let cfh = on_hit * (1.0 - crit_chance_pct / 100.0);
    let cfc = on_crit * crit_chance_pct / 100.0;
    let sum = cfh + cfc;
    if sum <= 0.0 {
        return (0.0, 0.0);
    }
    (sum, (hit_val * cfh + crit_val * cfc) / sum)
}

/// Weights non-crit and crit ignite `DoT` multipliers (`CalcOffence.lua:5346-5352`).
pub(super) fn weighted_ignite_dot_multi(
    hit_multi: f64,
    crit_multi: f64,
    ignite_hit: f64,
    ignite_crit: f64,
    crit_chance: f64,
    ailment_crit: f64,
) -> f64 {
    if (crit_multi - hit_multi).abs() <= f64::EPSILON {
        return hit_multi;
    }
    let from_hit = ignite_hit / 100.0 * (1.0 - crit_chance);
    let from_crit = ignite_crit / 100.0 * ailment_crit;
    let total = from_hit + from_crit;
    if total <= 0.0 {
        return hit_multi;
    }
    (hit_multi * from_hit + crit_multi * from_crit) / total
}

/// The base duration of an ailment, unless a modifier overrides it.
pub(super) fn duration_base(db: &dyn ModStore, name: &str, base: f64, cfg: &EvalConfig) -> f64 {
    db.override_val(&[name], cfg)
        .and_then(|v| v.as_number())
        .unwrap_or(base)
}

/// Applies a configured stack potential override (`<Ailment>StackPotentialOverride`).
pub(super) fn stacks_with_override(
    db: &dyn ModStore,
    name: &str,
    stacks: f64,
    cfg: &EvalConfig,
) -> f64 {
    // The override divided by the stack maximum is the potential, so it equals the stack count.
    db.override_val(&[name], cfg)
        .and_then(|v| v.as_number())
        .unwrap_or(stacks)
}

pub(super) fn ailment_roll_avg(stacks: f64, max_stacks: f64) -> (f64, f64) {
    let potential = stacks / max_stacks;
    let roll_avg = if potential > 1.0 {
        (stacks - (max_stacks - 1.0) / 2.0) / (stacks + 1.0) * 100.0
    } else {
        50.0
    };
    (potential, roll_avg)
}

fn bleed_side_avg(
    db: &dyn ModStore,
    dot_cfg: &EvalConfig,
    state: &HitState<'_>,
    roll_avg: f64,
    force_non_crit: bool,
) -> f64 {
    let (min, max) = source_range(db, dot_cfg, state, 0, 0);
    let multi = dot_multiplier(db, dot_cfg, "PhysicalDotMultiplier", force_non_crit);
    (min + (max - min) * roll_avg / 100.0) * multi
}

fn calc_bleed(
    env: &Env<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    chances: Chances,
    state: &HitState<'_>,
    AilmentOutput { out, breakdown }: AilmentOutput<'_>,
) -> f64 {
    if (chances.bleed_hit + chances.bleed_crit) <= 0.0
        || db.flag(&["DealNoPhysical", "DealNoDamage"], cfg)
    {
        return 0.0;
    }
    let hit_dot_cfg = dot_cfg_for(cfg, KeywordFlags::BLEED | KeywordFlags::PHYSICAL_DOT, false);
    let crit_dot_cfg = dot_cfg_for(cfg, KeywordFlags::BLEED | KeywordFlags::PHYSICAL_DOT, true);
    let max_stacks = db
        .override_val(&["BleedStacksMax"], cfg)
        .and_then(|v| v.as_number())
        .unwrap_or_else(|| db.sum(ModType::Base, &["BleedStacksMax"], cfg))
        .max(1.0);
    let rate_mod = modifier(db, cfg, &["BleedFaster"]).max(f64::EPSILON);
    let dur_mod = modifier(
        db,
        &crit_dot_cfg,
        &[
            "EnemyBleedDuration",
            "EnemyAilmentDuration",
            "DamagingAilmentDuration",
        ],
    )
    .max(0.0);
    let duration = duration_base(db, "BleedDurationBase", BLEED_DURATION_BASE, &crit_dot_cfg)
        * dur_mod
        / rate_mod
        * timing::debuff_duration_mult(env, cfg);
    out.set("BleedStacksMax", max_stacks);
    out.set("BleedDuration", duration);

    let cc = state.crit_chance / 100.0;
    let bleed_prob = (chances.bleed_hit * (1.0 - cc) + chances.bleed_crit * cc) / 100.0;
    let bleed_stacks = state.hit_chance / 100.0 * bleed_prob * state.active(duration);
    let override_potential = db
        .override_val(&["BleedStackPotentialOverride"], cfg)
        .and_then(|v| v.as_number())
        .map(|v| v / max_stacks);
    let potential = override_potential.unwrap_or(bleed_stacks / max_stacks);
    let roll_avg = if potential > 1.0 {
        (bleed_stacks - (max_stacks - 1.0) / 2.0) / (bleed_stacks + 1.0) * 100.0
    } else {
        50.0
    };
    out.set("BleedStackPotential", potential);
    out.set("BleedRollAverage", roll_avg);
    let never_crit = db.flag(&["AilmentsAreNeverFromCrit"], cfg);

    let hit_avg = bleed_side_avg(db, &hit_dot_cfg, state, roll_avg, true);
    let crit_avg = bleed_side_avg(db, &crit_dot_cfg, state, roll_avg, never_crit);
    let ailment_crit = 100.0 * (1.0 - (1.0 - cc).powf(potential.max(1.0)));
    let (chance_out, base_avg) = weight_ailment(
        ailment_crit,
        chances.bleed_hit,
        chances.bleed_crit,
        hit_avg,
        crit_avg,
    );
    out.set("BleedChance", chance_out);
    let base_dps = base_avg * BLEED_PERCENT_BASE / 100.0 * state.exerted;
    if base_dps <= 0.0 {
        return 0.0;
    }
    let effect_mod = modifier(db, &crit_dot_cfg, &["AilmentEffect"]);
    let eff_mult = dot_effective_mult(env, &crit_dot_cfg, "Physical");
    out.set("BleedStacks", bleed_stacks);
    out.set("BleedEffMult", eff_mult);
    let applied_stacks = bleed_stacks.min(max_stacks);
    if let Some(b) = breakdown {
        b.add_ailment_dps_components(
            (base_dps, effect_mod, rate_mod, eff_mult, applied_stacks),
            DOT_DPS_CAP,
        );
    }
    let dps = (base_dps * effect_mod * rate_mod * applied_stacks * eff_mult).min(DOT_DPS_CAP);
    out.set("BleedDPS", dps);
    out.set("BleedDamage", dps * duration);
    dps
}

/// Whether the player uses the skill and waits for its cooldown (`CalcOffence.lua:2460`).
fn waits_for_cooldown(
    env: &Env<'_>,
    skill: &MainSkill<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
) -> bool {
    let self_cast = !skill.is_ground_skill() && !skill.has_type("Triggered");
    self_cast
        && skill.base_time(env) > 0.0
        && timing::triggers::triggered_speed(db, cfg).is_none()
        && timing::calc_cooldown(skill, db, cfg).is_some()
}

/// Whether the skill displays average hit damage instead of DPS (`CalcOffence.lua:1259,2325`).
pub(super) fn show_average(
    env: &Env<'_>,
    skill: &MainSkill<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
) -> bool {
    if matches!(skill.skill.id.as_str(), "FrozenSweep" | "FrozenSweepAltX") {
        return false;
    }
    let thrown = skill.has_type("Trapped") || skill.has_type("RemoteMined");
    if thrown && !timing::traps::has_cooldown(skill, db, cfg) {
        return false;
    }
    if timing::warcry::exertable(skill) && timing::warcry::max_hit(db) {
        return true;
    }
    if timing::triggers::trigger_rate(db, cfg).is_some() || waits_for_cooldown(env, skill, db, cfg)
    {
        return false;
    }
    skill_data_flag(db, cfg, "showAverage")
}

/// Calculates damaging ailments, Impale, `TotalDot`, `TotalDotDPS`, and `CombinedDPS`.
pub(super) fn calculate(
    env: &Env<'_>,
    skill: &MainSkill<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    emit_poison_parts: bool,
    out: &mut Poe1CalcOutput,
    breakdown: Option<&mut StatBreakdown>,
) -> AilmentSummary {
    let total_dps = out.stat("TotalDPS");
    let hit_chance = out.stat("HitChance");
    let crit_chance = out.stat("CritChance");
    let dps_multiplier = timing::dps_multiplier(skill, db, cfg);
    let speed = timing::hit_rate(out) * dps_multiplier;
    let show_avg = show_average(env, skill, db, cfg);
    let impale_stored = out.stat("impaleStoredHitAvg");

    let table = ConversionTable::build(db, cfg);
    let mut base = [(0.0, 0.0); 5];
    for (idx, slot) in base.iter_mut().enumerate() {
        *slot = base_range(env, skill, db, cfg, idx);
    }
    let state = HitState {
        speed,
        hit_chance,
        crit_chance,
        quantity: quantity_multiplier(db, cfg, out),
        on_death: skill_data_flag(db, cfg, "triggeredOnDeath"),
        dps_multiplier,
        show_average: show_avg,
        exerted: timing::warcry::ailment_multiplier(db, out),
        table: &table,
        base,
    };

    let chances = read_chances(env, skill, db, cfg, crit_chance, out);
    let mut output = AilmentOutput { out, breakdown };
    let bleed_dps = calc_bleed(env, db, cfg, chances, &state, output.for_stat("BleedDPS"));
    let total_poison_dps = calc_poison(
        env,
        db,
        cfg,
        chances,
        &state,
        emit_poison_parts,
        output.for_stat("PoisonDPS"),
    );
    let ignite_dps = calc_ignite(
        env,
        skill.is_attack(),
        db,
        cfg,
        chances,
        &state,
        output.for_stat("IgniteDPS"),
    );
    let out = output.out;
    let impale_dps = calc_impale(
        env,
        db,
        cfg,
        ImpaleInput {
            speed: state.quantity * if show_avg { dps_multiplier } else { speed },
            hit_chance,
            crit_chance,
            stored_hit_avg: impale_stored,
            on_hit: chances.impale_hit,
            on_crit: chances.impale_crit,
        },
        out,
    );
    let total_dot = calc_skill_dot(env, skill, db, cfg, out);
    let cull = finalize_combined_dps(
        db,
        cfg,
        total_dps,
        bleed_dps,
        total_poison_dps,
        ignite_dps,
        impale_dps,
        total_dot,
        speed,
        show_avg,
        out,
    );

    AilmentSummary {
        bleed_dps,
        ignite_dps,
        total_poison_dps,
        impale_dps,
        total_dot,
        dot_can_stack: db.flag(&["DotCanStack"], &EvalConfig::default()),
        cull_multiplier: cull,
    }
}
