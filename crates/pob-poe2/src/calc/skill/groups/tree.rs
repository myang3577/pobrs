//! Socket groups of the skills that passive nodes grant.

use pob_core::build_xml::{BuildDocument, SkillGroup};
use pob_data_gen::game_data::{GameDataBundle, GemDef, SkillDef, SkillOrigin};
use pob_data_gen::tree::PassiveTreeData;

use super::{GrantedGroups, active_set_index, grant_first_gem, has_first_skill};
use crate::calc::setup::Env;
use crate::calc::skill::granted_skill_level;

/// A skill that an allocated passive node grants.
pub(super) struct TreeSkill<'a> {
    source: String,
    gem: &'a GemDef,
    skill: &'a SkillDef,
    level: u32,
}

impl TreeSkill<'_> {
    fn is_first_gem_of(&self, group: &SkillGroup) -> bool {
        has_first_skill(group, &self.skill.id)
    }
}

impl GrantedGroups {
    /// The group of `skill`: its own group, or a plain group with the skill at the same level,
    /// which takes over the own group (`CalcSetup.lua:1934-1972`).
    fn tree_group_of(&mut self, skill: &TreeSkill<'_>) -> usize {
        let own = self.groups.iter().rposition(|group| {
            group.source.as_deref() == Some(skill.source.as_str()) && skill.is_first_gem_of(group)
        });
        let legacy = (skill.skill.origin == SkillOrigin::Passive)
            .then(|| {
                let plain = |(group, taken): (&SkillGroup, &bool)| {
                    !taken
                        && group.source.is_none()
                        && skill.is_first_gem_of(group)
                        && group.gems[0].level == Some(skill.level)
                };
                self.groups.iter().zip(&self.granted).position(plain)
            })
            .flatten();
        match (own, legacy) {
            (Some(own), Some(legacy)) => self.merge(own, legacy),
            (Some(index), None) | (None, Some(index)) => index,
            (None, None) => self.push_group(),
        }
    }

    /// Gives each skill of `skills` its group (`CalcSetup.lua:1904-2025`).
    pub(super) fn grant_tree_skills(&mut self, skills: &[TreeSkill<'_>]) {
        for skill in skills {
            let index = self.tree_group_of(skill);
            self.granted[index] = true;
            let group = &mut self.groups[index];
            group.source = Some(skill.source.clone());
            group.slot = None;
            grant_first_gem(group, &skill.skill.id, &skill.gem.name, skill.level);
        }
    }
}

/// The skills that the allocated passive nodes of `env` grant (`Grants Skill: <name>`), such as
/// the Virtuous Barrier of the Gemling Legionnaire.
pub(super) fn tree_skills<'a>(
    env: &Env<'_>,
    tree: &PassiveTreeData,
    data: &'a GameDataBundle,
) -> Vec<TreeSkill<'a>> {
    env.allocated_nodes
        .iter()
        .filter_map(|id| tree.node(*id).map(|node| (*id, node)))
        .flat_map(|(id, node)| node.stats.iter().map(move |line| (id, line)))
        .filter_map(|(id, line)| {
            let gem = data.gem_by_name(line.strip_prefix("Grants Skill: ")?)?;
            let skill = data.skill_for_gem(gem)?;
            let level = granted_skill_level(skill, gem.natural_max_level, |requirement| {
                requirement <= env.level
            });
            Some(TreeSkill {
                source: format!("Tree:{id}"),
                gem,
                skill,
                level,
            })
        })
        .collect()
}

/// Returns `doc` with one socket group for each skill that an allocated passive node grants.
/// `None` when no group changes.
///
/// A `Tree:<node id>` group of the build keeps its settings and the gems after its first gem
/// (`CalcSetup.lua:1904-2025`). The groups of other nodes are removed, and the number of the main
/// group follows its group (`CalcSetup.lua:2133-2152`).
pub(in crate::calc) fn with_tree_groups(
    doc: &BuildDocument,
    env: &Env<'_>,
    tree: &PassiveTreeData,
    data: &GameDataBundle,
) -> Option<BuildDocument> {
    let set_index = active_set_index(doc)?;
    let skills = tree_skills(env, tree, data);
    if skills.is_empty() && !doc.skill_sets[set_index].groups.iter().any(is_tree_group) {
        return None;
    }
    let mut list = GrantedGroups::new(doc, set_index);
    list.grant_tree_skills(&skills);
    list.remove_unmarked(is_tree_group);
    list.into_doc(doc, set_index)
}

fn is_tree_group(group: &SkillGroup) -> bool {
    let source = group.source.as_deref();
    source.is_some_and(|source| source.starts_with("Tree:"))
}
