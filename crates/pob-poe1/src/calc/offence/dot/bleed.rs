//! Bleeding damage, duration, and stacks.

use pob_core::mod_db::{EvalConfig, KeywordFlags, ModStore, ModType};

use super::super::ailments::{
    self, HitState, dot_cfg_for, source_range, weight_ailment, weighted_dot_multi,
};
use super::super::hit::misc::Chances;
use super::super::timing;
use super::{DOT_DPS_CAP, dot_effective_mult, dot_multiplier};
use crate::calc::breakdown::offence::AilmentOutput;
use crate::calc::modlib::{modifier, skill_data_flag, skill_data_num};
use crate::calc::setup::Env;

const BLEED_DURATION_BASE: f64 = 5.0;
const BLEED_PERCENT_BASE: f64 = 70.0;

/// Source damage of the bleeding of a hit.
struct BleedSource {
    min: f64,
    max: f64,
    multi: f64,
}

impl BleedSource {
    fn new(
        db: &dyn ModStore,
        dot_cfg: &EvalConfig,
        state: &HitState<'_>,
        force_non_crit: bool,
    ) -> Self {
        let (min, max) = source_range(db, dot_cfg, state, 0, 0);
        let multi = dot_multiplier(db, dot_cfg, "PhysicalDotMultiplier", force_non_crit);
        Self { min, max, multi }
    }

    /// Average damage with the roll average `roll_avg` in percent.
    fn average(&self, roll_avg: f64) -> f64 {
        (self.min + (self.max - self.min) * roll_avg / 100.0) * self.multi
    }
}

fn bleed_duration(
    env: &Env<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    dot_cfg: &EvalConfig,
    rate_mod: f64,
) -> f64 {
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
    ailments::duration_base(db, "BleedDurationBase", base, dot_cfg) * duration_mod / rate_mod
        * timing::debuff_duration_mult(env, cfg)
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
    let duration = bleed_duration(env, db, cfg, &dot_cfg_for(cfg, keywords, true), rate_mod);
    out.set("BleedStacksMax", max_stacks);
    out.set("BleedDuration", duration);

    let cc = state.crit_chance / 100.0;
    let bleed_prob = (chances.bleed_hit * (1.0 - cc) + chances.bleed_crit * cc) / 100.0;
    let applied =
        state.hit_chance / 100.0 * bleed_prob * state.active(duration) * totems.unwrap_or(1.0);
    let configured = env
        .enemy_db
        .sum(ModType::Base, &["Multiplier:BleedStacks"], &global);
    let stacks = if configured > 0.0 {
        configured
    } else {
        applied
    };
    let (potential, roll_avg) = ailments::stack_potential(db, "Bleed", stacks, max_stacks);
    let overridden = db.override_val(&["BleedStackPotentialOverride"], &global);
    if stacks < 1.0 && (overridden.is_none() || potential <= 1.0) {
        cfg.conditions.insert("SingleBleed".to_owned(), true);
    }
    out.set("BleedStackPotential", potential);
    out.set("BleedRollAverage", roll_avg);

    let never_crit = db.flag(&["AilmentsAreNeverFromCrit"], cfg);
    let hit = BleedSource::new(db, &dot_cfg_for(cfg, keywords, false), state, true);
    let crit_dot_cfg = dot_cfg_for(cfg, keywords, true);
    let crit = BleedSource::new(db, &crit_dot_cfg, state, never_crit);
    // The crit pass comes last (`CalcOffence.lua:4563-4585`).
    out.set("BleedPhysicalMin", crit.min);
    out.set("BleedPhysicalMax", crit.max);
    out.set("BleedDotMulti", hit.multi);
    out.set("CritBleedDotMulti", crit.multi);
    let (hit_avg, crit_avg) = (hit.average(roll_avg), crit.average(roll_avg));
    let ailment_crit = 100.0 * (1.0 - (1.0 - cc).powf(potential.max(1.0)));
    let (chance_out, base_avg) = weight_ailment(
        ailment_crit,
        chances.bleed_hit,
        chances.bleed_crit,
        hit_avg,
        crit_avg,
    );
    out.set("BleedChance", chance_out);
    let percent = skill_data_num(db, cfg, "bleedBasePercent").unwrap_or(BLEED_PERCENT_BASE);
    let base_dps = base_avg * percent / 100.0 * state.ailment_effect;
    if base_dps <= 0.0 {
        return 0.0;
    }
    let dot_multi = weighted_dot_multi(
        (hit.multi, crit.multi),
        chances.bleed_hit,
        chances.bleed_crit,
        state.skill_crit_chance / 100.0,
        ailment_crit / 100.0,
    );
    out.set("BleedDotMulti", dot_multi);
    let effect_mod = modifier(db, &crit_dot_cfg, &["AilmentEffect"]);
    let eff_mult = dot_effective_mult(env, &crit_dot_cfg, "Physical");
    out.set("BleedStacks", stacks);
    if env.mode.effective() {
        out.set("BleedEffMult", eff_mult);
    }
    let applied_stacks = stacks.min(max_stacks);
    if let Some(b) = breakdown {
        b.add_ailment_dps_components(
            (base_dps, effect_mod, rate_mod, eff_mult, applied_stacks),
            DOT_DPS_CAP,
        );
    }
    let uncapped = base_dps * effect_mod * rate_mod * applied_stacks * eff_mult;
    let dps = uncapped.min(DOT_DPS_CAP);
    out.set("BleedDPS", dps);
    out.set("BleedDamage", uncapped * duration);
    dps
}
