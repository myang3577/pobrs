//! Per-type hit stats, and gain on hit and on kill (`CalcOffence.lua:4354-4605` and
//! `:4758-4800`).

use pob_core::mod_db::{EvalConfig, ModStore, ModType};
use pob_data_gen::constants::Poe2Constants;

use super::super::skill_cfg::is_fake_hit;
use super::super::{CombinedHandStats, HandResult};
use super::hands::pass_tables;
use super::leech;
use crate::calc::damage::TYPES;
use crate::calc::output::CalcOutput;
use crate::calc::setup::Env;
use crate::calc::skill::SkillSetup;
use pob_data_gen::game_data::SkillDef;

const RESOURCES: [&str; 3] = ["Life", "EnergyShield", "Mana"];

/// Inputs of the hit stats of one skill.
pub(in crate::calc::offence) struct HitStatsInput<'a> {
    pub env: &'a Env<'a>,
    pub db: &'a dyn ModStore,
    pub setup: &'a SkillSetup,
    pub skill: &'a SkillDef,
    pub constants: &'a Poe2Constants,
    pub passes: &'a [HandResult],
    pub comb: &'a CombinedHandStats,
    pub is_attack: bool,
    pub combines_hits: bool,
    pub show_average: bool,
}

impl<'a> HitStatsInput<'a> {
    /// The output table of each pass with the pass.
    pub(in crate::calc::offence) fn pass_tables(
        &self,
    ) -> impl Iterator<Item = (&'static str, &'a HandResult)> {
        let shield = self.setup.skill_flags.contains("shieldAttack");
        pass_tables(self.is_attack, shield, self.passes)
    }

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

/// Emits gain on hit and on kill of each pass, and combined like `combineStat(stat, "DPS")`.
fn record_gains(inp: &HitStatsInput<'_>, out: &mut CalcOutput) {
    let hit_speed = inp.comb.hit_speed.unwrap_or(inp.comb.speed);
    for resource in RESOURCES {
        let (mut hit, mut rate, mut kill) = (0.0, 0.0, 0.0);
        for (prefix, hand) in inp.pass_tables() {
            let (on_hit, on_kill) = on_hit_and_kill(inp, &hand.cfg, resource);
            let on_hit_rate = on_hit * hand.hit_chance / 100.0 * hit_speed * hand.dps_multiplier;
            out.set(&format!("{prefix}{resource}OnHit"), on_hit);
            out.set(&format!("{prefix}{resource}OnHitRate"), on_hit_rate);
            out.set(&format!("{prefix}{resource}OnKill"), on_kill);
            hit += on_hit;
            rate += on_hit_rate;
            kill += on_kill;
        }
        let divisor = inp.hand_divisor();
        out.set(&format!("{resource}OnHit"), hit / divisor);
        out.set(&format!("{resource}OnHitRate"), rate / divisor);
        out.set(&format!("{resource}OnKill"), kill / divisor);
    }
}

/// Stored hit and crit damage of a damage type, with the chance to crit
/// (`CalcOffence.lua:4429-4434`).
fn stored_combined_average(hand: &HandResult, index: usize) -> f64 {
    let hits = &hand.hits;
    hits.stored_crit_avg[index] * hand.crit_chance / 100.0
        + hits.stored_hit_avg[index] * (1.0 - hand.crit_chance / 100.0)
}

/// Emits the stored and mitigated hit values of each damage type of one pass in the output table
/// `prefix` (`CalcOffence.lua:4357-4580`).
fn record_pass_types(hand: &HandResult, prefix: &str, out: &mut CalcOutput) {
    let hits = &hand.hits;
    let mut set = |name: String, value: f64| out.set(&format!("{prefix}{name}"), value);
    for (index, kind) in TYPES.iter().enumerate() {
        set(
            format!("{kind}StoredCombinedAvg"),
            stored_combined_average(hand, index),
        );
        set(format!("{kind}StoredHitMin"), hits.stored_hit_min[index]);
        set(format!("{kind}StoredHitMax"), hits.stored_hit_max[index]);
        set(format!("{kind}StoredHitAvg"), hits.stored_hit_avg[index]);
        set(format!("{kind}StoredCritMin"), hits.stored_crit_min[index]);
        set(format!("{kind}StoredCritMax"), hits.stored_crit_max[index]);
        set(format!("{kind}StoredCritAvg"), hits.stored_crit_avg[index]);
        let (hit, crit) = (hits.mitigated_hit(index), hits.mitigated_crit(index));
        set(format!("{kind}Min"), hit.min);
        set(format!("{kind}Max"), hit.max);
        set(format!("{kind}HitAverage"), hit.average);
        set(format!("{kind}CritMin"), crit.min);
        set(format!("{kind}CritMax"), crit.max);
        set(format!("{kind}CritAverage"), crit.average);
        if hits.stored_hit_max[index] > 0.0 || hits.stored_crit_max[index] > 0.0 {
            set(format!("{kind}EffMult"), hits.effective_mult(index));
        }
    }
    let total = |values: &[f64; 5]| -> f64 {
        values
            .iter()
            .zip(&hits.normal_mult)
            .map(|(value, mult)| value * mult)
            .sum()
    };
    set("TotalMin".to_owned(), total(&hits.stored_hit_min));
    set("TotalMax".to_owned(), total(&hits.stored_hit_max));
}

/// Emits the hit values of each pass, and the stored damage of the passes combined like
/// `combineStat(stat, "DPS")`.
fn record_types(inp: &HitStatsInput<'_>, out: &mut CalcOutput) {
    for (prefix, hand) in inp.pass_tables() {
        record_pass_types(hand, prefix, out);
    }
    for (index, kind) in TYPES.iter().enumerate() {
        let combined: f64 = inp
            .passes
            .iter()
            .map(|hand| stored_combined_average(hand, index))
            .sum();
        out.set(
            &format!("{kind}StoredCombinedAvg"),
            combined / inp.hand_divisor(),
        );
    }
}

/// Emits the crit stats of each pass that upstream keeps next to the critical strike chance, and
/// the combined ones.
fn record_crit(inp: &HitStatsInput<'_>, out: &mut CalcOutput) {
    for (prefix, hand) in inp.pass_tables() {
        let mut set = |name: &str, value: f64| out.set(&format!("{prefix}{name}"), value);
        set("PreEffectiveCritChance", hand.pre_effective_crit);
        if let Some(multiplier) = hand.pre_effective_crit_multiplier {
            set("PreEffectiveCritMultiplier", multiplier);
        }
        if let Some(bifurcates) = hand.crit_bifurcates {
            set("CritBifurcates", bifurcates);
        }
        set("PreBifurcateCritChance", hand.pre_bifurcate_crit);
        set("DpsMultiplier", hand.dps_multiplier);
    }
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
}

/// Emits per-type hit stats, gain on hit and on kill, leech, and crit companions.
pub(in crate::calc::offence) fn record(inp: &HitStatsInput<'_>, out: &mut CalcOutput) {
    record_types(inp, out);
    record_gains(inp, out);
    leech::record(inp, out);
    record_crit(inp, out);
}
