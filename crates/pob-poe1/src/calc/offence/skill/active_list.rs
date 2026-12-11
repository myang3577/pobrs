//! Ordered active-skill list for a `PoE` 1 socket group.

use pob_core::build_xml::{GemSpec, SkillGroup};
use pob_data_gen::game_data::{GameDataBundle, SkillDef};

use super::super::super::buffs::gems;

fn group_active_skills_indexed<'a>(
    data: &'a GameDataBundle,
    group: &'a SkillGroup,
) -> impl Iterator<Item = (usize, &'a GemSpec, &'a SkillDef)> {
    group
        .gems
        .iter()
        .enumerate()
        .filter(|(_, spec)| spec.enabled)
        .flat_map(move |(gem_index, spec)| {
            // A gem can grant two active skills, such as Frozen Legion and Frozen Sweep.
            gems::resolve_gem_skills(data, spec)
                .into_iter()
                .filter(|&(skill, global)| {
                    !skill.is_support && (global || !gems::has_global_effect(skill))
                })
                .map(move |(skill, _)| (gem_index, spec, skill))
        })
}

/// Returns the enabled active skills of `group` in `main_active_skill` index order.
pub(in crate::calc) fn group_active_skills<'a>(
    data: &'a GameDataBundle,
    group: &'a SkillGroup,
) -> Vec<(&'a GemSpec, &'a SkillDef)> {
    group_active_skills_indexed(data, group)
        .map(|(_, spec, skill)| (spec, skill))
        .collect()
}

/// Returns each enabled active skill of `group` with the index of its gem, in `main_active_skill`
/// index order.
#[must_use]
pub fn group_active_skill_entries<'a>(
    data: &'a GameDataBundle,
    group: &'a SkillGroup,
) -> Vec<(usize, &'a SkillDef)> {
    group_active_skills_indexed(data, group)
        .map(|(gem_index, _, skill)| (gem_index, skill))
        .collect()
}
