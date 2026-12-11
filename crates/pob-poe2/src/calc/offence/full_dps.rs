//! `FullDPS` aggregation across enabled skill groups (`CalcOffence.lua`).

use pob_core::FullDpsSkillRow;
use pob_core::build_xml::{BuildDocument, GemSpec, SkillGroup};
use pob_data_gen::constants::Poe2Constants;
use pob_data_gen::game_data::GameDataBundle;

use super::super::output::CalcOutput;
use super::super::setup::Env;
use super::super::skill::minions::Minion;
use super::super::skill::{self, MainSkill};
use super::dot::SkillSummary;
use super::extra::calculate_minion;
use super::triggers::TriggerContext;
use super::{SkillEvaluation, evaluate_skill};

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
    data: &GameDataBundle,
    constants: &Poe2Constants,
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
        let row_for = |name: &str, gem: Option<&GemSpec>| {
            let count = group
                .group_count
                .unwrap_or_else(|| gem.map_or(1, |gem| gem.count.max(1)));
            FullDpsSkillRow::new(index, label, name, f64::from(count))
        };
        let mut seen_granted: Vec<(&GemSpec, &str)> = Vec::new();
        for entry in skills {
            if let Some((name, summary)) = self.minion(&entry, entry.gem, slot) {
                totals.add(row_for(&name, entry.gem), &summary);
            }
            let (summary, level) = self.evaluate(&entry, entry.gem, slot);
            totals.add(row_for(&entry.skill.name, entry.gem), &summary);
            for granted in granted_skills(&entry, level, self.triggers.data) {
                let id = granted.main.skill.id.as_str();
                let gem = granted.support_gem;
                if seen_granted
                    .iter()
                    .any(|(seen_gem, seen)| std::ptr::eq(*seen_gem, gem) && *seen == id)
                {
                    continue;
                }
                seen_granted.push((gem, id));
                if let Some((name, summary)) = self.minion(&granted.main, Some(gem), slot) {
                    totals.add(row_for(&name, Some(gem)), &summary);
                } else if granted.main.skill.minion_list.is_empty() {
                    let summary = self.granted_summary(&granted, slot);
                    totals.add(row_for(&granted.main.skill.name, Some(gem)), &summary);
                }
            }
        }
    }

    /// Name and damage of the minion that a skill of `gem` summons (`Calcs.lua:364-382`).
    fn minion(
        &self,
        main: &MainSkill<'_>,
        gem: Option<&GemSpec>,
        slot: Option<&str>,
    ) -> Option<(String, SkillSummary)> {
        let ctx = &self.triggers;
        let choice = gem.map(|gem| &gem.minion);
        let mut minion = Minion::new(ctx.env, main, choice, slot, ctx.data, ctx.constants)?;
        minion.apply_buffs(ctx.env);
        let mut out = CalcOutput::default();
        let mut summary = calculate_minion(
            &mut minion,
            ctx.doc,
            ctx.data,
            ctx.constants,
            false,
            &mut out,
        );
        // Upstream adds minion `TotalDot` with `dotScale = 1`.
        summary.dot_can_stack = false;
        Some((minion.label(), summary))
    }

    fn granted_summary(&self, granted: &GrantedSkill<'_>, slot: Option<&str>) -> SkillSummary {
        let main = &granted.main;
        let (summary, _) = self.evaluate(main, Some(granted.support_gem), slot);
        if main.skill.id.starts_with("TriggeredCorruptingCry") {
            return SkillSummary {
                corrupting_blood_dps: summary.corrupting_blood_dps,
                ..SkillSummary::default()
            };
        }
        summary
    }
}

/// One active skill granted by a support gem instance in a socket group.
struct GrantedSkill<'a> {
    main: MainSkill<'a>,
    support_gem: &'a GemSpec,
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
    let supports = skill::link_supports(main.group_gems, data, main.skill, &mut types);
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
                minion: None,
            },
            support_gem,
        })
        .collect()
}
