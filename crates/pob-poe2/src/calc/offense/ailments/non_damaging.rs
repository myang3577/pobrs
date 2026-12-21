//! Non-damaging ailments (Shock and Chill) (`CalcOffence.lua` upstream).

use pob_core::mod_db::{EvalConfig, ModStore, ModType};

use super::threshold::{SHOCK_THRESHOLD, threshold_ailment_chances};
use super::{AilmentEnv, ailment_source_damage, can_do_ailment, mod_mult};
use crate::calc::offense::HandResult;
use crate::calc::offense::skill_cfg::allows_ailment;
use crate::calc::output::CalcOutput;
use crate::calc::skill::SkillSetup;

#[derive(Debug, Default)]
pub(in crate::calc::offense) struct NonDamagingAilments {
    /// Sum of the chances of the passes that can shock on hit or on crit; upstream sets
    /// `ShockChance` only for them.
    shock_chance: Option<f64>,
    shock_dur_sum: f64,
    shock_eff_sum: f64,
    /// Whether the hits deal damage that Shock scales with.
    shock_active: bool,
    chill_dur_sum: f64,
    chill_dur_active: bool,
    chill_eff_sum: f64,
    chill_eff_active: bool,
    /// Sum of the chances of the passes that can chill on hit or on crit.
    chill_chance: Option<f64>,
    /// The values of Shock and of Chill of the pass that the breakdowns show.
    pub shock: Option<NonDamagingParts>,
    pub chill: Option<NonDamagingParts>,
    /// Increased and more effect of the Chill of a skill that chills without hits, and the
    /// most effect of Chill.
    pub chill_area: Option<((f64, f64), f64)>,
}

/// The values of a non-damaging ailment of one pass that its breakdowns show.
#[derive(Debug, Clone, Copy, Default)]
pub(in crate::calc) struct NonDamagingParts {
    /// Chance on a hit and on a critical hit.
    pub chances: (f64, f64),
    /// Average source damage of a hit and of a critical hit, after the enemy mitigation.
    pub source: (f64, f64),
    /// More multiplier of `<Ailment>AsThoughDealing`.
    pub source_mult: f64,
    /// Effect modifier.
    pub effect_mod: f64,
    /// Increased and more duration, and the duration.
    pub duration: (f64, f64, f64),
}

impl NonDamagingAilments {
    pub(in crate::calc::offense) fn add(&mut self, other: &Self) {
        add_chance(&mut self.shock_chance, other.shock_chance);
        self.shock_dur_sum += other.shock_dur_sum;
        self.shock_eff_sum += other.shock_eff_sum;
        self.shock_active |= other.shock_active;
        self.chill_dur_sum += other.chill_dur_sum;
        self.chill_dur_active |= other.chill_dur_active;
        add_chance(&mut self.chill_chance, other.chill_chance);
        self.chill_eff_sum += other.chill_eff_sum;
        self.chill_eff_active |= other.chill_eff_active;
    }

    /// Writes Shock and Chill of the skill. An attack combines them from its weapons, but not the
    /// chill chance (`CalcOffence.lua:6466-6473`).
    pub(in crate::calc::offense) fn emit(
        mut self,
        out: &mut CalcOutput,
        pass_count: usize,
        is_attack: bool,
    ) {
        if is_attack {
            self.chill_chance = None;
        }
        let div = f64::from(u8::try_from(pass_count.max(1)).unwrap_or(2));
        self.emit_table(out, "", div);
    }

    /// Writes Shock and Chill in the output table `prefix`, with the sums of the passes divided
    /// by `div`.
    pub(in crate::calc::offense) fn emit_table(
        &self,
        out: &mut CalcOutput,
        prefix: &str,
        div: f64,
    ) {
        let mut set = |name: &str, value: f64| out.set(&format!("{prefix}{name}"), value);
        if let Some(chance) = self.shock_chance {
            set("ShockChance", chance / div);
        }
        if self.shock_active {
            set("ShockDuration", self.shock_dur_sum / div);
            set("ShockEffectMod", self.shock_eff_sum / div);
        }
        if let Some(chance) = self.chill_chance {
            set("ChillChance", chance / div);
        }
        if self.chill_dur_active {
            set("ChillDuration", self.chill_dur_sum / div);
        }
        if self.chill_eff_active {
            set("ChillEffectMod", self.chill_eff_sum / div);
        }
    }
}

fn add_chance(sum: &mut Option<f64>, chance: Option<f64>) {
    if let Some(chance) = chance {
        *sum = Some(sum.unwrap_or(0.0) + chance);
    }
}

/// The pass configuration as upstream leaves it for the non-damaging ailments. Upstream's flat
/// ailment chance loop shares the skill condition table and leaves `CriticalStrike` set when the
/// skill hits and can bleed or poison; otherwise the last damage pass (non-critical) remains.
fn crit_ailment_cfg(ctx: &AilmentEnv<'_>, cfg: &EvalConfig) -> EvalConfig {
    let can = |ailment| {
        allows_ailment(ctx.setup, cfg, ailment) && !ctx.db.flag(&[&format!("Cannot{ailment}")], cfg)
    };
    let flat_ailment_possible = ctx.is_hit && (can("Bleed") || can("Poison"));
    let mut cfg = cfg.clone();
    cfg.conditions
        .insert("CriticalStrike".to_owned(), flat_ailment_possible);
    cfg
}

/// Increased and more duration of a non-damaging ailment, and its duration.
fn non_damaging_duration(
    ctx: &AilmentEnv<'_>,
    cfg: &EvalConfig,
    ailment: &str,
    base_dur: f64,
) -> (f64, f64, f64) {
    let e_cfg = EvalConfig::default();
    let cfg = &crit_ailment_cfg(ctx, cfg);
    let p_names = [
        format!("Enemy{ailment}Duration"),
        "EnemyElementalAilmentDuration".to_owned(),
        "EnemyAilmentDuration".to_owned(),
    ];
    let e_names = [
        format!("Self{ailment}Duration"),
        "SelfElementalAilmentDuration".to_owned(),
        "SelfAilmentDuration".to_owned(),
    ];
    let p_refs: Vec<&str> = p_names.iter().map(String::as_str).collect();
    let e_refs: Vec<&str> = e_names.iter().map(String::as_str).collect();
    let inc_dur = ctx.db.sum(ModType::Inc, &p_refs, cfg)
        + ctx.env.enemy_db.sum(ModType::Inc, &e_refs, &e_cfg);
    let more_dur = ctx.db.more(&p_refs, cfg) * ctx.env.enemy_db.more(&e_refs, &e_cfg);
    let duration = (base_dur * (1.0 + inc_dur / 100.0) * more_dur * ctx.debuff_dur_mult).max(0.0);
    (inc_dur, more_dur, duration)
}

fn non_damaging_effect_mod(ctx: &AilmentEnv<'_>, cfg: &EvalConfig, ailment: &str) -> f64 {
    let cfg = &crit_ailment_cfg(ctx, cfg);
    let p_name = format!("Enemy{ailment}Magnitude");
    let e_name = format!("Self{ailment}Magnitude");
    mod_mult(ctx.db, cfg, &[&p_name, "AilmentMagnitude"])
        * mod_mult(&ctx.env.enemy_db, cfg, &[&e_name, "AilmentMagnitude"])
}

/// Average damage of a hit and of a critical hit of the types that inflict `ailment`
/// (`calcAverageUnmitigatedSourceDamage`, which uses the damage after the enemy mitigation).
fn average_source_damage(
    ctx: &AilmentEnv<'_>,
    pass: &HandResult,
    ailment: &str,
    scales_from: [bool; 5],
) -> (f64, f64) {
    let cfg = &pass.cfg;
    let can_crit = !ctx.db.flag(&["AilmentsAreNeverFromCrit"], cfg);
    (0..5)
        .filter(|&idx| can_do_ailment(ctx.db, cfg, pass.hits.can_deal, ailment, idx, scales_from))
        .fold((0.0, 0.0), |(hit, crit), idx| {
            let crit_damage = if can_crit {
                pass.hits.mitigated_crit(idx).average
            } else {
                0.0
            };
            (
                hit + pass.hits.mitigated_hit(idx).average,
                crit + crit_damage,
            )
        })
}

fn eval_shock_pass(ctx: &AilmentEnv<'_>, pass: &HandResult, res: &mut NonDamagingAilments) {
    let cfg = &pass.cfg;
    let (s_hit_raw, s_crit) = threshold_ailment_chances(ctx, pass, &SHOCK_THRESHOLD);
    let s_hit = if ctx.ailment_mode_crit {
        0.0
    } else {
        s_hit_raw
    };
    if (s_hit + s_crit) <= 0.0 {
        return;
    }
    let (hm, hx, cm, cx) = ailment_source_damage(
        ctx.db,
        cfg,
        &pass.hits,
        "Shock",
        SHOCK_THRESHOLD.scales_from,
    );
    let crit_frac = pass.crit_chance / 100.0;
    let ch_hit = s_hit * (1.0 - crit_frac);
    let ch_crit = s_crit * crit_frac;
    let chance = ch_hit + ch_crit;
    let source_mult = ctx.db.more(&["ShockAsThoughDealing"], cfg);
    let src = (f64::midpoint(hm, hx) * ch_hit + f64::midpoint(cm, cx) * ch_crit) * source_mult;
    let duration = non_damaging_duration(
        ctx,
        cfg,
        "Shock",
        ctx.env.game_constants.base_shock_duration,
    );
    let eff_mod = non_damaging_effect_mod(ctx, cfg, "Shock");
    res.shock = Some(NonDamagingParts {
        chances: (s_hit, s_crit),
        source: average_source_damage(ctx, pass, "Shock", SHOCK_THRESHOLD.scales_from),
        source_mult,
        effect_mod: eff_mod,
        duration,
    });
    // `calcAilmentDamage` sets the chance before it checks the damage (`CalcOffence.lua:5463`).
    add_chance(&mut res.shock_chance, Some(chance));
    if src <= 0.0 {
        return;
    }
    let dur = duration.2;
    res.shock_active = true;
    res.shock_dur_sum += dur;
    res.shock_eff_sum += eff_mod;
}

fn eval_chill_pass(
    ctx: &AilmentEnv<'_>,
    setup: &SkillSetup,
    pass: &HandResult,
    res: &mut NonDamagingAilments,
) {
    let cfg = &pass.cfg;
    if setup.types.contains("ChillingArea") || setup.types.contains("NonHitChill") {
        let crit_cfg = crit_ailment_cfg(ctx, cfg);
        let inc_chill = ctx.db.sum(
            ModType::Inc,
            &["EnemyChillMagnitude", "AilmentMagnitude"],
            &crit_cfg,
        );
        let more_chill = ctx.db.more(&["EnemyChillMagnitude"], &crit_cfg);
        let cap = super::number_override(ctx.db, "ChillMax", &EvalConfig::default())
            .unwrap_or(ctx.env.game_constants.chill_max_effect);
        res.chill_area = Some(((inc_chill, more_chill), cap));
        res.chill_eff_active = true;
        res.chill_eff_sum += (1.0 + inc_chill / 100.0) * more_chill;
    }
    if !ctx.is_hit || ctx.db.flag(&["CannotChill"], cfg) || ctx.enemy_threshold <= 0.0 {
        return;
    }
    let scales = [false, false, true, false, false];
    if !allows_ailment(setup, cfg, "Chill") {
        return;
    }
    let chill_mult = ctx.env.game_constants.chill_effect_multiplier;
    let min_thresh = ctx.enemy_threshold / chill_mult;
    let hit_damage: f64 = (0..5)
        .filter(|&idx| can_do_ailment(ctx.db, cfg, pass.hits.can_deal, "Chill", idx, scales))
        .map(|idx| pass.hits.mitigated_hit(idx).average)
        .sum();
    if hit_damage <= min_thresh {
        return;
    }
    let hit_chance_val = if ctx.ailment_mode_crit { 0.0 } else { 100.0 };
    let crit_chance_val = 100.0;
    let (hm, hx, cm, cx) = ailment_source_damage(ctx.db, cfg, &pass.hits, "Chill", scales);
    let crit_frac = pass.crit_chance / 100.0;
    let weighted_hit = hit_chance_val * (1.0 - crit_frac);
    let weighted_crit = crit_chance_val * crit_frac;
    let source_mult = ctx.db.more(&["ChillAsThoughDealing"], cfg);
    let src = (f64::midpoint(hm, hx) * weighted_hit + f64::midpoint(cm, cx) * weighted_crit)
        * source_mult;
    let duration = non_damaging_duration(
        ctx,
        cfg,
        "Chill",
        ctx.env.game_constants.base_chill_duration,
    );
    let eff_mod = non_damaging_effect_mod(ctx, cfg, "Chill");
    res.chill = Some(NonDamagingParts {
        chances: (hit_chance_val, crit_chance_val),
        source: average_source_damage(ctx, pass, "Chill", scales),
        source_mult,
        effect_mod: eff_mod,
        duration,
    });
    // `ChillChanceOnHit` and `ChillChanceOnCrit` are both 100 once the hit exceeds the threshold,
    // and upstream sets the chance before it checks the damage (`CalcOffence.lua:5463`).
    add_chance(&mut res.chill_chance, Some(100.0));
    if src <= 0.0 {
        return;
    }
    let dur = duration.2;
    res.chill_dur_active = true;
    res.chill_dur_sum += dur;
    res.chill_eff_active = true;
    res.chill_eff_sum += eff_mod;
}

pub(in crate::calc::offense) fn eval_shock_and_chill(
    ctx: &AilmentEnv<'_>,
    setup: &SkillSetup,
    pass: &HandResult,
) -> NonDamagingAilments {
    let mut res = NonDamagingAilments::default();
    eval_shock_pass(ctx, pass, &mut res);
    eval_chill_pass(ctx, setup, pass, &mut res);
    res
}
