//! Damaging ailments (`Bleed`, `Poison`, `Ignite`), `Impale`, `TotalDot`, and `CombinedDPS`
//! (`Modules/CalcOffence.lua`).

use pob_core::mod_db::{EvalConfig, KeywordFlags, ModFlags, ModStore, ModType};

use super::conversion::ConversionTable;
use super::damage::{DamageCalc, TYPE_FLAGS, base_range};
use super::dot::{
    DOT_DPS_CAP, ImpaleInput, calc_ignite, calc_impale, calc_skill_dot, dot_effective_mult,
    dot_multiplier, finalize_combined_dps,
};
use super::skill::MainSkill;
use super::timing;
use crate::calc::modlib::modifier;
use crate::calc::output::Poe1CalcOutput;
use crate::calc::setup::Env;
use crate::calc::weapon::DAMAGE_TYPES;

const BLEED_DURATION_BASE: f64 = 5.0;
const BLEED_PERCENT_BASE: f64 = 70.0;
const POISON_DURATION_BASE: f64 = 2.0;
const POISON_PERCENT_BASE: f64 = 0.3;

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

#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Chances {
    bleed_hit: f64,
    bleed_crit: f64,
    poison_hit: f64,
    poison_crit: f64,
    chaos_poison: f64,
    pub(super) ignite_hit: f64,
    pub(super) ignite_crit: f64,
    impale_hit: f64,
    impale_crit: f64,
}

pub(super) struct HitState<'a> {
    pub(super) speed: f64,
    pub(super) hit_chance: f64,
    pub(super) crit_chance: f64,
    table: &'a ConversionTable,
    base: [(f64, f64); 5],
}

pub(super) fn dot_cfg_for(cfg: &EvalConfig, kw: KeywordFlags, is_crit: bool) -> EvalConfig {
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

fn chance_pair(
    db: &dyn ModStore,
    stat: &str,
    hit_cfg: &EvalConfig,
    crit_cfg: &EvalConfig,
    enabled: bool,
) -> (f64, f64) {
    if !enabled {
        return (0.0, 0.0);
    }
    (
        db.sum(ModType::Base, &[stat], hit_cfg).clamp(0.0, 100.0),
        db.sum(ModType::Base, &[stat], crit_cfg).clamp(0.0, 100.0),
    )
}

fn ignite_chance_pair(
    db: &dyn ModStore,
    cfg: &EvalConfig,
    hit_cfg: &EvalConfig,
    can_hit: bool,
    self_chance: f64,
) -> (f64, f64) {
    if !can_hit || db.flag(&["CannotIgnite"], cfg) {
        return (0.0, 0.0);
    }
    let on_hit =
        (db.sum(ModType::Base, &["EnemyIgniteChance"], hit_cfg) + self_chance).clamp(0.0, 100.0);
    let on_crit = if db.flag(&["CritsDontAlwaysIgnite"], cfg) {
        on_hit
    } else {
        100.0
    };
    (on_hit, on_crit)
}

fn read_chances(
    env: &Env<'_>,
    skill: &MainSkill<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    crit_chance: f64,
    out: &mut Poe1CalcOutput,
) -> Chances {
    let can_hit = cfg.flags.contains(ModFlags::HIT);
    let mut hit_cfg = cfg.clone();
    hit_cfg
        .conditions
        .insert("CriticalStrike".to_owned(), false);
    let mut crit_cfg = cfg.clone();
    crit_cfg
        .conditions
        .insert("CriticalStrike".to_owned(), true);

    let (bleed_hit, mut bleed_crit) = chance_pair(
        db,
        "BleedChance",
        &hit_cfg,
        &crit_cfg,
        skill.is_attack() && !db.flag(&["CannotBleed"], cfg),
    );
    let allow_poison = can_hit && !db.flag(&["CannotPoison"], cfg);
    let (poison_hit, mut poison_crit) =
        chance_pair(db, "PoisonChance", &hit_cfg, &crit_cfg, allow_poison);
    let chaos_poison = if allow_poison {
        db.sum(ModType::Base, &["ChaosPoisonChance"], cfg)
            .clamp(0.0, 100.0)
    } else {
        0.0
    };
    let (ignite_hit, mut ignite_crit) = ignite_chance_pair(
        db,
        cfg,
        &hit_cfg,
        can_hit,
        env.enemy_db
            .sum(ModType::Base, &["SelfIgniteChance"], &EvalConfig::default()),
    );
    if db.flag(&["AilmentsAreNeverFromCrit"], cfg) {
        bleed_crit = bleed_hit;
        poison_crit = poison_hit;
        ignite_crit = ignite_hit;
    }
    let (impale_hit, impale_crit) = chance_pair(db, "ImpaleChance", &hit_cfg, &crit_cfg, can_hit);

    out.set("BleedChanceOnHit", bleed_hit);
    out.set("BleedChanceOnCrit", bleed_crit);
    out.set("PoisonChanceOnHit", poison_hit);
    out.set("PoisonChanceOnCrit", poison_crit);
    out.set("ChaosPoisonChance", chaos_poison);
    out.set("IgniteChanceOnHit", ignite_hit);
    out.set("IgniteChanceOnCrit", ignite_crit);
    let cc = crit_chance / 100.0;
    if skill.is_attack() {
        out.set("BleedChance", bleed_hit * (1.0 - cc) + bleed_crit * cc);
    }
    out.set("ImpaleChance", impale_hit * (1.0 - cc) + impale_crit * cc);
    out.set("ImpaleChanceOnCrit", impale_crit);
    Chances {
        bleed_hit,
        bleed_crit,
        poison_hit,
        poison_crit,
        chaos_poison,
        ignite_hit,
        ignite_crit,
        impale_hit,
        impale_crit,
    }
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
    out: &mut Poe1CalcOutput,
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
        / rate_mod;
    out.set("BleedStacksMax", max_stacks);
    out.set("BleedDuration", duration);

    let cc = state.crit_chance / 100.0;
    let bleed_prob = (chances.bleed_hit * (1.0 - cc) + chances.bleed_crit * cc) / 100.0;
    let stacks = state.hit_chance / 100.0 * bleed_prob * duration * state.speed.max(0.0);
    let stacks = stacks_with_override(db, "BleedStackPotentialOverride", stacks, cfg);
    let (potential, roll_avg) = ailment_roll_avg(stacks, max_stacks);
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
    let base_dps = base_avg * BLEED_PERCENT_BASE / 100.0;
    if base_dps <= 0.0 {
        return 0.0;
    }
    let effect_mod = modifier(db, &crit_dot_cfg, &["AilmentEffect"]);
    let eff_mult = dot_effective_mult(env, &crit_dot_cfg, "Physical");
    out.set("BleedEffMult", eff_mult);
    let dps =
        (base_dps * effect_mod * rate_mod * stacks.min(max_stacks) * eff_mult).min(DOT_DPS_CAP);
    out.set("BleedDPS", dps);
    out.set("BleedDamage", dps * duration);
    dps
}

fn poison_source_sum(
    db: &dyn ModStore,
    dot_cfg: &EvalConfig,
    cfg: &EvalConfig,
    state: &HitState<'_>,
    non_chaos_mult: f64,
) -> (f64, f64) {
    let mut total_min = 0.0;
    let mut total_max = 0.0;
    if !db.flag(&["DealNoChaos", "DealNoDamage"], cfg) {
        let (min, max) = source_range(db, dot_cfg, state, 4, 0);
        total_min += min;
        total_max += max;
    }
    if !db.flag(&["DealNoPhysical", "DealNoDamage"], cfg) {
        let (min, max) = source_range(db, dot_cfg, state, 0, TYPE_FLAGS[4]);
        total_min += min * non_chaos_mult;
        total_max += max * non_chaos_mult;
    }
    for (idx, flag_name) in [
        (1usize, "LightningCanPoison"),
        (2usize, "ColdCanPoison"),
        (3usize, "FireCanPoison"),
    ] {
        if db.flag(&[flag_name, "AllDamageCanPoison"], cfg)
            && !db.flag(
                &[&format!("DealNo{}", DAMAGE_TYPES[idx]), "DealNoDamage"],
                cfg,
            )
        {
            let (min, max) = source_range(db, dot_cfg, state, idx, TYPE_FLAGS[4]);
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
) -> f64 {
    let (min, max) = poison_source_sum(db, dot_cfg, cfg, state, non_chaos_mult);
    f64::midpoint(min, max) * dot_multiplier(db, dot_cfg, "ChaosDotMultiplier", force_non_crit)
}

fn calc_poison(
    env: &Env<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    chances: Chances,
    state: &HitState<'_>,
    out: &mut Poe1CalcOutput,
) -> f64 {
    if (chances.poison_hit + chances.poison_crit + chances.chaos_poison) <= 0.0
        || db.flag(&["DealNoChaos", "DealNoDamage"], cfg)
    {
        return 0.0;
    }
    let hit_dot_cfg = dot_cfg_for(cfg, KeywordFlags::POISON | KeywordFlags::CHAOS_DOT, false);
    let crit_dot_cfg = dot_cfg_for(cfg, KeywordFlags::POISON | KeywordFlags::CHAOS_DOT, true);
    let rate_mod = modifier(db, cfg, &["PoisonFaster"]).max(f64::EPSILON);
    let dur_mod = modifier(
        db,
        &crit_dot_cfg,
        &[
            "EnemyPoisonDuration",
            "EnemyAilmentDuration",
            "DamagingAilmentDuration",
        ],
    )
    .max(0.0);
    let duration = duration_base(
        db,
        "PoisonDurationBase",
        POISON_DURATION_BASE,
        &crit_dot_cfg,
    ) * dur_mod
        / rate_mod;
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
    let additional = if db.flag(&["CannotMultiplePoison"], cfg) {
        1.0
    } else {
        1.0 + (db.sum(ModType::Base, &["AdditionalPoisonChance"], cfg) / 100.0).min(1.0)
            + db.sum(ModType::Base, &["AdditionalPoisonStacks"], cfg)
    };
    let stacks =
        state.hit_chance / 100.0 * poison_prob * additional * duration * state.speed.max(0.0);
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

    let hit_avg = poison_side_avg(db, &hit_dot_cfg, cfg, state, hit_mult, true);
    let crit_avg = poison_side_avg(db, &crit_dot_cfg, cfg, state, crit_mult, never_crit);
    let (chance_out, base_avg) =
        weight_ailment(state.crit_chance, on_hit, on_crit, hit_avg, crit_avg);
    out.set("PoisonChance", chance_out);
    let base_dps = base_avg * POISON_PERCENT_BASE;
    if base_dps <= 0.0 {
        return 0.0;
    }
    let effect_mod = modifier(db, &crit_dot_cfg, &["AilmentEffect"]);
    let eff_mult = dot_effective_mult(env, &crit_dot_cfg, "Chaos");
    out.set("PoisonEffMult", eff_mult);
    let single_dps = (base_dps * effect_mod * rate_mod * eff_mult).min(DOT_DPS_CAP);
    let total_dps = (single_dps * stacks).min(DOT_DPS_CAP);
    out.set("PoisonDPS", single_dps);
    out.set("PoisonDamage", single_dps * duration);
    out.set("PoisonStacks", stacks);
    out.set("TotalPoisonDPS", total_dps);
    total_dps
}

/// Calculates damaging ailments, Impale, `TotalDot`, `TotalDotDPS`, and `CombinedDPS`.
pub(super) fn calculate(
    env: &Env<'_>,
    skill: &MainSkill<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    out: &mut Poe1CalcOutput,
) -> AilmentSummary {
    let total_dps = out.stat("TotalDPS");
    let hit_chance = out.stat("HitChance");
    let crit_chance = out.stat("CritChance");
    let speed = timing::hit_rate(out);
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
        table: &table,
        base,
    };

    let chances = read_chances(env, skill, db, cfg, crit_chance, out);
    let bleed_dps = calc_bleed(env, db, cfg, chances, &state, out);
    let total_poison_dps = calc_poison(env, db, cfg, chances, &state, out);
    let ignite_dps = calc_ignite(env, skill.is_attack(), db, cfg, chances, &state, out);
    let impale_dps = calc_impale(
        env,
        db,
        cfg,
        ImpaleInput {
            speed,
            hit_chance,
            crit_chance,
            stored_hit_avg: impale_stored,
            on_hit: chances.impale_hit,
            on_crit: chances.impale_crit,
        },
        out,
    );
    let total_dot = calc_skill_dot(env, skill, db, cfg);
    let cull = finalize_combined_dps(
        db,
        cfg,
        total_dps,
        bleed_dps,
        total_poison_dps,
        ignite_dps,
        impale_dps,
        total_dot,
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
