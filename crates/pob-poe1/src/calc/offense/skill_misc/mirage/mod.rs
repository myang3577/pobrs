//! Mirages that use the skills of the player (`CalcMirages.lua`, `CalcOffence.lua:6271-6322`).

mod generals_cry;
mod warriors;

use pob_core::BreakdownUnit::PerSecond;
use pob_core::breakdown::StatBreakdown;
use pob_core::breakdown::lua_format::num;
use pob_core::mod_db::{EvalConfig, Mod, ModStore, ModType};

pub(in super::super) use self::generals_cry::{exclusive_mods, is_only_used_by_mirages};
pub(in super::super) use self::warriors::{SAVIOUR_TRIGGER, is_mirage_skill, use_skill};
use super::super::ailments::AilmentSummary;
use super::super::skill::MainSkill;
use super::super::skill::player::Player;
use super::super::{SkillDetails, SkillUse, calculate_skill_with, seed_offense_pools};
use super::enabled_skills_where;
use crate::calc::modlib::skill_data_flag;
use crate::calc::output::Poe1CalcOutput;
use crate::calc::setup::Env;

/// Summary of Mirage Archer outputs for combining into main skill DPS and `FullDPS`.
#[derive(Debug, Clone, Default)]
pub(in super::super) struct MirageSummary {
    /// Skill flag that the mirages give the skill (`mirageArcher` or `wisp`).
    pub(in super::super) flag: &'static str,
    /// `infoMessage` of the skill, unless its trigger set one.
    pub(in super::super) message: String,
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

/// Number of mirages, and the changes to the damage and the speed of the skill in percent.
struct Mirages {
    source: &'static str,
    flag: &'static str,
    message: String,
    count: f64,
    damage: f64,
    speed: f64,
}

/// The mirages that use the skill besides the player.
fn mirages(
    env: &Env<'_>,
    skill: &MainSkill<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
) -> Option<Mirages> {
    let sum = |name: &str| db.sum(ModType::Base, &[name], cfg);
    let name = &skill.skill.name;
    if skill_data_flag(db, cfg, "triggeredByMirageArcher") {
        let count = sum("MirageArcherMaxCount");
        return Some(Mirages {
            source: "Mirage Archer",
            flag: "mirageArcher",
            message: format!("{} Mirage Archers using {name}", num(count)),
            count,
            damage: sum("MirageArcherLessDamage"),
            speed: sum("MirageArcherLessAttackSpeed"),
        });
    }
    if !skill_data_flag(db, cfg, "triggeredBySacredWisps") {
        return None;
    }
    let (wisps, _) =
        enabled_skills_where(env, |skill| skill.name == "Summon Sacred Wisps").next()?;
    let wisps_db = wisps.mod_db(env);
    let chance = wisps_db.sum(ModType::Base, &["SacredWispsChance"], cfg);
    let count = wisps_db.sum(ModType::Base, &["SacredWispsMaxCount"], cfg);
    let summoned = 2.0 + wisps_db.sum(ModType::Base, &["SacredWispsSummoned"], &wisps.config());
    Some(Mirages {
        source: "Sacred Wisps",
        flag: "wisp",
        message: format!(
            "{} Sacred Wisps using {name} ({} summoned per trigger)",
            num(count),
            num(summoned)
        ),
        count,
        damage: sum("SacredWispsLessDamage"),
        speed: chance - 100.0,
    })
}

/// Evaluates the mirages that use the skill besides the player (`CalcMirages.lua:67-119,287`).
pub(in super::super) fn calculate(
    env: &Env<'_>,
    player: &Player<'_>,
    skill: &MainSkill<'_>,
    db: &dyn ModStore,
    cfg: &EvalConfig,
    out: &Poe1CalcOutput,
) -> Option<MirageSummary> {
    let mirages = mirages(env, skill, db, cfg)?;
    // Upstream passes the undefined `mainSkill.ModFlags`, so these modifiers have no flags.
    let extra_mods = [
        Mod::number("Damage", ModType::More, mirages.damage).with_source(mirages.source),
        Mod::number("Speed", ModType::More, mirages.speed).with_source(mirages.source),
        Mod::flag("HasNoCost").with_source("Used by mirage"),
    ];

    let copy = skill.mirage_copy(env);
    let mut mirage_out = Poe1CalcOutput::default();
    seed_offense_pools(&mut mirage_out, out);
    let usage = SkillUse {
        extra_mods: &extra_mods,
        mirage: true,
        ..SkillUse::default()
    };
    let (total_dps, summary, _) = calculate_skill_with(
        env,
        player,
        &copy,
        usage,
        &mut mirage_out,
        SkillDetails::default(),
    );
    Some(MirageSummary {
        flag: mirages.flag,
        message: mirages.message,
        count: mirages.count,
        total_dps,
        summary,
        burning_ground_dps: mirage_out.stat("BurningGroundDPS"),
        poison_dps: mirage_out.stat("PoisonDPS"),
    })
}

/// Merges Mirage Archer DPS into `MirageDPS`, `TotalDotDPS`, `CullingDPS`, and `CombinedDPS`
/// (`CalcOffence.lua:6271-6322`).
pub(in super::super) fn apply(
    dot_dps_cap: f64,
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
        .min(dot_dps_cap);
    out.set("TotalDotDPS", total_dot_dps);

    let own = if show_avg {
        out.stat("AverageDamage")
    } else {
        total_dps + total_dot_dps
    };
    let plain = own + summary.impale_dps + combined_add;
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
            apply(
                1_000.0,
                &mirage,
                0.0,
                &mut summary,
                false,
                &mut out,
                Some(&mut b),
            );
            assert_eq!(out.stats.get(stat), Some(&0.0));
            assert_eq!(b.components.len(), 1);
            assert_eq!(b.components[0].label, "Ailment counted in Mirage DPS");
        }
    }
}
