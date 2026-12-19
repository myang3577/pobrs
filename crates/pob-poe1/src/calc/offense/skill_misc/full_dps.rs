//! `FullDPS` and `FullDotDPS` across the skills included in Full DPS, with the minions of
//! summoning skills (`Calcs.lua:176-330`).

use crate::calc::offense::skill::groups::skill_groups;
use pob_core::build_xml::SkillCount;
use pob_core::mod_db::{EvalConfig, ModStore};
use pob_core::{FullDpsPart, FullDpsSkillRow};

use super::super::ailments::AilmentSummary;
use super::super::dot::{DOT_DPS_CAP, ground_dots};
use super::super::skill::MainSkill;
use super::super::skill::minions::Minion;
use super::super::skill::player::Player;
use super::super::{calculate_skill, seed_offense_pools, summon_rate};
use super::totems::FullDpsTotems;
use crate::calc::output::Poe1CalcOutput;
use crate::calc::setup::Env;

/// Names of the effects of [`FullDpsSums::best_dot`].
const BEST_DOTS: [&str; 5] = [
    "Best Bleed DPS",
    "Best Ignite DPS",
    "Best Burning Ground DPS",
    "Best Caustic Ground DPS",
    "Corrupting Blood DPS",
];

/// Running sums of hit, stacking, and best-of damage over time.
#[derive(Default)]
struct FullDpsSums {
    hit: f64,
    poison: f64,
    impale: f64,
    dot: f64,
    decay: f64,
    best_dot: [(f64, usize); 5],
    /// Best effect and its index in `parts`, which names the source of the Full DPS row.
    best_part_dot: [(f64, usize); 5],
    rows: Vec<SkillDamage>,
    parts: Vec<FullDpsPart>,
    max_cull: f64,
}

struct SkillDamage {
    row: FullDpsSkillRow,
    poison: f64,
}

impl FullDpsSums {
    /// Adds `count` copies of the skill `name` with the trigger `trigger` and the line
    /// `skill_part` under its row. `dot_count` copies of its `TotalDot` stack.
    fn add(
        &mut self,
        (name, hit_dps, trigger, skill_part): (&str, f64, Option<&str>, Option<&str>),
        summary: &AilmentSummary,
        ground: [f64; 3],
        counts: [f64; 2],
        row_index: usize,
    ) {
        let [count, dot_count] = counts;
        let hit_dps = hit_dps.max(0.0);
        self.hit += hit_dps * count;
        let part_index = self.parts.len();
        let part = FullDpsPart::skill(name, count, hit_dps).triggered_by(trigger);
        self.parts.push(part.with_skill_part(skill_part));
        let poison = summary.total_poison_dps * count;
        self.poison += poison;
        self.impale += summary.impale_dps * count;
        let dot = summary.total_dot * dot_count + summary.decay_dps;
        self.dot += dot;
        self.decay += summary.decay_dps;
        self.max_cull = self.max_cull.max(summary.cull_multiplier);
        let row = &mut self.rows[row_index];
        row.row.hit_dps += (hit_dps + summary.impale_dps) * count;
        row.row.dot_dps += dot;
        row.poison += poison;
        let best_dots = [summary.bleed_dps, summary.ignite_dps]
            .into_iter()
            .chain(ground);
        for ((best, best_part), value) in self
            .best_dot
            .iter_mut()
            .zip(&mut self.best_part_dot)
            .zip(best_dots)
        {
            FullDpsSkillRow::track_best_dot(best, value, row_index);
            FullDpsSkillRow::track_best_dot(best_part, value, part_index);
        }
    }

    /// Records the aggregate and distributes non-stacking damage to its source.
    fn finish(self, out: &mut Poe1CalcOutput) {
        let best: f64 = self.best_dot.iter().map(|(dps, _)| dps).sum();
        let capped_poison = self.poison.min(DOT_DPS_CAP);
        let total_dot = (self.dot + capped_poison + best).min(DOT_DPS_CAP);
        let poison_scale = if self.poison > DOT_DPS_CAP {
            capped_poison / self.poison
        } else {
            1.0
        };
        let cull = self.max_cull.max(1.0);
        let full_dps = (self.hit + self.impale + total_dot) * cull;
        let mut rows: Vec<_> = self
            .rows
            .into_iter()
            .map(|SkillDamage { mut row, poison }| {
                if poison.is_finite() {
                    row.dot_dps += poison * poison_scale;
                }
                row
            })
            .collect();
        out.full_dps_parts = FullDpsPart::list(
            self.parts,
            (&BEST_DOTS, &self.best_part_dot),
            &[
                ("Full Poison DPS", capped_poison),
                ("Full Impale DPS", self.impale),
                ("Full Decay DPS", self.decay),
                ("Full DoT DPS", self.dot - self.decay),
                ("Full Culling DPS", full_dps * (1.0 - 1.0 / cull)),
            ],
        );
        FullDpsSkillRow::finish(&mut rows, &self.best_dot, total_dot, cull, full_dps);
        out.set("FullDPS", full_dps);
        out.set("FullDotDPS", total_dot);
        out.full_dps_skills = rows;
    }
}

/// Records Full DPS and its skill contributions from enabled groups included in Full DPS.
pub(in super::super) fn calculate(env: &mut Env<'_>, out: &mut Poe1CalcOutput) {
    let mut sums = FullDpsSums::default();
    let mut totems = FullDpsTotems::new(env);
    let doc = env.doc;
    for (index, group) in skill_groups(doc).filter(|(_, group)| group.include_in_full_dps) {
        let skills = MainSkill::resolve_group_all(env, group);
        let Some((first, _)) = skills.first() else {
            continue;
        };
        let label = FullDpsSkillRow::group_label(group, &first.skill.name);
        for effects in
            skills.chunk_by(|(left, _), (right, _)| left.gem_index() == right.gem_index())
        {
            let mut choice = full_dps_minion_choice(env, effects);
            for (skill, count) in effects {
                if let Some(totems) = &mut totems {
                    totems.apply(env, skill);
                }
                let store = env.full_dps_player_store();
                let player = Player::new(env, &store, out);
                let selected = skill.minion_choice(env, choice);
                choice = selected.or(choice);
                add_skill(
                    env,
                    &player,
                    (skill, selected),
                    (index, label, count.get()),
                    &mut sums,
                    out,
                );
            }
        }
    }
    if let Some(totems) = totems {
        totems.restore(env);
    }
    sums.finish(out);
}

/// `CalcActiveSkill.lua` writes the choice to `srcInstance.skillMinion`, which the effects of one
/// gem share. The Full DPS setup starts with the choice left by the main setup.
fn full_dps_minion_choice<'a>(
    env: &Env<'a>,
    effects: &[(MainSkill<'a>, SkillCount)],
) -> Option<&'a str> {
    let mut choice = effects.first()?.0.saved_minion_choice();
    if effects.len() > 1 {
        for (skill, _) in effects {
            choice = skill.minion_choice(env, choice).or(choice);
        }
    }
    choice
}

fn add_skill(
    env: &Env<'_>,
    player: &Player<'_>,
    (skill, minion_choice): (&MainSkill<'_>, Option<&str>),
    (index, label, count): (usize, &str, f64),
    sums: &mut FullDpsSums,
    out: &Poe1CalcOutput,
) {
    let mut scratch = Poe1CalcOutput::default();
    seed_offense_pools(&mut scratch, out);
    let (total_dps, summary, mirage) = calculate_skill(env, player, skill, &mut scratch);
    let rate = summon_rate(&scratch);
    let trigger = scratch.trigger_name.as_deref();
    let minion = add_minion(
        env,
        player,
        (skill, minion_choice),
        (index, label, count, rate, trigger),
        sums,
    );
    let counted_once = minion.is_some() && counts_once(env, skill);
    let count = if counted_once { 1.0 } else { count };
    // The minion skill replaces the part name. When the minion deals damage, the player row
    // shows `infoMessage2` before it (`Calcs.lua:218,262`, `CalcPerform.lua:1325`): "Skill
    // Damage" replaces the message of the trigger.
    let part_name = minion
        .as_ref()
        .map_or(skill.part_name(), |m| Some(&m.skill_name));
    let info_message = if counted_once {
        Some("Skill Damage")
    } else {
        scratch
            .assumes_self_cast
            .then_some("DPS reported assuming Self-Cast")
    };
    let player_part = match &minion {
        Some(m) if m.deals_damage => info_message.or(part_name),
        _ => part_name,
    };
    let row_index = sums.rows.len();
    sums.rows.push(SkillDamage {
        row: FullDpsSkillRow::new(index, label, &skill.skill.name, count),
        poison: 0.0,
    });
    let dot_count = if summary.dot_can_stack { count } else { 1.0 };
    let dots = ground_dots(&scratch);
    sums.add(
        (&skill.skill.name, total_dps, trigger, player_part),
        &summary,
        dots,
        [count, dot_count],
        row_index,
    );
    if let Some(m) = mirage {
        let m_count = m.count * count;
        let m_dot = m.dot_count(&summary, m_count);
        sums.add(
            (
                &format!("{} (Mirage)", skill.skill.name),
                m.total_dps,
                None,
                part_name,
            ),
            &m.summary,
            [m.burning_ground_dps, 0.0, 0.0],
            [m_count, m_dot],
            row_index,
        );
    }
}

/// The minion of a skill in Full DPS.
struct FullDpsMinion {
    /// Name of the main skill of the minion (`skillPartName`).
    skill_name: String,
    /// Whether the minion has a `TotalDPS` above zero.
    deals_damage: bool,
}

/// Adds the minion of `skill`, when the skill summons one.
fn add_minion(
    env: &Env<'_>,
    player: &Player<'_>,
    (skill, choice): (&MainSkill<'_>, Option<&str>),
    (index, label, count, summon_rate, trigger): (usize, &str, f64, f64, Option<&str>),
    sums: &mut FullDpsSums,
) -> Option<FullDpsMinion> {
    let mut minion = Minion::with_choice(env, player.db, skill, choice)?;
    minion.apply_buffs(env);
    minion.set_summon_rate(summon_rate);
    let minion_label = minion.label();
    let row_index = sums.rows.len();
    sums.rows.push(SkillDamage {
        row: FullDpsSkillRow::new(index, label, &minion_label, count),
        poison: 0.0,
    });
    let skill_name = minion.skill_name().to_owned();
    let (_, total_dps, summary) = minion.calculate(player, false, false, None);
    // Upstream adds the minion `TotalDot` once (`Calcs.lua:207-209`).
    let hits = (
        skill.skill.name.as_str(),
        total_dps,
        trigger,
        Some(minion_label.as_str()),
    );
    sums.add(hits, &summary, [0.0; 3], [count, 1.0], row_index);
    Some(FullDpsMinion {
        skill_name,
        deals_damage: total_dps > 0.0,
    })
}

/// Whether the hits of the summoning skill itself count once for all its minions
/// (`Calcs.lua:213-219`).
fn counts_once(env: &Env<'_>, skill: &MainSkill<'_>) -> bool {
    [
        ("Absolution", "AbsolutionSkillDamageCountedOnce"),
        ("Dominating Blow", "DominatingBlowSkillDamageCountedOnce"),
        ("Holy Strike", "HolyStrikeSkillDamageCountedOnce"),
    ]
    .iter()
    .any(|(name, condition)| {
        skill.skill.name.contains(name)
            && env
                .db
                .flag(&[&format!("Condition:{condition}")], &EvalConfig::default())
    })
}

#[cfg(test)]
mod tests {
    use super::{
        AilmentSummary, DOT_DPS_CAP, FullDpsSkillRow, FullDpsSums, Poe1CalcOutput, SkillDamage,
    };

    #[test]
    fn full_dps_caps_poison_before_scaling_all_damage_over_time() -> Result<(), &'static str> {
        let mut sums = FullDpsSums::default();
        for (index, name) in ["Poison", "Ignite"].into_iter().enumerate() {
            sums.rows.push(SkillDamage {
                row: FullDpsSkillRow::new(index, name, name, 1.0),
                poison: 0.0,
            });
        }
        let poison = AilmentSummary {
            total_poison_dps: DOT_DPS_CAP,
            ..AilmentSummary::default()
        };
        let ignite = AilmentSummary {
            ignite_dps: DOT_DPS_CAP,
            ..AilmentSummary::default()
        };
        sums.add(
            ("Poison", 0.0, None, None),
            &poison,
            [0.0; 3],
            [3.0, 1.0],
            0,
        );
        sums.add(
            ("Ignite", 0.0, None, None),
            &ignite,
            [0.0; 3],
            [1.0, 1.0],
            1,
        );
        let mut out = Poe1CalcOutput::default();
        sums.finish(&mut out);
        let [poison, ignite] = out.full_dps_skills.as_slice() else {
            return Err("expected poison and ignite rows");
        };
        assert!((out.stat("FullDotDPS") - DOT_DPS_CAP).abs() < 1e-6);
        for row in [poison, ignite] {
            assert!((row.dot_dps - DOT_DPS_CAP / 2.0).abs() < 1e-6);
            assert!((row.share_percent - 50.0).abs() < 1e-6);
        }
        Ok(())
    }
}
