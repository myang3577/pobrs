//! `FullDPS` and `FullDotDPS` across the skills included in Full DPS, with the minions of
//! summoning skills (`Calcs.lua:176-330`).

use super::super::ailments::AilmentSummary;
use super::super::dot::DOT_DPS_CAP;
use super::super::skill::MainSkill;
use super::super::{calculate_skill, seed_offence_pools};
use super::minion;
use crate::calc::buffs::gems;
use crate::calc::output::Poe1CalcOutput;
use crate::calc::setup::Env;

/// Running sums of hit, stacking, and best-of damage over time.
#[derive(Default)]
struct FullDpsSums {
    hit: f64,
    poison: f64,
    impale: f64,
    dot: f64,
    max_bleed: f64,
    max_ignite: f64,
    max_burning_ground: f64,
    max_cull: f64,
}

impl FullDpsSums {
    /// Adds `count` copies of one skill. `dot_count` copies of its `TotalDot` stack.
    fn add(
        &mut self,
        hit_dps: f64,
        summary: &AilmentSummary,
        burning_ground: f64,
        counts: [f64; 2],
    ) {
        let [count, dot_count] = counts;
        self.hit += hit_dps * count;
        self.poison += summary.total_poison_dps * count;
        self.impale += summary.impale_dps * count;
        self.dot += summary.total_dot * dot_count;
        self.max_cull = self.max_cull.max(summary.cull_multiplier);
        self.max_bleed = self.max_bleed.max(summary.bleed_dps);
        self.max_ignite = self.max_ignite.max(summary.ignite_dps);
        self.max_burning_ground = self.max_burning_ground.max(burning_ground);
    }

    /// Returns `(FullDPS, FullDotDPS)`.
    fn totals(&self) -> (f64, f64) {
        let total_dot = (self.dot
            + self.poison.min(DOT_DPS_CAP)
            + self.max_bleed
            + self.max_ignite
            + self.max_burning_ground)
            .min(DOT_DPS_CAP);
        let cull = self.max_cull.max(1.0);
        ((self.hit + self.impale + total_dot) * cull, total_dot)
    }
}

/// Returns `(FullDPS, FullDotDPS)` of the enabled groups that are included in Full DPS.
pub(in super::super) fn calculate(env: &Env<'_>, out: &Poe1CalcOutput) -> (f64, f64) {
    let Some(set) = gems::active_skill_set(env.doc) else {
        return (0.0, 0.0);
    };
    let mut sums = FullDpsSums::default();
    let player_db = env.full_dps_player_store();
    let use_second = gems::use_second_weapon_set(env.doc);
    for group in set.groups.iter().filter(|g| {
        g.enabled
            && g.include_in_full_dps
            && gems::slot_in_active_set(g.slot.as_deref(), use_second)
    }) {
        for (skill, count) in MainSkill::resolve_group_all(env, group) {
            let count = f64::from(count);
            let mut scratch = Poe1CalcOutput::default();
            seed_offence_pools(&mut scratch, out);
            let (total_dps, summary, mirage) =
                calculate_skill(env, &player_db, &skill, &mut scratch);
            let dot_count = if summary.dot_can_stack { count } else { 1.0 };
            let burning_ground = scratch.stat("BurningGroundDPS");
            sums.add(total_dps, &summary, burning_ground, [count, dot_count]);
            // Upstream adds the minion `TotalDot` once (`Calcs.lua:207-209`).
            if let Some((minion_dps, minion_summary)) = minion::calculate(env, &player_db, &skill) {
                sums.add(minion_dps, &minion_summary, 0.0, [count, 1.0]);
            }
            if let Some(m) = mirage {
                let m_count = m.count * count;
                let m_dot = m.dot_count(&summary, m_count);
                sums.add(
                    m.total_dps,
                    &m.summary,
                    m.burning_ground_dps,
                    [m_count, m_dot],
                );
            }
        }
    }
    sums.totals()
}
