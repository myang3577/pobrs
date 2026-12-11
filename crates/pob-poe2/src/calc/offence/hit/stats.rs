//! Per-type hit stats, and gain on hit and on kill (`CalcOffence.lua:4354-4605` and
//! `:4758-4800`).

use pob_core::mod_db::{EvalConfig, ModStore, ModType};
use pob_data_gen::constants::Poe2Constants;

use super::super::skill_cfg::is_fake_hit;
use super::super::{CombinedHandStats, HandResult};
use super::leech;
use crate::calc::damage::TYPES;
use crate::calc::output::CalcOutput;
use crate::calc::setup::Env;
use crate::calc::skill::SkillSetup;

const RESOURCES: [&str; 3] = ["Life", "EnergyShield", "Mana"];

/// Inputs of the hit stats of one skill.
pub(in crate::calc::offence) struct HitStatsInput<'a> {
    pub env: &'a Env<'a>,
    pub db: &'a dyn ModStore,
    pub setup: &'a SkillSetup,
    pub constants: &'a Poe2Constants,
    pub passes: &'a [HandResult],
    pub comb: &'a CombinedHandStats,
    pub is_attack: bool,
    pub combines_hits: bool,
    pub show_average: bool,
}

impl HitStatsInput<'_> {
    /// Divisor of a stat that both hands share: two hands that hit in turn each have half of the
    /// hits.
    pub(super) fn hand_divisor(&self) -> f64 {
        if self.passes.len() == 2 && !self.combines_hits {
            2.0
        } else {
            1.0
        }
    }
}

/// Gain on hit and on kill of a resource. Traps and mines gain on kill only, and totems gain
/// neither.
fn on_hit_and_kill(inp: &HitStatsInput<'_>, cfg: &EvalConfig, resource: &str) -> (f64, f64) {
    let has = |flag: &str| inp.setup.skill_flags.contains(flag);
    let cannot_gain = inp.db.flag(&[&format!("CannotGain{resource}")], cfg)
        || resource == "Life" && inp.db.flag(&["CannotRecoverLifeOutsideLeech"], cfg);
    if has("totem") || cannot_gain {
        return (0.0, 0.0);
    }
    let on_hit = if has("mine") || has("trap") || is_fake_hit(cfg) {
        0.0
    } else {
        inp.db
            .sum(ModType::Base, &[&format!("{resource}OnHit")], cfg)
            + inp
                .env
                .enemy_db
                .sum(ModType::Base, &[&format!("Self{resource}OnHit")], cfg)
    };
    let on_kill = inp
        .db
        .sum(ModType::Base, &[&format!("{resource}OnKill")], cfg)
        .floor();
    (on_hit, on_kill)
}

/// Emits gain on hit and on kill, combined like `combineStat(stat, "DPS")`.
fn record_gains(inp: &HitStatsInput<'_>, out: &mut CalcOutput) {
    for resource in RESOURCES {
        let (mut hit, mut rate, mut kill) = (0.0, 0.0, 0.0);
        for hand in inp.passes {
            let (on_hit, on_kill) = on_hit_and_kill(inp, &hand.cfg, resource);
            hit += on_hit;
            rate += on_hit * hand.hit_chance / 100.0
                * inp.comb.hit_speed.unwrap_or(inp.comb.speed)
                * hand.dps_multiplier;
            kill += on_kill;
        }
        let divisor = inp.hand_divisor();
        out.set(&format!("{resource}OnHit"), hit / divisor);
        out.set(&format!("{resource}OnHitRate"), rate / divisor);
        out.set(&format!("{resource}OnKill"), kill / divisor);
    }
}

/// Emits the stored and mitigated hit values of each damage type.
fn record_types(inp: &HitStatsInput<'_>, out: &mut CalcOutput) {
    for (index, kind) in TYPES.iter().enumerate() {
        let combined: f64 = inp
            .passes
            .iter()
            .map(|h| {
                h.hits.stored_crit_avg[index] * h.crit_chance / 100.0
                    + h.hits.stored_hit_avg[index] * (1.0 - h.crit_chance / 100.0)
            })
            .sum();
        out.set(
            &format!("{kind}StoredCombinedAvg"),
            combined / inp.hand_divisor(),
        );
        if inp.is_attack {
            continue;
        }
        let hits = &inp.passes[0].hits;
        out.set(&format!("{kind}StoredHitMin"), hits.stored_hit_min[index]);
        out.set(&format!("{kind}StoredHitMax"), hits.stored_hit_max[index]);
        out.set(&format!("{kind}StoredHitAvg"), hits.stored_hit_avg[index]);
        out.set(&format!("{kind}StoredCritMin"), hits.stored_crit_min[index]);
        out.set(&format!("{kind}StoredCritMax"), hits.stored_crit_max[index]);
        out.set(&format!("{kind}StoredCritAvg"), hits.stored_crit_avg[index]);
        let (hit, crit) = (hits.mitigated_hit(index), hits.mitigated_crit(index));
        out.set(&format!("{kind}Min"), hit.min);
        out.set(&format!("{kind}Max"), hit.max);
        out.set(&format!("{kind}HitAverage"), hit.average);
        out.set(&format!("{kind}CritMin"), crit.min);
        out.set(&format!("{kind}CritMax"), crit.max);
        out.set(&format!("{kind}CritAverage"), crit.average);
        if hits.stored_hit_max[index] > 0.0 || hits.stored_crit_max[index] > 0.0 {
            out.set(&format!("{kind}EffMult"), hits.effective_mult(index));
        }
    }
    if !inp.is_attack {
        let hits = &inp.passes[0].hits;
        let total = |values: &[f64; 5]| -> f64 {
            values
                .iter()
                .zip(&hits.normal_mult)
                .map(|(value, mult)| value * mult)
                .sum()
        };
        out.set("TotalMin", total(&hits.stored_hit_min));
        out.set("TotalMax", total(&hits.stored_hit_max));
    }
}

/// Emits the crit stats that upstream keeps next to the critical strike chance.
fn record_crit(inp: &HitStatsInput<'_>, out: &mut CalcOutput) {
    let count = if inp.passes.len() == 2 { 2.0 } else { 1.0 };
    let pre_effective = inp.passes.iter().map(|h| h.pre_effective_crit).sum::<f64>() / count;
    out.set("PreEffectiveCritChance", pre_effective);
    if inp
        .passes
        .iter()
        .all(|h| h.pre_effective_crit_multiplier.is_some())
    {
        let multiplier = inp
            .passes
            .iter()
            .filter_map(|h| h.pre_effective_crit_multiplier)
            .sum::<f64>()
            / count;
        out.set("PreEffectiveCritMultiplier", multiplier);
    }
    if inp.passes.iter().all(|h| h.crit_bifurcates.is_some()) {
        let bifurcates = inp
            .passes
            .iter()
            .filter_map(|h| h.crit_bifurcates)
            .sum::<f64>()
            / count;
        out.set("CritBifurcates", bifurcates);
    }
    out.set("DpsMultiplier", inp.comb.dps_multiplier);
    if !inp.is_attack {
        out.set("PreBifurcateCritChance", inp.passes[0].pre_bifurcate_crit);
    }
}

/// Emits per-type hit stats, gain on hit and on kill, leech, and crit companions.
pub(in crate::calc::offence) fn record(inp: &HitStatsInput<'_>, out: &mut CalcOutput) {
    record_types(inp, out);
    record_gains(inp, out);
    leech::record(inp, out);
    record_crit(inp, out);
}
