//! Generic skill `DoT`, culling, combined DPS, and ailment output aggregation (`CalcOffence.lua`).

use pob_core::BreakdownUnit::PerSecond;
use pob_core::breakdown::StatBreakdown;
use pob_core::mod_db::{EvalConfig, ModFlags, ModStore, ModType, ModValue};
use pob_data_gen::constants::Poe2Constants;

use super::super::breakdown::offence as breakdown;
use super::super::damage::Enemy;
use super::super::output::CalcOutput;
use super::super::setup::Env;
use super::super::skill::{SkillSetup, totems};
use super::HandResult;
use super::ailments::non_damaging::{NonDamagingAilments, eval_shock_and_chill};
use super::ailments::record::AilmentBreakdowns;
use super::ailments::threshold::{IGNITE_THRESHOLD, threshold_ailment_chances};
use super::ailments::{
    AilmentEnv, BLEED_SPEC, DamagingAilmentOut, IGNITE_SPEC, POISON_SPEC, calc_damaging_ailment,
    flat_ailment_chances, mod_mult, resolve_dmg_type,
};
use super::extra::{SkillDot, generic_skill_dot};
use super::skill_cfg::is_weapon_attack;
use super::triggers::SourceHits;

/// Aggregated offence output of one skill (used for both main skill output and `FullDPS`).
#[derive(Debug, Clone, Default)]
pub(super) struct SkillSummary {
    /// Hit DPS (`TotalDPS`).
    pub total_dps: f64,
    /// Bleed DPS (total if stacking, single strongest otherwise).
    pub bleed_dps: f64,
    /// Ignite DPS.
    pub ignite_dps: f64,
    /// Burning ground DPS converted from Ignite.
    pub burning_ground_dps: f64,
    /// Poison DPS (total if stacking).
    pub poison_dps: f64,
    /// Caustic ground DPS converted from Poison.
    pub caustic_ground_dps: f64,
    /// Corrupting Blood DPS of a skill with `dotIsCorruptingBlood`. Full DPS takes the highest.
    pub corrupting_blood_dps: f64,
    /// Generic skill `DoT` DPS (`TotalDot`).
    pub total_dot: f64,
    /// DPS of the Decay that the hits of the skill inflict.
    pub decay_dps: f64,
    /// Whether the skill's own generic `DoT` stacks across casts/attacks.
    pub dot_can_stack: bool,
    /// Culling strike DPS multiplier (`>= 1.0`).
    pub cull_multiplier: f64,
    /// Use and hit rates of the skill.
    pub hits: SourceHits,
}

impl SkillSummary {
    /// Whether the skill has any DPS.
    pub(super) fn deals_damage(&self) -> bool {
        [
            self.total_dps,
            self.bleed_dps,
            self.ignite_dps,
            self.burning_ground_dps,
            self.poison_dps,
            self.caustic_ground_dps,
            self.corrupting_blood_dps,
            self.decay_dps,
            self.total_dot,
        ]
        .iter()
        .any(|dps| *dps > 0.0)
    }
}

/// Inputs from hit passes needed to calculate ailments, `DoTs`, and `CombinedDPS`.
pub(super) struct DotPassInputs<'a> {
    pub env: &'a Env<'a>,
    pub db: &'a dyn ModStore,
    pub cfg: &'a EvalConfig,
    pub setup: &'a SkillSetup,
    pub enemy: &'a Enemy<'a>,
    pub constants: &'a Poe2Constants,
    pub passes: &'a [HandResult],
    pub combines_hits: bool,
    pub show_average: bool,
    pub average_damage: f64,
    pub total_dps: f64,
    pub hits: SourceHits,
    pub cull_mult: f64,
    /// Culling strike threshold in percent (`CullPercent`).
    pub cull_percent: f64,
}

fn emit_damaging_ailment(o: &mut CalcOutput, name: &str, d: &DamagingAilmentOut, is_attack: bool) {
    o.set(&format!("{name}Chance"), d.chance);
    // Upstream writes the chances of an attack in the output of each weapon.
    if !is_attack {
        o.set(&format!("{name}ChanceOnHit"), d.chance_on_hit);
        o.set(&format!("{name}ChanceOnCrit"), d.chance_on_crit);
    }
    o.set(&format!("{name}ChancePerHit"), d.chance_per_hit);
    o.set(&format!("{name}Duration"), d.duration);
    o.set(&format!("{name}StacksMax"), d.stacks_max);
    o.set(&format!("{name}StackPotential"), d.stack_potential);
    o.set(
        &format!("{name}StackPotentialPercent"),
        d.stack_potential * 100.0,
    );
    o.set(&format!("{name}RollAverage"), d.roll_average);
    o.set(&format!("{name}MagnitudeEffect"), d.magnitude_effect);
    if d.base_dps <= 0.0 {
        // The skill inflicts the ailment, but does not hit with damage that it scales with.
        return;
    }
    o.set(&format!("{name}EffMult"), d.eff_mult);
    o.set(&format!("{name}DPS"), d.dps);
    o.set(&format!("{name}Damage"), d.damage);
    o.set(&format!("{name}UnmitigatedDamage"), d.unmitigated_damage);
    if d.can_stack {
        o.set(&format!("Total{name}DPS"), d.dps);
    }
    if d.ground_dps > 0.0 {
        let key = if name == "Ignite" {
            "BurningGroundDPS"
        } else {
            "CausticGroundDPS"
        };
        o.set(key, d.ground_dps);
    }
}

/// Computes culling multiplier from player skill and enemy rarity.
pub(super) fn cull_multiplier(
    env: &Env,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    crit_chance: f64,
    hit_rate: f64,
) -> (f64, f64) {
    let game = &env.game_constants;
    let thresh = if env.enemy_db.get_condition("Unique", cfg) {
        game.culling_strike_unique_threshold
    } else if env.enemy_db.get_condition("RareOrUnique", cfg) {
        game.culling_strike_rare_threshold
    } else {
        game.culling_strike_normal_threshold
    };
    let raw_crit_cull = match db.override_val(&["CriticalCullPercent"], cfg) {
        Some(ModValue::Number(n)) => n,
        _ if db.flag(&["CritCanCull"], cfg) => thresh,
        _ => 0.0,
    };
    let crit_cull = if raw_crit_cull > 0.0 {
        let scaled =
            raw_crit_cull * (1.0 - (1.0 - crit_chance / 100.0).clamp(0.0, 1.0).powf(hit_rate));
        raw_crit_cull.min(scaled)
    } else {
        0.0
    };
    let reg_cull = match db.override_val(&["CullPercent"], cfg) {
        Some(ModValue::Number(n)) => n,
        _ if db.flag(&["CanCull"], cfg) => thresh,
        _ => 0.0,
    };
    let inc = 1.0 + db.sum(ModType::Inc, &["CullPercent"], cfg) / 100.0;
    let pct = crit_cull.max(reg_cull) * inc;
    if pct >= 100.0 || pct <= 0.0 {
        (pct.max(0.0), 1.0)
    } else {
        (pct, 100.0 / (100.0 - pct))
    }
}

#[derive(Default)]
struct CollectedAilments {
    best_bleed: Option<DamagingAilmentOut>,
    best_poison: Option<DamagingAilmentOut>,
    best_ignite: Option<DamagingAilmentOut>,
    sum_bleed_dps: f64,
    sum_poison_dps: f64,
    sum_ignite_dps: f64,
}

fn keep_stronger(slot: &mut Option<DamagingAilmentOut>, candidate: DamagingAilmentOut) {
    if slot.as_ref().is_none_or(|b| candidate.dps > b.dps) {
        *slot = Some(candidate);
    }
}

fn record_ailment_result(
    acc: &mut CollectedAilments,
    name: &str,
    res: DamagingAilmentOut,
    pass_div: f64,
) {
    let add_dps = if res.can_stack {
        res.dps / pass_div
    } else {
        0.0
    };
    let (sum_slot, best_slot) = match name {
        "Bleed" => (&mut acc.sum_bleed_dps, &mut acc.best_bleed),
        "Poison" => (&mut acc.sum_poison_dps, &mut acc.best_poison),
        _ => (&mut acc.sum_ignite_dps, &mut acc.best_ignite),
    };
    *sum_slot += add_dps;
    keep_stronger(best_slot, res);
}

/// The damaging ailments that one pass inflicts.
fn pass_ailments(
    ctx: &AilmentEnv<'_>,
    pass: &HandResult,
) -> Vec<(&'static str, DamagingAilmentOut)> {
    let pcfg = &pass.cfg;
    let (b_hit, b_crit) = flat_ailment_chances(ctx.env, ctx.db, pcfg, "Bleed", ctx.is_hit);
    let (p_hit, p_crit) = flat_ailment_chances(ctx.env, ctx.db, pcfg, "Poison", ctx.is_hit);
    let (ignite_hit, ignite_crit) = threshold_ailment_chances(ctx, pass, &IGNITE_THRESHOLD);
    let mut ailments = Vec::new();
    for (spec, oh, oc) in [
        (&BLEED_SPEC, b_hit, b_crit),
        (&POISON_SPEC, p_hit, p_crit),
        (&IGNITE_SPEC, ignite_hit, ignite_crit),
    ] {
        let Some(dmg_idx) = resolve_dmg_type(ctx.db, pcfg, pass.hits.can_deal, spec) else {
            continue;
        };
        if let Some(res) = calc_damaging_ailment(ctx, pass, spec, dmg_idx, oh, oc) {
            ailments.push((spec.name, res));
        }
    }
    ailments
}

/// Values of the combined DPS outputs.
struct CombinedStats {
    base_dps: f64,
    total_dot_dps: f64,
    combined_avg: f64,
    combined_dps: f64,
    /// `CombinedDPS` before the culling and reservation multipliers.
    plain_dps: f64,
    cull_percent: f64,
    cull_mult: f64,
    reservation_mult: f64,
    show_average: bool,
    is_attack: bool,
}

/// `With<Ailment>DPS`: the base DPS and the DPS of the ailment, when the skill applies it.
fn emit_with_ailment(
    o: &mut CalcOutput,
    name: &str,
    res: Option<&DamagingAilmentOut>,
    stacked: f64,
    stats: &CombinedStats,
) {
    let base = stats.base_dps;
    let value = match res {
        None => base,
        Some(d) if d.can_stack && !stats.show_average => base + stacked,
        Some(d) if stats.show_average => base + d.damage,
        Some(d) => base + d.dps,
    };
    o.set(&format!("With{name}DPS"), value);
}

fn emit_combined_outputs(
    o: &mut CalcOutput,
    acc: &CollectedAilments,
    stacked_dps: [f64; 3],
    stats: &CombinedStats,
) {
    for ((name, res), stacked) in [
        ("Bleed", acc.best_bleed.as_ref()),
        ("Poison", acc.best_poison.as_ref()),
        ("Ignite", acc.best_ignite.as_ref()),
    ]
    .into_iter()
    .zip(stacked_dps)
    {
        emit_with_ailment(o, name, res, stacked, stats);
        if let Some(d) = res {
            emit_damaging_ailment(o, name, d, stats.is_attack);
            if stacked > 0.0 && d.can_stack {
                o.set(&format!("Total{name}DPS"), stacked);
                o.set(&format!("{name}DPS"), stacked);
            }
        }
    }
    o.set("TotalDotDPS", stats.total_dot_dps);
    o.set("CombinedAvg", stats.combined_avg);
    o.set("CombinedDPS", stats.combined_dps);
    o.set("CullPercent", stats.cull_percent);
    o.set("CullMultiplier", stats.cull_mult);
    o.set("CullingDPS", stats.plain_dps * (stats.cull_mult - 1.0));
    o.set(
        "ReservationDPS",
        stats.plain_dps * (stats.reservation_mult - 1.0),
    );
    o.set("ReservationDpsMultiplier", stats.reservation_mult);
}

fn resolve_ailment_dps(best: Option<&DamagingAilmentOut>, sum_dps: f64, dot_cap: f64) -> f64 {
    if sum_dps > 0.0 && best.is_some_and(|d| d.can_stack) {
        sum_dps.min(dot_cap)
    } else {
        best.map_or(0.0, |d| d.dps)
    }
}

fn record_combined_outputs(
    inputs: &DotPassInputs<'_>,
    acc: &CollectedAilments,
    skill_dot: &SkillDot,
    out: Option<&mut CalcOutput>,
    breakdown: Option<&mut StatBreakdown>,
) -> SkillSummary {
    let dot_cap = inputs.env.misc.dot_dps_cap;
    let bleed_dps = resolve_ailment_dps(acc.best_bleed.as_ref(), acc.sum_bleed_dps, dot_cap);
    let poison_dps = resolve_ailment_dps(acc.best_poison.as_ref(), acc.sum_poison_dps, dot_cap);
    let ignite_dps = resolve_ailment_dps(acc.best_ignite.as_ref(), acc.sum_ignite_dps, dot_cap);
    let burning_ground_dps = acc.best_ignite.as_ref().map_or(0.0, |d| d.ground_dps);
    let caustic_ground_dps = acc.best_poison.as_ref().map_or(0.0, |d| d.ground_dps);
    let total_dot_dps = (skill_dot.total
        + skill_dot.corrupting_blood
        + skill_dot.decay
        + bleed_dps
        + poison_dps
        + ignite_dps
        + burning_ground_dps
        + caustic_ground_dps)
        .min(dot_cap);
    let base_dps = if inputs.show_average {
        inputs.average_damage
    } else {
        inputs.total_dps
    };
    let mut combined_avg = base_dps;
    if inputs.show_average {
        for res in [&acc.best_bleed, &acc.best_poison, &acc.best_ignite]
            .into_iter()
            .flatten()
        {
            combined_avg += res.damage;
        }
    }
    let dot_portion = if inputs.show_average {
        0.0
    } else {
        total_dot_dps
    };
    let res_pct = inputs.env.enemy_db.sum(
        ModType::Base,
        &["LifeReservationPercent"],
        &EvalConfig::default(),
    );
    let reservation_mult = if res_pct >= 100.0 {
        1.0
    } else {
        100.0 / (100.0 - res_pct)
    };
    let plain_dps = base_dps + dot_portion;
    let combined_dps = plain_dps * inputs.cull_mult * reservation_mult;

    let summary = SkillSummary {
        total_dps: inputs.total_dps,
        bleed_dps,
        ignite_dps,
        burning_ground_dps,
        poison_dps,
        caustic_ground_dps,
        corrupting_blood_dps: skill_dot.corrupting_blood,
        decay_dps: skill_dot.decay,
        total_dot: skill_dot.total,
        dot_can_stack: skill_dot.can_stack,
        cull_multiplier: inputs.cull_mult,
        hits: inputs.hits,
    };
    if let Some(o) = out {
        let stats = CombinedStats {
            base_dps,
            total_dot_dps,
            combined_avg,
            combined_dps,
            plain_dps,
            cull_percent: inputs.cull_percent,
            cull_mult: inputs.cull_mult,
            reservation_mult,
            show_average: inputs.show_average,
            is_attack: is_weapon_attack(inputs.cfg),
        };
        emit_combined_outputs(o, acc, [bleed_dps, poison_dps, ignite_dps], &stats);
        if let Some(b) = breakdown {
            capture_breakdown(b, inputs, &summary, &stats, acc, dot_cap);
        }
    }

    summary
}

/// Evaluates ailments, generic skill `DoTs`, `TotalDotDPS`, `CombinedAvg`, and `CombinedDPS`.
pub(super) fn calculate_ailments_and_dots(
    inputs: &DotPassInputs<'_>,
    mut out: Option<&mut CalcOutput>,
    breakdown: Option<&mut StatBreakdown>,
) -> SkillSummary {
    let debuff_dur_mult = if inputs.env.mode.effective() {
        1.0 / mod_mult(&inputs.env.enemy_db, inputs.cfg, &["BuffExpireFaster"])
            .max(inputs.env.misc.buff_expiration_slow_cap)
    } else {
        1.0
    };
    let total_dot = generic_skill_dot(inputs, debuff_dur_mult, &mut out);

    let threshold_base = inputs
        .constants
        .monster_tables
        .ailment_threshold
        .at_level(inputs.env.enemy_level);
    let enemy_threshold =
        threshold_base * mod_mult(&inputs.env.enemy_db, inputs.cfg, &["EnemyAilmentThreshold"]);
    if let Some(o) = out.as_deref_mut()
        && enemy_threshold > 0.0
    {
        o.set("EnemyAilmentThreshold", enemy_threshold);
    }

    let ailment_env = AilmentEnv {
        env: inputs.env,
        db: inputs.db,
        enemy: inputs.enemy,
        enemy_threshold,
        debuff_dur_mult,
        is_hit: inputs.cfg.flags.contains(ModFlags::HIT),
        ailment_mode_crit: inputs.env.config.text("ailmentMode") == Some("CRIT"),
        hit_speed: inputs.hits.rate(),
        summoned_totems: totems::active_count(inputs.env, inputs.setup, inputs.db, inputs.cfg),
        skill_data: &inputs.setup.data,
    };
    let mut acc = CollectedAilments::default();
    let mut non_dmg = NonDamagingAilments::default();
    let pass_count = inputs.passes.len();
    let pass_div = if inputs.combines_hits || pass_count <= 1 {
        1.0
    } else {
        f64::from(u8::try_from(pass_count).unwrap_or(2))
    };
    let is_attack = is_weapon_attack(inputs.cfg);
    let shield_attack = inputs.setup.skill_flags.contains("shieldAttack");
    let mut breakdowns = out
        .as_deref_mut()
        .and_then(|o| AilmentBreakdowns::new(&ailment_env, o, (is_attack, shield_attack)));
    for (index, pass) in inputs.passes.iter().enumerate() {
        let pass_and = eval_shock_and_chill(&ailment_env, inputs.setup, pass);
        let ailments = pass_ailments(&ailment_env, pass);
        if let Some(b) = breakdowns.as_mut() {
            b.pass(index, pass, &ailments, &pass_and);
        }
        non_dmg.add(&pass_and);
        for (name, res) in ailments {
            record_ailment_result(&mut acc, name, res, pass_div);
        }
    }
    if let Some(o) = out.as_deref_mut() {
        if let Some(b) = breakdowns {
            b.finish(o);
        }
        non_dmg.emit(o, pass_count);
    }
    record_combined_outputs(inputs, &acc, &total_dot, out, breakdown)
}

fn capture_breakdown(
    b: &mut StatBreakdown,
    inputs: &DotPassInputs<'_>,
    summary: &SkillSummary,
    stats: &CombinedStats,
    ailments: &CollectedAilments,
    cap: f64,
) {
    match b.stat_key.as_str() {
        "CombinedDPS" => breakdown::capture_combined(
            b,
            (
                stats.base_dps,
                if stats.show_average {
                    0.0
                } else {
                    stats.total_dot_dps
                },
                stats.cull_mult,
                stats.reservation_mult,
            ),
            stats.show_average,
        ),
        "TotalDotDPS" => b.add_components(&[
            ("Skill DoT", summary.total_dot, PerSecond),
            ("Corrupting blood", summary.corrupting_blood_dps, PerSecond),
            ("Decay", summary.decay_dps, PerSecond),
            ("Bleed", summary.bleed_dps, PerSecond),
            ("Poison", summary.poison_dps, PerSecond),
            ("Ignite", summary.ignite_dps, PerSecond),
            ("Burning ground", summary.burning_ground_dps, PerSecond),
            ("Caustic ground", summary.caustic_ground_dps, PerSecond),
            ("DoT cap", cap, PerSecond),
        ]),
        "IgniteDPS" | "BleedDPS" | "PoisonDPS" => {
            let (best, stacked) = match b.stat_key.as_str() {
                "IgniteDPS" => (&ailments.best_ignite, ailments.sum_ignite_dps),
                "BleedDPS" => (&ailments.best_bleed, ailments.sum_bleed_dps),
                _ => (&ailments.best_poison, ailments.sum_poison_dps),
            };
            if let Some(best) = best {
                let pass_count = inputs.passes.len();
                let weight = if inputs.combines_hits || pass_count <= 1 {
                    1.0
                } else {
                    0.5
                };
                let other_passes = (best.can_stack && pass_count > 1)
                    .then_some((weight, stacked - best.dps * weight));
                breakdown::capture_ailment(
                    b,
                    inputs.db,
                    &inputs.env.enemy_db,
                    inputs.cfg,
                    best,
                    other_passes,
                    cap,
                );
            }
        }
        _ => {}
    }
}
