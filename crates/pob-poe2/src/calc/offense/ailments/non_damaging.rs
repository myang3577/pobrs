//! Non-damaging ailments (Shock and Chill) (`CalcOffence.lua` upstream).

use pob_core::mod_db::{EvalConfig, ModStore, ModType};

use super::threshold::{SHOCK_THRESHOLD, threshold_ailment_chances};
use super::{AilmentEnv, ailment_crit_chance, ailment_source_damage, can_do_ailment, mod_mult};
use crate::calc::damage::crit_cfg;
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
    /// Chance that a hit inflicts the ailment as a critical hit.
    pub crit_chance: f64,
    /// Magnitude modifiers of the ailments from hits and from critical hits.
    pub magnitudes: (f64, f64),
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

/// Increased and more duration of a non-damaging ailment, and its duration.
fn non_damaging_duration(
    ctx: &AilmentEnv<'_>,
    cfg: &EvalConfig,
    ailment: &str,
    base_dur: f64,
) -> (f64, f64, f64) {
    let e_cfg = EvalConfig::default();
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

/// The chances that a hit inflicts a non-damaging ailment.
#[derive(Debug, Clone, Copy)]
struct InflictChance {
    /// Chance of a hit that is not critical, times the share of these hits.
    from_hit: f64,
    /// Chance of a critical hit, times the share of these hits.
    from_crit: f64,
    /// Share of the critical hits, in percent.
    crit_chance: f64,
}

impl InflictChance {
    fn new(ctx: &AilmentEnv<'_>, pass: &HandResult, (on_hit, on_crit): (f64, f64)) -> Self {
        let crit_chance = ailment_crit_chance(ctx.db, &pass.cfg, pass.crit_chance);
        Self {
            from_hit: on_hit * (1.0 - crit_chance / 100.0),
            from_crit: on_crit * crit_chance / 100.0,
            crit_chance,
        }
    }

    fn total(self) -> f64 {
        self.from_hit + self.from_crit
    }

    /// Average of a value of the ailments that hits and critical hits inflict.
    fn average(self, (hit, crit): (f64, f64)) -> f64 {
        if self.total() > 0.0 {
            (hit * self.from_hit + crit * self.from_crit) / self.total()
        } else {
            0.0
        }
    }
}

/// Magnitude modifiers of the ailments from hits and from critical hits, and the effect modifier
/// with the average of them.
fn non_damaging_effect_mod(
    ctx: &AilmentEnv<'_>,
    cfg: &EvalConfig,
    ailment: &str,
    chance: InflictChance,
) -> ((f64, f64), f64) {
    let player = format!("Enemy{ailment}Magnitude");
    let enemy = format!("Self{ailment}Magnitude");
    let magnitude = |crit| mod_mult(ctx.db, &crit_cfg(cfg, crit), &[&player, "AilmentMagnitude"]);
    let magnitudes = (magnitude(false), magnitude(true));
    let enemy = mod_mult(&ctx.env.enemy_db, cfg, &[&enemy, "AilmentMagnitude"]);
    (magnitudes, chance.average(magnitudes) * enemy)
}

/// A non-damaging ailment that the hits of a pass can inflict.
struct Inflicted {
    parts: NonDamagingParts,
    /// Chance of a hit to inflict the ailment.
    chance: f64,
    /// Average damage of the hits that inflict it.
    damage: f64,
}

impl Inflicted {
    fn new(
        ctx: &AilmentEnv<'_>,
        pass: &HandResult,
        (ailment, scales): (&str, [bool; 5]),
        chances: (f64, f64),
        base_duration: f64,
    ) -> Self {
        let cfg = &pass.cfg;
        let (hm, hx, cm, cx) = ailment_source_damage(ctx.db, cfg, &pass.hits, ailment, scales);
        let chance = InflictChance::new(ctx, pass, chances);
        let as_though = format!("{ailment}AsThoughDealing");
        let source_mult = ctx.db.more(&[&as_though], cfg);
        let source = (f64::midpoint(hm, hx), f64::midpoint(cm, cx));
        let (magnitudes, effect_mod) = non_damaging_effect_mod(ctx, cfg, ailment, chance);
        Self {
            parts: NonDamagingParts {
                chances,
                source: average_source_damage(ctx, pass, ailment, scales),
                source_mult,
                crit_chance: chance.crit_chance,
                magnitudes,
                effect_mod,
                duration: non_damaging_duration(ctx, cfg, ailment, base_duration),
            },
            chance: chance.total(),
            damage: chance.average(source) * source_mult,
        }
    }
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
    let (s_hit_raw, s_crit) = threshold_ailment_chances(ctx, pass, &SHOCK_THRESHOLD);
    let s_hit = if ctx.ailment_mode_crit {
        0.0
    } else {
        s_hit_raw
    };
    if (s_hit + s_crit) <= 0.0 {
        return;
    }
    let inflicted = Inflicted::new(
        ctx,
        pass,
        ("Shock", SHOCK_THRESHOLD.scales_from),
        (s_hit, s_crit),
        ctx.env.game_constants.base_shock_duration,
    );
    // `calcAilmentDamage` sets the chance before it checks the damage (`CalcOffence.lua:5463`).
    add_chance(&mut res.shock_chance, Some(inflicted.chance));
    if inflicted.damage > 0.0 {
        res.shock_active = true;
        res.shock_dur_sum += inflicted.parts.duration.2;
        res.shock_eff_sum += inflicted.parts.effect_mod;
    }
    res.shock = Some(inflicted.parts);
}

fn eval_chill_pass(
    ctx: &AilmentEnv<'_>,
    setup: &SkillSetup,
    pass: &HandResult,
    res: &mut NonDamagingAilments,
) {
    let cfg = &pass.cfg;
    if setup.types.contains("ChillingArea") || setup.types.contains("NonHitChill") {
        let inc_chill = ctx.db.sum(
            ModType::Inc,
            &["EnemyChillMagnitude", "AilmentMagnitude"],
            cfg,
        );
        let more_chill = ctx.db.more(&["EnemyChillMagnitude"], cfg);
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
    let inflicted = Inflicted::new(
        ctx,
        pass,
        ("Chill", scales),
        (hit_chance_val, 100.0),
        ctx.env.game_constants.base_chill_duration,
    );
    // `ChillChanceOnHit` and `ChillChanceOnCrit` are both 100 once the hit exceeds the threshold,
    // and upstream sets the chance before it checks the damage (`CalcOffence.lua:5463`).
    add_chance(&mut res.chill_chance, Some(100.0));
    if inflicted.damage > 0.0 {
        res.chill_dur_active = true;
        res.chill_dur_sum += inflicted.parts.duration.2;
        res.chill_eff_active = true;
        res.chill_eff_sum += inflicted.parts.effect_mod;
    }
    res.chill = Some(inflicted.parts);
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
