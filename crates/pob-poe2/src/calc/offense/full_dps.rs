//! `FullDPS` aggregation across enabled skill groups (`CalcOffence.lua`).

use pob_core::build_xml::{BuildDocument, GemSpec, SkillCount, SkillGroup};
use pob_core::mod_db::{EvalConfig, ModStore};
use pob_core::{FullDpsPart, FullDpsSkillRow};

use super::super::OtherWeaponSet;
use super::super::output::CalcOutput;
use super::super::setup::Env;
use super::super::skill::minions::Minion;
use super::super::skill::{self, MainSkill};
use super::ailments::PoisonKind;
use super::dot::SkillSummary;
use super::extra::calculate_minion;
use super::triggers::{SAVIOR, Trigger, TriggerContext, TriggerEffect, is_living_lightning_skill};
use super::{SkillEvaluation, evaluate_skill};

/// Names of the effects of [`FullDpsTotals::best_dot`].
const BEST_DOTS: [&str; 6] = [
    "Best Bleed DPS",
    "Best Ignite DPS",
    "Best Burning Ground DPS",
    "Best Poison DPS",
    "Best Caustic Ground DPS",
    "Best Gas Cloud DPS",
];

/// The minion of a skill in Full DPS.
struct FullDpsMinion {
    /// Name of the minion monster (`minionData.name`), such as `Serpent Shaman`.
    minion_name: String,
    /// The minion and its main skill, such as `Skeletal Warrior: Default Attack`.
    label: String,
    /// Name of the main skill of the minion (`skillPartName`).
    skill_name: String,
    summary: SkillSummary,
}

/// Damage totals across the skills of the Full DPS groups.
#[derive(Default)]
struct FullDpsTotals {
    hit_dps: f64,
    best_dot: [(f64, usize); 6],
    rows: Vec<FullDpsSkillRow>,
    parts: Vec<FullDpsPart>,
    dot: f64,
    decay: f64,
    necrotic_poison: f64,
    cull: f64,
}

impl FullDpsTotals {
    /// Adds the damage of the skill `name`, or of its minion, with the name of its trigger and
    /// the line `skill_part` under its row.
    fn add(
        &mut self,
        (name, trigger, skill_part): (&str, Option<&str>, Option<&str>),
        mut row: FullDpsSkillRow,
        summary: &SkillSummary,
    ) {
        let part = FullDpsPart::skill(name, row.count, summary.total_dps).triggered_by(trigger);
        self.parts.push(part.with_skill_part(skill_part));
        row.hit_dps = summary.total_dps * row.count;
        row.dot_dps = if summary.dot_can_stack {
            summary.total_dot * row.count
        } else {
            summary.total_dot
        } + summary.decay_dps;
        if summary.poison_kind == PoisonKind::Necrotic {
            let poison = summary.poison_dps * row.count;
            self.necrotic_poison += poison;
            row.dot_dps += poison;
        }
        self.hit_dps += row.hit_dps;
        self.dot += row.dot_dps;
        self.decay += summary.decay_dps;
        self.cull = self.cull.max(summary.cull_multiplier);
        for (best, value) in self.best_dot.iter_mut().zip([
            summary.bleed_dps,
            summary.ignite_dps,
            summary.burning_ground_dps,
            if summary.poison_kind == PoisonKind::Regular {
                summary.poison_dps
            } else {
                0.0
            },
            summary.caustic_ground_dps,
            if summary.poison_kind == PoisonKind::GasCloud {
                summary.poison_dps
            } else {
                0.0
            },
        ]) {
            FullDpsSkillRow::track_best_dot(best, value, self.rows.len());
        }
        self.rows.push(row);
    }

    fn finish(mut self, env: &Env, out: &mut CalcOutput) {
        let [bleed, ignite, burning, poison, caustic, gas_cloud] =
            self.best_dot.map(|(dps, _)| dps);
        let dot_cap = env.misc.dot_dps_cap;
        let full_dot =
            (self.dot + bleed + ignite + burning + poison + caustic + gas_cloud).min(dot_cap);
        let full_dps = (self.hit_dps + full_dot) * self.cull;
        let culling = full_dps * (1.0 - 1.0 / self.cull);
        out.full_dps_parts = FullDpsPart::list(
            std::mem::take(&mut self.parts),
            (&BEST_DOTS, &self.best_dot),
            &[
                ("Full Decay DPS", self.decay),
                ("Full DoT DPS", self.dot - self.decay - self.necrotic_poison),
                ("Necrotic Poison DPS", self.necrotic_poison),
                ("Full Culling DPS", culling),
            ],
        );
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
    let main_group = skill::main_group_index(doc);
    let main = main_group.and_then(|group_index| {
        let group = skill::active_skill_set(doc)?.groups.get(group_index)?;
        let count = skill::group_active_skills(group, other_set.game.data).count();
        let selected = usize::try_from(group.main_active_skill).map_or(0, |n| n.saturating_sub(1));
        Some((group_index, selected.min(count.checked_sub(1)?)))
    });
    let evaluation = GroupEvaluation {
        main,
        triggers: TriggerContext {
            env,
            doc,
            data: other_set.game.data,
            constants: other_set.game.constants,
            action_speed,
            defense: out,
        },
        other_set,
        level_env: env,
    };
    for (index, (group, in_use)) in skill::groups_with_activity(doc, env.weapon_set).enumerate() {
        let is_main = main_group == Some(index);
        if group.include_in_full_dps && (group.enabled || is_main) {
            evaluation.add_group(&mut totals, (index, in_use || is_main), group);
        }
    }
    totals.finish(env, out);
}

/// Full DPS rows of a socket group.
struct GroupRows<'a> {
    index: usize,
    label: &'a str,
    group: &'a SkillGroup,
}

impl GroupRows<'_> {
    /// A row for a skill of `gem`.
    fn row(&self, name: &str, gem: Option<&GemSpec>) -> FullDpsSkillRow {
        let count = self
            .group
            .group_count
            .or_else(|| gem.map(|gem| gem.count))
            .unwrap_or(SkillCount::ONE);
        FullDpsSkillRow::new(self.index, self.label, name, count.get())
    }
}

struct GroupEvaluation<'a> {
    /// Indices of the group and the skill of the main skill.
    main: Option<(usize, usize)>,
    triggers: TriggerContext<'a>,
    other_set: OtherWeaponSet<'a>,
    /// The environment of the main skill, which sets the level of the minions of a skill that a
    /// support grants.
    level_env: &'a Env<'a>,
}

impl GroupEvaluation<'_> {
    fn evaluate(
        &self,
        main: &MainSkill<'_>,
        slot: Option<&str>,
        trigger: Option<&TriggerEffect>,
    ) -> SkillSummary {
        let ctx = &self.triggers;
        let (summary, _) = evaluate_skill(
            ctx.env,
            main,
            slot,
            ctx.data,
            ctx.constants,
            ctx.action_speed,
            SkillEvaluation {
                trigger,
                ..SkillEvaluation::default()
            },
        );
        summary
    }

    /// Adds the skills of the group at `index`. `in_use` is whether the group uses the weapon set
    /// of the main skill. Upstream calculates the build again with each other skill as the main
    /// skill (`Calcs.lua:356-357`).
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
        let rows = GroupRows {
            index,
            label: FullDpsSkillRow::group_label(group, &first.skill.name),
            group,
        };
        for (skill_index, entry) in skills.enumerate() {
            if in_use && self.main == Some((index, skill_index)) {
                self.add_skill(totals, &rows, &entry);
            } else {
                self.add_performed_skill(totals, &rows, skill_index);
            }
        }
    }

    /// Adds a skill that is not the main skill. Its weapon set can be the other one
    /// (`Calcs.lua:317-327`).
    fn add_performed_skill(
        &self,
        totals: &mut FullDpsTotals,
        rows: &GroupRows<'_>,
        skill_index: usize,
    ) {
        let performed = self.other_set.perform(rows.index, skill_index);
        let data = self.triggers.data;
        let Some(main) = skill::find_main_skill(&performed.doc, data) else {
            return;
        };
        let evaluation = GroupEvaluation {
            main: None,
            triggers: TriggerContext {
                env: &performed.env,
                doc: &performed.doc,
                data,
                constants: self.triggers.constants,
                action_speed: performed.output.number("ActionSpeedMod").unwrap_or(1.0),
                defense: &performed.output,
            },
            other_set: self.other_set,
            level_env: self.level_env,
        };
        evaluation.add_skill(totals, rows, &main);
    }

    /// Adds a skill of a group and its minion.
    fn add_skill(&self, totals: &mut FullDpsTotals, rows: &GroupRows<'_>, main: &MainSkill<'_>) {
        let slot = rows.group.slot.as_deref();
        if is_living_lightning_skill(main, self.triggers.data)
            && !self
                .triggers
                .can_trigger_living_bolt(main, rows.index, slot)
        {
            return;
        }
        let trigger = self.triggers.resolve(main, slot);
        let effect = trigger.as_ref().and_then(Trigger::effect);
        let summary = self.evaluate(main, slot, effect);
        // A trigger replaces the name that The Saviour sets before (`CalcTriggers.lua`).
        let trigger_name = effect
            .map(TriggerEffect::name)
            .or_else(|| summary.triggered_by_savior.then_some(SAVIOR));
        let minion = self.minion(main, slot);
        let skill_name = active_skill_display_name(main.skill, minion.as_ref());
        if let Some(minion) = &minion {
            let part = (
                skill_name.as_str(),
                trigger_name,
                Some(minion.label.as_str()),
            );
            totals.add(part, rows.row(&minion.label, main.gem), &minion.summary);
        }
        if minion.is_some() && !summary.deals_damage() {
            totals.cull = totals.cull.max(summary.cull_multiplier);
        } else {
            let counted_once = minion.is_some() && counts_once(self.triggers.env, main);
            // The minion skill is the part name (`CalcPerform.lua:1282`). When the minion deals
            // damage, the player row shows `infoMessage2` if the skill has one
            // (`Calcs.lua:377-391`).
            let skill_part = match &minion {
                Some(minion) if counted_once && minion.summary.total_dps > 0.0 => {
                    Some("Skill Damage")
                }
                minion => minion.as_ref().map(|minion| minion.skill_name.as_str()),
            };
            let mut row = rows.row(&skill_name, main.gem);
            if counted_once {
                row.count = 1.0;
            }
            totals.add((&skill_name, trigger_name, skill_part), row, &summary);
        }
    }

    /// The minion that a skill summons (`Calcs.lua:364-382`).
    fn minion(&self, main: &MainSkill<'_>, slot: Option<&str>) -> Option<FullDpsMinion> {
        let ctx = &self.triggers;
        let mut minion = Minion::new(
            (ctx.env, self.level_env),
            main,
            main.gem,
            slot,
            ctx.doc,
            ctx.data,
            ctx.constants,
        )?;
        minion.apply_buffs(ctx.env);
        let mut out = CalcOutput::default();
        let mut summary = calculate_minion(
            &mut minion,
            ctx.doc,
            ctx.data,
            ctx.constants,
            false,
            &mut out,
            None,
        );
        // Upstream adds minion `TotalDot` with `dotScale = 1`.
        summary.dot_can_stack = false;
        Some(FullDpsMinion {
            minion_name: minion.kind.def.name.clone(),
            label: minion.label(),
            skill_name: minion.skill_name().to_owned(),
            summary,
        })
    }
}

/// Display name of an active skill in Full DPS (`calcs.getActiveSkillDisplayName`,
/// `CalcActiveSkill.lua:265-281`).
fn active_skill_display_name(
    skill: &pob_data_gen::game_data::SkillDef,
    minion: Option<&FullDpsMinion>,
) -> String {
    if let Some(minion) = minion {
        if skill.name.starts_with("Companion:") {
            return format!("Companion: {}", minion.minion_name);
        }
        if skill.name.starts_with("Spectre:") {
            return format!("Spectre: {}", minion.minion_name);
        }
    }
    skill.display_name()
}

/// Whether the hits of Absolution count once for all its minions, with the config option
/// "Absolution: Count skill damage once" (`Calcs.lua:377-381`).
fn counts_once(env: &Env, main: &MainSkill<'_>) -> bool {
    main.skill.name == "Absolution"
        && env.db.flag(
            &["Condition:AbsolutionSkillDamageCountedOnce"],
            &EvalConfig::default(),
        )
}
