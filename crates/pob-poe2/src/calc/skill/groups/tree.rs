//! Socket groups of the skills that passive nodes grant.

use pob_core::CalcMode;
use pob_core::build_xml::{BuildDocument, SkillGroup};
use pob_data_gen::game_data::{GameDataBundle, SkillDef, SkillOrigin};
use pob_data_gen::tree::PassiveTreeData;

use super::{GrantedGroups, active_set_index, grant_first_gem, main_group_index, with_grants};
use crate::calc::Poe2GameData;
use crate::calc::setup::{Env, passives_have_flag, weapon_sets};
use crate::calc::skill::{active_skill_set, gem_skill, granted_skill_level};

pub(super) struct TreeSkill<'a> {
    skill: &'a SkillDef,
    source: String,
    level: u32,
}

impl TreeSkill<'_> {
    fn first_gem_matches(&self, group: &SkillGroup) -> bool {
        group.gems.first().and_then(|gem| gem.skill_id.as_deref()) == Some(&self.skill.id)
    }

    fn owns_group(&self, group: &SkillGroup) -> bool {
        group.source.as_deref() == Some(&self.source)
            && group.slot.is_none()
            && self.first_gem_matches(group)
    }

    fn update(&self, group: &mut SkillGroup) {
        group.source = Some(self.source.clone());
        group.slot = None;
        grant_first_gem(group, &self.skill.id, &self.skill.name, self.level);
    }
}

fn tree_skills<'a, 'b>(
    env: &'b Env<'_>,
    tree: &'b PassiveTreeData,
    data: &'a GameDataBundle,
) -> impl Iterator<Item = TreeSkill<'a>> + use<'a, 'b> {
    let character_level = env.level;
    env.allocated_nodes
        .iter()
        .filter_map(move |id| tree.node(*id))
        .flat_map(|node| node.stats.iter().map(move |line| (node.id, line)))
        .filter_map(move |(id, line)| {
            let name = line.strip_prefix("Grants Skill: ")?;
            let gem = data.gem_by_name(name)?;
            let skill = data.skill_for_gem(gem)?;
            let level = granted_skill_level(skill, gem.natural_max_level, |requirement| {
                requirement <= character_level
            });
            Some(TreeSkill {
                skill,
                source: format!("Tree:{id}"),
                level,
            })
        })
}

/// Adopt saved passive skills before processing item grants, so merging a group can trigger a
/// recalculation of item slot supports (`CalcSetup.lua`).
pub(in crate::calc) fn with_granted_groups(
    doc: &BuildDocument,
    game: Poe2GameData<'_>,
    mode: CalcMode,
) -> Option<GrantedGroups> {
    let has_legacy = active_skill_set(doc).is_some_and(|set| {
        set.groups.iter().any(|group| {
            group.source.is_none()
                && group
                    .gems
                    .first()
                    .and_then(|gem| gem_skill(game.data, gem))
                    .is_some_and(|skill| skill.origin == SkillOrigin::Passive)
        })
    });
    let tree_skills = if has_legacy {
        let (_, env) = weapon_sets::resolve(doc, game, mode);
        tree_skills(&env, game.tree, game.data).collect()
    } else {
        Vec::new()
    };
    with_grants(
        doc,
        game.data,
        |name| passives_have_flag(doc, game, name),
        &tree_skills,
    )
}

impl GrantedGroups {
    pub(super) fn grant_tree(&mut self, skill: &TreeSkill<'_>) {
        let own = self
            .groups()
            .iter()
            .position(|group| skill.owns_group(group));
        let normalized = skill.skill.levels.last().map_or(skill.level, |level| {
            skill.level.clamp(1, level.level.max(1))
        });
        let legacy = (skill.skill.origin == SkillOrigin::Passive)
            .then(|| {
                self.groups().iter().enumerate().position(|(index, group)| {
                    group.source.is_none()
                        && !self.granted[index]
                        && skill.first_gem_matches(group)
                        && group.gems[0]
                            .level
                            .is_some_and(|level| level == skill.level || level == normalized)
                })
            })
            .flatten();
        let index = self.adopt_or_create(own, legacy);
        skill.update(&mut self.groups_mut()[index]);
    }
}

/// Returns `doc` with one socket group for each skill that an allocated passive node grants
/// (`Grants Skill: <name>`), such as the Virtuous Barrier of the Gemling Legionnaire. `None` when
/// no group changes.
///
/// A `Tree:<node id>` group of the build keeps its settings and the gems after its first gem
/// (`CalcSetup.lua:1904-2025`). The groups of other nodes are off. Upstream removes them.
pub(in crate::calc) fn with_tree_groups(
    doc: &BuildDocument,
    env: &Env<'_>,
    tree: &PassiveTreeData,
    data: &GameDataBundle,
) -> Option<BuildDocument> {
    let set_index = active_set_index(doc)?;
    let main = main_group_index(doc);
    let mut skills = tree_skills(env, tree, data).peekable();
    let saved = &doc.skill_sets[set_index].groups;
    if skills.peek().is_none() && !saved.iter().any(is_tree_group) {
        return None;
    }
    let mut groups = saved.clone();
    let mut granted = vec![false; groups.len()];
    for skill in skills {
        let index = groups
            .iter()
            .position(|group| skill.owns_group(group))
            .unwrap_or_else(|| {
                groups.push(SkillGroup {
                    enabled: true,
                    main_active_skill: 1,
                    main_active_skill_calcs: 1,
                    ..SkillGroup::default()
                });
                granted.push(false);
                groups.len() - 1
            });
        granted[index] = true;
        skill.update(&mut groups[index]);
    }
    for (index, (group, granted)) in groups.iter_mut().zip(granted).enumerate() {
        if is_tree_group(group) && !granted && Some(index) != main {
            group.enabled = false;
        }
    }
    if groups == doc.skill_sets[set_index].groups {
        return None;
    }
    let mut doc = doc.clone();
    doc.skill_sets[set_index].groups = groups;
    Some(doc)
}

fn is_tree_group(group: &SkillGroup) -> bool {
    let source = group.source.as_deref();
    source.is_some_and(|source| source.starts_with("Tree:"))
}
