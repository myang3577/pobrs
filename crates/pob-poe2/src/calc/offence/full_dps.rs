//! `FullDPS` aggregation across enabled skill groups (`CalcOffence.lua`).

use pob_core::FullDpsSkillRow;
use pob_core::build_xml::{BuildDocument, SkillGroup};
use pob_data_gen::constants::Poe2Constants;
use pob_data_gen::game_data::GameDataBundle;

use super::super::OtherWeaponSet;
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
    constants: &Poe2Constants,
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
        let dot_cap = env.misc.dot_dps_cap;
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
    other_set: OtherWeaponSet<'_>,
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
            data: other_set.game.data,
            constants: other_set.game.constants,
            action_speed,
            defence: out,
        },
        other_set,
    };
    for (index, (group, in_use)) in skill::groups_with_activity(doc).enumerate() {
        if group.enabled && group.include_in_full_dps {
            evaluation.add_group(&mut totals, (index, in_use), group);
        }
    }
    totals.finish(env, out);
}

struct GroupEvaluation<'a> {
    triggers: TriggerContext<'a>,
    other_set: OtherWeaponSet<'a>,
}

impl GroupEvaluation<'_> {
    fn evaluate(&self, main: &MainSkill<'_>, slot: Option<&str>) -> SkillSummary {
        let ctx = &self.triggers;
        let trigger = ctx.resolve(main, slot);
        let (summary, _) = evaluate_skill(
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
        );
        summary
    }

    /// Adds the skills of the group at `index`. `in_use` is whether the group uses the weapon set
    /// of the main skill.
    fn add_group(
        &self,
        totals: &mut FullDpsTotals,
        (index, in_use): (usize, bool),
        group: &SkillGroup,
    ) {
        let mut skills = skill::group_active_skills(group, self.triggers.data).peekable();
        let Some(first) = skills.peek() else {
            return;
        };
        let label = FullDpsSkillRow::group_label(group, &first.skill.name);
        let slot = group.slot.as_deref();
        let row_for = |main: &MainSkill<'_>| {
            let count = group
                .group_count
                .unwrap_or_else(|| main.gem.map_or(1, |gem| gem.count.max(1)));
            FullDpsSkillRow::new(index, label, &main.skill.name, f64::from(count))
        };
        for (skill_index, entry) in skills.enumerate() {
            let summary = if in_use {
                self.summary(&entry, slot)
            } else {
                self.other_set_summary(index, skill_index, slot)
            };
            if let Some(summary) = summary {
                totals.add(row_for(&entry), &summary);
            }
        }
    }

    /// Damage of a skill of the other weapon set (`Calcs.lua:317-327`).
    fn other_set_summary(
        &self,
        group_index: usize,
        skill_index: usize,
        slot: Option<&str>,
    ) -> Option<SkillSummary> {
        let performed = self.other_set.perform(group_index, skill_index);
        let data = self.triggers.data;
        let main = skill::find_main_skill(&performed.doc, data)?;
        let evaluation = GroupEvaluation {
            triggers: TriggerContext {
                env: &performed.env,
                doc: &performed.doc,
                data,
                constants: self.triggers.constants,
                action_speed: performed.output.number("ActionSpeedMod").unwrap_or(1.0),
                defence: &performed.output,
            },
            other_set: self.other_set,
        };
        evaluation.summary(&main, slot)
    }

    fn summary(&self, main: &MainSkill<'_>, slot: Option<&str>) -> Option<SkillSummary> {
        if main.granted_by_support && !main.skill.minion_list.is_empty() {
            let ctx = &self.triggers;
            return minion_summary(ctx.env, main, slot, ctx.data, ctx.constants);
        }
        let summary = self.evaluate(main, slot);
        if main.skill.id.starts_with("TriggeredCorruptingCry") {
            return Some(SkillSummary {
                corrupting_blood_dps: summary.corrupting_blood_dps,
                ..SkillSummary::default()
            });
        }
        Some(summary)
    }
}

/// Offence summary of the minion that a support-granted skill summons. The minion uses its first
/// skill linked with compatible supports from the socket group at the minion level of the granted
/// skill (`CalcActiveSkill.lua:1180`, `Calcs.lua:362-373`).
fn minion_summary(
    env: &Env,
    granted: &MainSkill<'_>,
    slot: Option<&str>,
    data: &GameDataBundle,
    constants: &Poe2Constants,
) -> Option<SkillSummary> {
    let (setup, level) = skill_setup_and_level(env, granted, slot, data, constants);
    let actor = minion_actor(env, granted.skill, &setup, level, data, constants)?;
    let minion_skill = MainSkill {
        skill: actor.skill,
        gem: None,
        default_level: 1,
        group_gems: granted.group_gems,
        summon_types: Some(&setup.types),
        granted_by_support: false,
    };
    let (mut summary, _) = evaluate_skill(
        &actor.env,
        &minion_skill,
        None,
        data,
        constants,
        1.0,
        SkillEvaluation::default(),
    );
    // Upstream adds minion `TotalDot` with `dotScale = 1` (`Calcs.lua:372`).
    summary.dot_can_stack = false;
    Some(summary)
}
