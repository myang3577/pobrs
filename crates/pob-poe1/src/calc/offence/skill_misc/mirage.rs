//! Mirage Archer DPS calculation (`CalcMirages.lua:60-119`, `CalcOffence.lua:6271-6322`).

use pob_core::BreakdownUnit::PerSecond;
use pob_core::breakdown::StatBreakdown;
use pob_core::mod_db::{EvalConfig, Mod, ModStore, ModType};

use super::super::ailments::AilmentSummary;
use super::super::dot::DOT_DPS_CAP;
use super::super::skill::MainSkill;
use super::super::{calculate_skill_with_mods, seed_offence_pools};
use crate::calc::modlib::skill_data_flag;
use crate::calc::output::Poe1CalcOutput;
use crate::calc::setup::Env;

/// Summary of Mirage Archer outputs for combining into main skill DPS and `FullDPS`.
#[derive(Debug, Clone, Default)]
pub(in super::super) struct MirageSummary {
    pub(in super::super) count: f64,
    pub(in super::super) total_dps: f64,
    pub(in super::super) summary: AilmentSummary,
    pub(in super::super) burning_ground_dps: f64,
    /// Single-stack poison DPS of one mirage (`PoisonDPS`, not `TotalPoisonDPS`).
    pub(in super::super) poison_dps: f64,
}

impl MirageSummary {
    /// Copies of the mirage `TotalDot` that add to the main skill's: all `count` copies when the
    /// `DoT` stacks, one when the main skill has no `DoT`, and none otherwise.
    pub(in super::super) fn dot_count(&self, main: &AilmentSummary, count: f64) -> f64 {
        if self.summary.total_dot <= 0.0 {
            0.0
        } else if main.dot_can_stack {
            count
        } else if main.total_dot == 0.0 {
            1.0
        } else {
            0.0
        }
    }
}

/// Evaluates Mirage Archer when the skill has `triggeredByMirageArcher` (`CalcMirages.lua:67-119`).
pub(in super::super) fn calculate(
    env: &Env<'_>,
    player_db: &dyn ModStore,
    skill: &MainSkill<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    out: &Poe1CalcOutput,
) -> Option<MirageSummary> {
    if !skill_data_flag(db, cfg, "triggeredByMirageArcher") {
        return None;
    }
    let more_damage = db.sum(ModType::Base, &["MirageArcherLessDamage"], cfg);
    let more_speed = db.sum(ModType::Base, &["MirageArcherLessAttackSpeed"], cfg);
    let count = db.sum(ModType::Base, &["MirageArcherMaxCount"], cfg);

    // Upstream passes the undefined `mainSkill.ModFlags`, so these modifiers have no flags.
    let extra_mods = [
        Mod::number("Damage", ModType::More, more_damage).with_source("Mirage Archer"),
        Mod::number("Speed", ModType::More, more_speed).with_source("Mirage Archer"),
        Mod::flag("HasNoCost").with_source("Used by mirage"),
    ];

    let copy = skill.mirage_copy(env);
    let mut mirage_out = Poe1CalcOutput::default();
    seed_offence_pools(&mut mirage_out, out);
    let (total_dps, summary, _) =
        calculate_skill_with_mods(env, player_db, &copy, &extra_mods, true, &mut mirage_out);
    Some(MirageSummary {
        count,
        total_dps,
        summary,
        burning_ground_dps: mirage_out.stat("BurningGroundDPS"),
        poison_dps: mirage_out.stat("PoisonDPS"),
    })
}

/// Merges Mirage Archer DPS into `MirageDPS`, `TotalDotDPS`, `CullingDPS`, and `CombinedDPS`
/// (`CalcOffence.lua:6271-6322`).
pub(in super::super) fn apply(
    mirage: &MirageSummary,
    total_dps: f64,
    summary: &mut AilmentSummary,
    show_avg: bool,
    out: &mut Poe1CalcOutput,
    mut breakdown: Option<&mut StatBreakdown>,
) -> f64 {
    let count = mirage.count;
    let mut mirage_dps = mirage.total_dps * count;
    let mut combined_add = mirage.total_dps * count;
    if mirage.burning_ground_dps > 0.0 {
        out.set("MirageBurningGroundDPS", mirage.burning_ground_dps);
    }

    if mirage.summary.ignite_dps > summary.ignite_dps {
        mirage_dps += mirage.summary.ignite_dps;
        out.set("IgniteDPS", 0.0);
        clear_replaced_ailment(breakdown.as_deref_mut(), "IgniteDPS");
        summary.ignite_dps = 0.0;
    }
    if mirage.summary.bleed_dps > summary.bleed_dps {
        mirage_dps += mirage.summary.bleed_dps;
        out.set("BleedDPS", 0.0);
        clear_replaced_ailment(breakdown, "BleedDPS");
        summary.bleed_dps = 0.0;
    }
    if mirage.poison_dps > 0.0 {
        let poison = mirage.poison_dps * count;
        mirage_dps += poison;
        combined_add += poison;
    }
    if mirage.summary.impale_dps > 0.0 {
        let impale = mirage.summary.impale_dps * count;
        mirage_dps += impale;
        combined_add += impale;
    }
    let dot = mirage.summary.total_dot * mirage.dot_count(summary, count);
    mirage_dps += dot;
    combined_add += dot;
    out.set("MirageDPS", mirage_dps);

    let best_bg = out.stat("BurningGroundDPS").max(mirage.burning_ground_dps);
    let total_dot_dps = (summary.total_dot
        + summary.total_poison_dps
        + summary.ignite_dps
        + summary.bleed_dps
        + best_bg)
        .min(DOT_DPS_CAP);
    out.set("TotalDotDPS", total_dot_dps);

    let plain =
        total_dps + summary.impale_dps + combined_add + if show_avg { 0.0 } else { total_dot_dps };
    let best_cull = summary.cull_multiplier.max(mirage.summary.cull_multiplier);
    out.set("CullingDPS", plain * (best_cull - 1.0));
    out.set("CombinedDPS", plain * best_cull);
    combined_add
}

fn clear_replaced_ailment(breakdown: Option<&mut StatBreakdown>, stat: &str) {
    if let Some(b) = breakdown.filter(|b| b.stat_key == stat) {
        b.components.clear();
        b.entries.clear();
        b.add_components(&[("Ailment counted in Mirage DPS", 0.0, PerSecond)]);
    }
}

#[cfg(test)]
mod tests {
    use super::{AilmentSummary, MirageSummary, PerSecond, Poe1CalcOutput, StatBreakdown, apply};

    #[test]
    fn stronger_mirage_ailment_replaces_player_components() {
        let mirage = MirageSummary {
            summary: AilmentSummary {
                ignite_dps: 30.0,
                bleed_dps: 40.0,
                ..AilmentSummary::default()
            },
            ..MirageSummary::default()
        };
        for stat in ["IgniteDPS", "BleedDPS"] {
            let mut summary = AilmentSummary {
                ignite_dps: 10.0,
                bleed_dps: 20.0,
                ..AilmentSummary::default()
            };
            let mut out = Poe1CalcOutput::default();
            let mut b = StatBreakdown::new(stat);
            b.add_components(&[("Base ailment DPS", 10.0, PerSecond)]);
            apply(&mirage, 0.0, &mut summary, false, &mut out, Some(&mut b));
            assert_eq!(out.stats.get(stat), Some(&0.0));
            assert_eq!(b.components.len(), 1);
            assert_eq!(b.components[0].label, "Ailment counted in Mirage DPS");
        }
    }
}
