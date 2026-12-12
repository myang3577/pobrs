//! Non-damaging ailments (Shock and Chill) (`CalcOffence.lua` upstream).

use pob_core::mod_db::{EvalConfig, ModStore, ModType};

use super::threshold::{SHOCK_THRESHOLD, threshold_ailment_chances};
use super::{AilmentEnv, ailment_source_damage, can_do_ailment, mod_mult};
use crate::calc::offence::HandResult;
use crate::calc::output::CalcOutput;
use crate::calc::skill::SkillSetup;

#[derive(Debug, Default)]
pub(in crate::calc::offence) struct NonDamagingAilments {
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
}

impl NonDamagingAilments {
    pub(in crate::calc::offence) fn add(&mut self, other: &Self) {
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

    pub(in crate::calc::offence) fn emit(self, out: &mut CalcOutput, pass_count: usize) {
        let div = f64::from(u8::try_from(pass_count.max(1)).unwrap_or(2));
        if let Some(chance) = self.shock_chance {
            out.set("ShockChance", chance / div);
        }
        if self.shock_active {
            out.set("ShockDuration", self.shock_dur_sum / div);
            out.set("ShockEffectMod", self.shock_eff_sum / div);
        }
        if let Some(chance) = self.chill_chance {
            out.set("ChillChance", chance / div);
        }
        if self.chill_dur_active {
            out.set("ChillDuration", self.chill_dur_sum / div);
        }
        if self.chill_eff_active {
            out.set("ChillEffectMod", self.chill_eff_sum / div);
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
    let flat_ailment_possible =
        ctx.is_hit && !(ctx.db.flag(&["CannotBleed"], cfg) && ctx.db.flag(&["CannotPoison"], cfg));
    let mut cfg = cfg.clone();
    cfg.conditions
        .insert("CriticalStrike".to_owned(), flat_ailment_possible);
    cfg
}

fn non_damaging_duration(
    ctx: &AilmentEnv<'_>,
    cfg: &EvalConfig,
    ailment: &str,
    base_dur: f64,
) -> f64 {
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
    (base_dur * (1.0 + inc_dur / 100.0) * more_dur * ctx.debuff_dur_mult).max(0.0)
}

fn non_damaging_effect_mod(ctx: &AilmentEnv<'_>, cfg: &EvalConfig, ailment: &str) -> f64 {
    let cfg = &crit_ailment_cfg(ctx, cfg);
    let p_name = format!("Enemy{ailment}Magnitude");
    let e_name = format!("Self{ailment}Magnitude");
    mod_mult(ctx.db, cfg, &[&p_name, "AilmentMagnitude"])
        * mod_mult(&ctx.env.enemy_db, cfg, &[&e_name, "AilmentMagnitude"])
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
    let src = (f64::midpoint(hm, hx) * ch_hit + f64::midpoint(cm, cx) * ch_crit)
        * ctx.db.more(&["ShockAsThoughDealing"], cfg);
    // `calcAilmentDamage` sets the chance before it checks the damage (`CalcOffence.lua:5463`).
    add_chance(&mut res.shock_chance, Some(chance));
    if src <= 0.0 {
        return;
    }
    let dur = non_damaging_duration(
        ctx,
        cfg,
        "Shock",
        ctx.env.game_constants.base_shock_duration,
    );
    let eff_mod = non_damaging_effect_mod(ctx, cfg, "Shock");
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
        res.chill_eff_active = true;
        res.chill_eff_sum += (1.0 + inc_chill / 100.0) * more_chill;
    }
    if !ctx.is_hit || ctx.db.flag(&["CannotChill"], cfg) || ctx.enemy_threshold <= 0.0 {
        return;
    }
    let scales = [false, false, true, false, false];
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
    let src = (f64::midpoint(hm, hx) * weighted_hit + f64::midpoint(cm, cx) * weighted_crit)
        * ctx.db.more(&["ChillAsThoughDealing"], cfg);
    // `ChillChanceOnHit` and `ChillChanceOnCrit` are both 100 once the hit exceeds the threshold,
    // and upstream sets the chance before it checks the damage (`CalcOffence.lua:5463`).
    add_chance(&mut res.chill_chance, Some(100.0));
    if src <= 0.0 {
        return;
    }
    let dur = non_damaging_duration(
        ctx,
        cfg,
        "Chill",
        ctx.env.game_constants.base_chill_duration,
    );
    let eff_mod = non_damaging_effect_mod(ctx, cfg, "Chill");
    res.chill_dur_active = true;
    res.chill_dur_sum += dur;
    res.chill_eff_active = true;
    res.chill_eff_sum += eff_mod;
}

pub(in crate::calc::offence) fn eval_shock_and_chill(
    ctx: &AilmentEnv<'_>,
    setup: &SkillSetup,
    pass: &HandResult,
) -> NonDamagingAilments {
    let mut res = NonDamagingAilments::default();
    eval_shock_pass(ctx, pass, &mut res);
    eval_chill_pass(ctx, setup, pass, &mut res);
    res
}
