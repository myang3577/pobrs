//! `FullDPS` aggregation across enabled skill groups (`CalcOffence.lua`).

use pob_core::FullDpsSkillRow;
use pob_core::build_xml::{BuildDocument, GemSpec, SkillGroup};
use pob_data_gen::constants::GameConstantsBundle;
use pob_data_gen::game_data::GameDataBundle;

use super::super::output::CalcOutput;
use super::super::setup::Env;
use super::super::skill::{self, MainSkill, SkillSetup};
use super::dot::SkillSummary;
use super::extra::minion_actor;
use super::mechanics::unarmed_weapon;
use super::triggers::TriggerContext;
use super::{SkillEvaluation, evaluate_skill, prepare_skill_setup};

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
    best_dot: [(f64, usize); 6],
    rows: Vec<FullDpsSkillRow>,
    dot: f64,
    cull: f64,
}

impl FullDpsTotals {
    fn add(&mut self, mut row: FullDpsSkillRow, summary: &SkillSummary) {
        row.hit_dps = summary.total_dps * row.count;
        row.dot_dps = if summary.dot_can_stack {
            summary.total_dot * row.count
        } else {
            summary.total_dot
        };
        self.hit_dps += row.hit_dps;
        self.dot += row.dot_dps;
        self.cull = self.cull.max(summary.cull_multiplier);
        for (best, value) in self.best_dot.iter_mut().zip([
            summary.bleed_dps,
            summary.ignite_dps,
            summary.burning_ground_dps,
            summary.poison_dps,
            summary.caustic_ground_dps,
            summary.corrupting_blood_dps,
        ]) {
            FullDpsSkillRow::track_best_dot(best, value, self.rows.len());
        }
        self.rows.push(row);
    }

    fn finish(mut self, env: &Env, out: &mut CalcOutput) {
        let [bleed, ignite, burning, poison, caustic, corrupting_blood] =
            self.best_dot.map(|(dps, _)| dps);
        let dot_cap = env.misc("DotDpsCap", super::ailments::DOT_DPS_CAP);
        let full_dot = (self.dot + bleed + ignite + burning + poison + caustic + corrupting_blood)
            .min(dot_cap);
        let full_dps = (self.hit_dps + full_dot) * self.cull;
        FullDpsSkillRow::finish(
            &mut self.rows,
            &self.best_dot,
            full_dot,
            self.cull,
            full_dps,
        );
        out.set("FullDPS", full_dps);
        out.set("FullDotDPS", full_dot);
        out.full_dps_skills = self.rows;
    }
}

/// Records Full DPS and its skill contributions from groups included in Full DPS.
pub(super) fn compute_full_dps(
    env: &Env,
    doc: &BuildDocument,
    data: &GameDataBundle,
    constants: Option<&GameConstantsBundle>,
    action_speed: f64,
    out: &mut CalcOutput,
) {
    let mut totals = FullDpsTotals {
        cull: 1.0,
        ..FullDpsTotals::default()
    };
    let evaluation = GroupEvaluation {
        triggers: TriggerContext {
            env,
            doc,
            data,
            constants,
            action_speed,
            defence: out,
        },
    };
    for (index, (group, active)) in skill::groups_with_activity(doc).enumerate() {
        if active && group.include_in_full_dps {
            evaluation.add_group(&mut totals, index, group);
        }
    }
    totals.finish(env, out);
}

struct GroupEvaluation<'a> {
    triggers: TriggerContext<'a>,
}

impl GroupEvaluation<'_> {
    /// Evaluates a skill that `gem` grants.
    fn evaluate(
        &self,
        main: &MainSkill<'_>,
        gem: Option<&GemSpec>,
        slot: Option<&str>,
    ) -> (SkillSummary, u32) {
        let ctx = &self.triggers;
        let trigger = ctx.resolve(main, gem, slot);
        evaluate_skill(
            ctx.env,
            main,
            slot,
            ctx.data,
            ctx.constants,
            ctx.action_speed,
            SkillEvaluation {
                trigger: trigger.as_ref(),
                ..SkillEvaluation::default()
            },
        )
    }

    fn add_group(&self, totals: &mut FullDpsTotals, index: usize, group: &SkillGroup) {
        let mut skills = skill::group_active_skills(group, self.triggers.data).peekable();
        let Some(first) = skills.peek() else {
            return;
        };
        let label = FullDpsSkillRow::group_label(group, &first.skill.name);
        let slot = group.slot.as_deref();
        let row_for = |main: &MainSkill<'_>, gem: Option<&GemSpec>| {
            let count = group
                .group_count
                .unwrap_or_else(|| gem.map_or(1, |gem| gem.count.max(1)));
            FullDpsSkillRow::new(index, label, &main.skill.name, f64::from(count))
        };
        let mut seen_granted: Vec<(&GemSpec, &str)> = Vec::new();
        for entry in skills {
            let (summary, level) = self.evaluate(&entry, entry.gem, slot);
            totals.add(row_for(&entry, entry.gem), &summary);
            for granted in granted_skills(&entry, level, self.triggers.data) {
                let id = granted.main.skill.id.as_str();
                if seen_granted
                    .iter()
                    .any(|(gem, seen)| std::ptr::eq(*gem, granted.support_gem) && *seen == id)
                {
                    continue;
                }
                seen_granted.push((granted.support_gem, id));
                if let Some(summary) = self.granted_summary(&granted, slot) {
                    totals.add(row_for(&granted.main, Some(granted.support_gem)), &summary);
                }
            }
        }
    }

    fn granted_summary(
        &self,
        granted: &GrantedSkill<'_>,
        slot: Option<&str>,
    ) -> Option<SkillSummary> {
        let main = &granted.main;
        if !main.skill.minion_list.is_empty() {
            let ctx = &self.triggers;
            return minion_summary(ctx.env, main, slot, ctx.data, ctx.constants);
        }
        let (summary, _) = self.evaluate(main, Some(granted.support_gem), slot);
        if main.skill.id.starts_with("TriggeredCorruptingCry") {
            return Some(SkillSummary {
                corrupting_blood_dps: summary.corrupting_blood_dps,
                ..SkillSummary::default()
            });
        }
        Some(summary)
    }
}

/// One active skill granted by a support gem instance in a socket group.
struct GrantedSkill<'a> {
    main: MainSkill<'a>,
    support_gem: &'a GemSpec,
}

/// Offence summary of the minion that a support-granted skill summons. The minion uses its first
/// skill linked with compatible supports from the socket group at the minion level of the granted
/// skill (`CalcActiveSkill.lua:1180`, `Calcs.lua:362-373`).
fn minion_summary(
    env: &Env,
    granted: &MainSkill<'_>,
    slot: Option<&str>,
    data: &GameDataBundle,
    constants: Option<&GameConstantsBundle>,
) -> Option<SkillSummary> {
    let constants = constants?;
    let (setup, level) = skill_setup_and_level(env, granted, slot, data, Some(constants));
    let actor = minion_actor(env, granted.skill, &setup, level, data, constants)?;
    let minion_skill = MainSkill {
        skill: actor.skill,
        gem: None,
        default_level: 1,
        group_gems: granted.group_gems,
        summon_types: Some(&setup.types),
    };
    let (mut summary, _) = evaluate_skill(
        &actor.env,
        &minion_skill,
        None,
        data,
        Some(constants),
        1.0,
        SkillEvaluation::default(),
    );
    // Upstream adds minion `TotalDot` with `dotScale = 1` (`Calcs.lua:372`).
    summary.dot_can_stack = false;
    Some(summary)
}

/// Active skills that the linked supports of a skill grant, for example the Corrupted Cry of
/// Corrupting Cry or the Living Lightning of Living Lightning. They inherit the level of the
/// supported skill, which includes its corruption, gem level, and support level modifiers
/// (`CalcActiveSkill.lua:439-460`).
fn granted_skills<'a>(
    main: &MainSkill<'a>,
    level: u32,
    data: &'a GameDataBundle,
) -> Vec<GrantedSkill<'a>> {
    let mut types = main.skill.skill_types.iter().cloned().collect();
    let supports = skill::link_supports(main.group_gems, data, &mut types);
    let group_gems = main.group_gems;
    supports
        .into_iter()
        .filter_map(|(_, support_gem)| Some((support_gem, skill::gem_def(data, support_gem)?)))
        .flat_map(|(support_gem, gem)| {
            gem.additional_granted_effect_ids
                .iter()
                .map(move |id| (support_gem, id))
        })
        .filter_map(|(support_gem, id)| Some((support_gem, data.skill_by_id(id)?)))
        .filter(|(_, effect)| !effect.is_support)
        .map(|(support_gem, skill)| GrantedSkill {
            main: MainSkill {
                skill,
                gem: None,
                group_gems,
                default_level: level,
                summon_types: None,
            },
            support_gem,
        })
        .collect()
}
