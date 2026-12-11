//! Socket groups of the skills that passive nodes grant.

use pob_core::build_xml::{BuildDocument, SkillGroup};
use pob_data_gen::game_data::GameDataBundle;
use pob_data_gen::tree::PassiveTreeData;

use super::{active_set_index, grant_first_gem, main_group_index};
use crate::calc::setup::Env;
use crate::calc::skill::granted_skill_level;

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
    let mut groups = doc.skill_sets[set_index].groups.clone();
    let mut granted = vec![false; groups.len()];
    let lines = env
        .allocated_nodes
        .iter()
        .filter_map(|id| tree.node(*id).map(|node| (*id, node)))
        .flat_map(|(id, node)| node.stats.iter().map(move |line| (id, line)));
    for (id, line) in lines {
        let gem = line
            .strip_prefix("Grants Skill: ")
            .and_then(|name| data.gem_by_name(name));
        let Some((gem, skill)) = gem.and_then(|gem| Some((gem, data.skill_for_gem(gem)?))) else {
            continue;
        };
        let source = format!("Tree:{id}");
        let has_skill = |group: &SkillGroup| {
            let first = group.gems.first().and_then(|gem| gem.skill_id.as_deref());
            group.source.as_deref() == Some(&*source) && first == Some(&*skill.id)
        };
        let index = groups.iter().position(has_skill).unwrap_or_else(|| {
            groups.push(SkillGroup {
                enabled: true,
                source: Some(source),
                main_active_skill: 1,
                main_active_skill_calcs: 1,
                ..SkillGroup::default()
            });
            granted.push(false);
            groups.len() - 1
        });
        granted[index] = true;
        let level = granted_skill_level(skill, gem.natural_max_level, |requirement| {
            requirement <= env.level
        });
        grant_first_gem(&mut groups[index], &skill.id, &gem.name, level);
    }
    for (index, (group, granted)) in groups.iter_mut().zip(granted).enumerate() {
        let of_node = group
            .source
            .as_deref()
            .is_some_and(|s| s.starts_with("Tree:"));
        if of_node && !granted && Some(index) != main {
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
