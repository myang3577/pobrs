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
/// (`CalcSetup.lua:1904-2025`). The groups of other nodes are removed, and the number of the main
/// group follows its group (`CalcSetup.lua:2133-2152`).
pub(in crate::calc) fn with_tree_groups(
    doc: &BuildDocument,
    env: &Env<'_>,
    tree: &PassiveTreeData,
    data: &GameDataBundle,
) -> Option<BuildDocument> {
    let set_index = active_set_index(doc)?;
    let main = main_group_index(doc);
    let mut lines = env
        .allocated_nodes
        .iter()
        .filter_map(|id| tree.node(*id).map(|node| (*id, node)))
        .flat_map(|(id, node)| node.stats.iter().map(move |line| (id, line)))
        .filter_map(|(id, line)| Some((id, line.strip_prefix("Grants Skill: ")?)))
        .peekable();
    let saved = &doc.skill_sets[set_index].groups;
    if lines.peek().is_none() && !saved.iter().any(is_tree_group) {
        return None;
    }
    let mut groups = saved.clone();
    let mut granted = vec![false; groups.len()];
    for (id, name) in lines {
        let gem = data.gem_by_name(name);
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
    let kept: Vec<bool> = groups
        .iter()
        .zip(granted)
        .map(|(group, granted)| granted || !is_tree_group(group))
        .collect();
    let main_number = main
        .filter(|&main| kept.get(main) == Some(&true))
        .map(|main| kept[..main].iter().filter(|kept| **kept).count() + 1);
    let mut kept = kept.into_iter();
    groups.retain(|_| kept.next().unwrap_or(true));
    if groups == doc.skill_sets[set_index].groups {
        return None;
    }
    let mut doc = doc.clone();
    doc.skill_sets[set_index].groups = groups;
    if let Some(number) = main_number.and_then(|number| u32::try_from(number).ok()) {
        doc.meta.main_socket_group = number;
    }
    Some(doc)
}

fn is_tree_group(group: &SkillGroup) -> bool {
    let source = group.source.as_deref();
    source.is_some_and(|source| source.starts_with("Tree:"))
}
