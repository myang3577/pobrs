//! `FullDPS` aggregation across enabled skill groups (`CalcOffence.lua`).

use pob_core::build_xml::BuildDocument;
use pob_data_gen::constants::GameConstantsBundle;
use pob_data_gen::game_data::GameDataBundle;

use super::super::setup::Env;
use super::super::skill::{self, MainSkill, SkillSetup};
use super::dot::SkillSummary;
use super::extra::minion_actor;
use super::mechanics::unarmed_weapon;
use super::{evaluate_skill, prepare_skill_setup};

/// Setup and effective level of an active skill, as [`compute_full_dps`] evaluates it.
pub(in crate::calc) fn skill_setup_and_level(
    env: &Env,
    main: &MainSkill<'_>,
    group_slot: Option<&str>,
    data: &GameDataBundle,
    constants: Option<&GameConstantsBundle>,
) -> (SkillSetup, u32) {
    let unarmed = unarmed_weapon(env, constants);
    let weapon = env.gear.weapon.as_ref().unwrap_or(&unarmed);
    let (_, setup, level) = prepare_skill_setup(env, main, weapon, group_slot, data, constants);
    (setup, level)
}

/// Damage totals across the skills of the Full DPS groups.
#[derive(Default)]
struct FullDpsTotals {
    hit_dps: f64,
    bleed: f64,
    ignite: f64,
    burning: f64,
    poison: f64,
    caustic: f64,
    corrupting_blood: f64,
    dot: f64,
    cull: f64,
}

impl FullDpsTotals {
    fn add(&mut self, summary: &SkillSummary, count: f64) {
        self.hit_dps += summary.total_dps * count;
        self.bleed = self.bleed.max(summary.bleed_dps);
        self.ignite = self.ignite.max(summary.ignite_dps);
        self.burning = self.burning.max(summary.burning_ground_dps);
        self.poison = self.poison.max(summary.poison_dps);
        self.caustic = self.caustic.max(summary.caustic_ground_dps);
        self.corrupting_blood = self.corrupting_blood.max(summary.corrupting_blood_dps);
        self.dot += if summary.dot_can_stack {
            summary.total_dot * count
        } else {
            summary.total_dot
        };
        self.cull = self.cull.max(summary.cull_multiplier);
    }
}

/// Computes `(FullDPS, FullDotDPS)` across all skill groups marked `include_in_full_dps`.
pub(super) fn compute_full_dps(
    env: &Env,
    doc: &BuildDocument,
    data: &GameDataBundle,
    constants: Option<&GameConstantsBundle>,
    action_speed: f64,
) -> (f64, f64) {
    let mut totals = FullDpsTotals {
        cull: 1.0,
        ..FullDpsTotals::default()
    };
    for group in skill::active_groups(doc) {
        if !group.include_in_full_dps {
            continue;
        }
        let slot = group.slot.as_deref();
        for skill_entry in skill::group_active_skills(group, data) {
            let count = skill_entry
                .gem
                .map_or(1.0, |gem| f64::from(gem.count.max(1)));
            let (summary, level) =
                evaluate_skill(env, &skill_entry, slot, data, constants, action_speed, None);
            totals.add(&summary, count);
            for granted in granted_skills(&skill_entry, level, data) {
                add_granted(
                    &mut totals,
                    env,
                    &granted,
                    slot,
                    data,
                    constants,
                    action_speed,
                );
            }
        }
    }
    let dot_cap = env.misc("DotDpsCap", super::ailments::DOT_DPS_CAP);
    let full_dot = (totals.dot
        + totals.bleed
        + totals.ignite
        + totals.burning
        + totals.poison
        + totals.caustic
        + totals.corrupting_blood)
        .min(dot_cap);
    let full_dps = (totals.hit_dps + full_dot) * totals.cull;
    (full_dps, full_dot)
}

/// Adds a skill that a linked support grants. Only the Corrupting Blood of a Corrupted Cry
/// counts, and a skill that summons a minion adds the hit DPS of the minion.
fn add_granted(
    totals: &mut FullDpsTotals,
    env: &Env,
    granted: &MainSkill<'_>,
    slot: Option<&str>,
    data: &GameDataBundle,
    constants: Option<&GameConstantsBundle>,
    action_speed: f64,
) {
    if !granted.skill.minion_list.is_empty() {
        totals.hit_dps += minion_dps(env, granted, slot, data, constants);
        return;
    }
    let (summary, _) = evaluate_skill(env, granted, slot, data, constants, action_speed, None);
    if granted.skill.id.starts_with("TriggeredCorruptingCry") {
        totals.corrupting_blood = totals.corrupting_blood.max(summary.corrupting_blood_dps);
    } else {
        totals.add(&summary, 1.0);
    }
}

/// Hit DPS of the minion that a support-granted skill summons. The minion uses its first skill
/// at the minion level of the granted skill (`Calcs.lua:362-373`).
fn minion_dps(
    env: &Env,
    granted: &MainSkill<'_>,
    slot: Option<&str>,
    data: &GameDataBundle,
    constants: Option<&GameConstantsBundle>,
) -> f64 {
    let Some(constants) = constants else {
        return 0.0;
    };
    let (setup, level) = skill_setup_and_level(env, granted, slot, data, Some(constants));
    let Some(actor) = minion_actor(env, granted.skill, &setup, level, data, constants) else {
        return 0.0;
    };
    let minion_skill = MainSkill {
        skill: actor.skill,
        gem: None,
        default_level: 1,
        group_gems: &[],
    };
    let (summary, _) = evaluate_skill(
        &actor.env,
        &minion_skill,
        None,
        data,
        Some(constants),
        1.0,
        None,
    );
    summary.total_dps
}

/// Active skills that the linked supports of a skill grant, for example the Corrupted Cry of
/// Corrupting Cry or the Living Lightning of Living Lightning. They inherit the level of the
/// supported skill, which includes its corruption, gem level, and support level modifiers
/// (`CalcActiveSkill.lua:439-460`).
fn granted_skills<'a>(
    main: &MainSkill<'a>,
    level: u32,
    data: &'a GameDataBundle,
) -> Vec<MainSkill<'a>> {
    let mut types = main.skill.skill_types.iter().cloned().collect();
    let supports = skill::link_supports(main.group_gems, data, &mut types);
    let group_gems = main.group_gems;
    supports
        .into_iter()
        .filter_map(|(_, support)| skill::gem_def(data, support))
        .flat_map(|gem| gem.additional_granted_effect_ids.iter())
        .filter_map(|id| data.skill_by_id(id))
        .filter(|effect| !effect.is_support)
        .map(|skill| MainSkill {
            skill,
            gem: None,
            group_gems,
            default_level: level,
        })
        .collect()
}
