//! Socket groups of the skills that passive nodes grant.

use pob_core::build_xml::{BuildDocument, SkillGroup};
use pob_data_gen::game_data::{GameDataBundle, GemDef, SkillDef, SkillOrigin};
use pob_data_gen::tree::PassiveTreeData;

use super::{
    active_set_index, grant_first_gem, has_first_skill, main_group_index, same_granted_gem,
};
use crate::calc::setup::Env;
use crate::calc::skill::granted_skill_level;

/// A skill that an allocated passive node grants.
struct TreeSkill<'a> {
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

/// The groups of the active skill set while the skills of the tree get their groups.
struct TreeGroups {
    groups: Vec<SkillGroup>,
    /// Whether a skill of the tree has each group.
    granted: Vec<bool>,
    /// Index of the main group. `None` after its removal.
    main: Option<usize>,
}

impl TreeGroups {
    /// The group of `skill`: its own group, or a plain group with the skill at the same level,
    /// which takes over the own group (`CalcSetup.lua:1934-1972`).
    fn group_of(&mut self, skill: &TreeSkill<'_>) -> usize {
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
            (Some(own), Some(legacy)) => {
                let extra: Vec<_> = self.groups[own].gems.iter().skip(1).cloned().collect();
                for gem in extra {
                    let target = &mut self.groups[legacy];
                    if !target
                        .gems
                        .iter()
                        .any(|other| same_granted_gem(other, &gem))
                    {
                        target.gems.push(gem);
                    }
                }
                self.remove(own, Some(legacy));
                legacy - usize::from(own < legacy)
            }
            (Some(index), None) | (None, Some(index)) => index,
            (None, None) => {
                self.groups.push(SkillGroup {
                    enabled: true,
                    main_active_skill: 1,
                    main_active_skill_calcs: 1,
                    ..SkillGroup::default()
                });
                self.granted.push(false);
                self.groups.len() - 1
            }
        }
    }

    /// Removes the group at `index`. The main group moves to `merged_into` when it is that group.
    fn remove(&mut self, index: usize, merged_into: Option<usize>) {
        let shifted = |other: usize| other - usize::from(other > index);
        self.main = match self.main {
            Some(main) if main == index => merged_into.map(shifted),
            main => main.map(shifted),
        };
        self.groups.remove(index);
        self.granted.remove(index);
    }
}

/// Returns `doc` with one socket group for each skill that an allocated passive node grants
/// (`Grants Skill: <name>`), such as the Virtuous Barrier of the Gemling Legionnaire. `None` when
/// no group changes.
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
    let skills: Vec<_> = env
        .allocated_nodes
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
        .collect();
    let saved = &doc.skill_sets[set_index].groups;
    if skills.is_empty() && !saved.iter().any(is_tree_group) {
        return None;
    }
    let mut list = TreeGroups {
        groups: saved.clone(),
        granted: vec![false; saved.len()],
        main: main_group_index(doc),
    };
    for skill in &skills {
        let index = list.group_of(skill);
        list.granted[index] = true;
        let group = &mut list.groups[index];
        group.source = Some(skill.source.clone());
        group.slot = None;
        grant_first_gem(group, &skill.skill.id, &skill.gem.name, skill.level);
    }
    for index in (0..list.groups.len()).rev() {
        if is_tree_group(&list.groups[index]) && !list.granted[index] {
            list.remove(index, None);
        }
    }
    if list.groups == *saved {
        return None;
    }
    let mut doc = doc.clone();
    doc.skill_sets[set_index].groups = list.groups;
    if let Some(number) = list.main.and_then(|main| u32::try_from(main + 1).ok()) {
        doc.meta.main_socket_group = number;
    }
    Some(doc)
}

fn is_tree_group(group: &SkillGroup) -> bool {
    let source = group.source.as_deref();
    source.is_some_and(|source| source.starts_with("Tree:"))
}
