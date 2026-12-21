//! Generic skill `DoT`, culling, combined DPS, and ailment output aggregation (`CalcOffence.lua`).

mod ailment_passes;
pub(in crate::calc) mod decay;

use pob_core::BreakdownUnit::PerSecond;
use pob_core::breakdown::StatBreakdown;
use pob_core::mod_db::{EvalConfig, ModFlags, ModStore, ModType};
use pob_data_gen::constants::Poe2Constants;

use super::HandResult;
use super::ailments::non_damaging::{NonDamagingAilments, eval_shock_and_chill};
use super::ailments::record::AilmentBreakdowns;
use super::ailments::{AilmentEnv, DamagingAilmentOut, PoisonKind, mod_mult, poison_kind};
use super::extra::{SkillDot, generic_skill_dot};
use super::hit::hands::output_prefixes;
use super::skill_cfg::is_weapon_attack;
use super::triggers::SourceHits;
use crate::calc::breakdown::offense as breakdown;
use crate::calc::damage::Enemy;
use crate::calc::output::CalcOutput;
use crate::calc::setup::Env;
use crate::calc::skill::{SkillSetup, totems};
use ailment_passes::{CollectedAilments, pass_ailments, record_ailment_result};

/// Aggregated offense output of one skill (used for both main skill output and `FullDPS`).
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
    pub poison_kind: PoisonKind,
    /// Caustic ground DPS converted from Poison.
    pub caustic_ground_dps: f64,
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
    /// The Saviour triggers the skill (`CalcPerform.lua:1493-1497`).
    pub triggered_by_savior: bool,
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
    o.set_unbounded(&format!("{name}StacksMax"), d.stacks_max);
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

fn record_poison_metadata(o: &mut CalcOutput, acc: &CollectedAilments, kind: PoisonKind) {
    let Some(poison) = &acc.best_poison else {
        return;
    };
    let [main, off] = acc.unmitigated_poison;
    let Some(value) = (match (main, off) {
        (Some(main), Some(off)) => {
            let weight = (poison.parts.stacks / poison.stacks_max).min(1.0);
            Some(main.max(off) * weight + main.min(off) * (1.0 - weight))
        }
        (main, off) => main.or(off),
    }) else {
        return;
    };
    o.set("PoisonDPSUnmitigated", value);
    match kind {
        PoisonKind::Regular => (),
        PoisonKind::GasCloud => o.set_flag("GasCloudPoison", true),
        PoisonKind::Necrotic => o.set_flag("NecroticPoison", true),
    }
}

fn combined_average(base_dps: f64, show_average: bool, acc: &CollectedAilments) -> f64 {
    if !show_average {
        return base_dps;
    }
    let ailments: f64 = [&acc.best_bleed, &acc.best_poison, &acc.best_ignite]
        .into_iter()
        .flatten()
        .map(|res| res.damage)
        .sum();
    base_dps + ailments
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
    let combined_avg = combined_average(base_dps, inputs.show_average, acc);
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
        poison_kind: poison_kind(inputs.setup, "Poison"),
        decay_dps: skill_dot.decay,
        total_dot: skill_dot.total,
        dot_can_stack: skill_dot.can_stack,
        cull_multiplier: inputs.cull_mult,
        hits: inputs.hits,
        triggered_by_savior: false,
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
        record_poison_metadata(o, acc, summary.poison_kind);
        if let Some(explosion) = inputs.setup.monster_explosion {
            let share = stats.combined_avg / explosion.monster_life * 100.0;
            o.set("CombinedAvgToMonsterLife", share);
        }
        if let Some(b) = breakdown {
            capture_breakdown(b, inputs, &summary, &stats, acc, dot_cap);
        }
    }

    summary
}

fn collect_pass_ailments(
    acc: &mut CollectedAilments,
    index: usize,
    ailments: Vec<(&'static str, DamagingAilmentOut)>,
    pass_div: f64,
) {
    for (name, res) in ailments {
        if name == "Poison" && res.base_dps > 0.0 {
            acc.unmitigated_poison[index] = Some(res.unmitigated_dps);
        }
        record_ailment_result(acc, name, res, pass_div);
    }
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
        setup: inputs.setup,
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
    let prefixes = output_prefixes(is_attack, shield_attack);
    for (index, (prefix, pass)) in prefixes.into_iter().zip(inputs.passes).enumerate() {
        let pass_and = eval_shock_and_chill(&ailment_env, inputs.setup, pass);
        // An attack writes Shock and Chill of each weapon in the table of the weapon.
        let hand_output = out.as_deref_mut().filter(|_| is_attack).map(|out| {
            pass_and.emit_table(out, prefix, 1.0);
            (out, prefix)
        });
        let ailments = pass_ailments(&ailment_env, pass, hand_output);
        if let Some(b) = breakdowns.as_mut() {
            b.pass(index, pass, &ailments, &pass_and);
        }
        non_dmg.add(&pass_and);
        collect_pass_ailments(&mut acc, index, ailments, pass_div);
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
