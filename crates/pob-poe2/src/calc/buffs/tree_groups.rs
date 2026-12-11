//! Socket groups of the skills that passive nodes grant.

use std::collections::BTreeSet;

use pob_core::build_xml::{BuildDocument, GemSpec, SkillGroup};
use pob_data_gen::game_data::GameDataBundle;
use pob_data_gen::tree::PassiveTreeData;

use crate::calc::setup::Env;
use crate::calc::skill;

/// Socket groups of the skills that allocated passive nodes grant (`Grants Skill: <name>`),
/// such as the Gemling Legionnaire's Virtuous Barrier, and the sources of the `Tree:<node id>`
/// groups they replace.
///
/// Like `CalcSetup.lua:1880-1965`, a skill that already has a `Tree:<node id>` socket group in
/// the active skill set keeps the `enabled` state and the linked gems of that group. Only the
/// first gem is regenerated: it gets the level from the character level, no quality, and is
/// enabled, whatever the XML stores.
pub(super) fn tree_granted_groups(
    env: &Env,
    doc: &BuildDocument,
    tree: &PassiveTreeData,
    data: &GameDataBundle,
) -> (Vec<SkillGroup>, BTreeSet<String>) {
    let groups = skill::active_skill_set(doc).map_or(&[][..], |set| set.groups.as_slice());
    let mut replaced = BTreeSet::new();
    let granted = env
        .allocated_nodes
        .iter()
        .filter_map(|id| tree.node(*id).map(|node| (*id, node)))
        .flat_map(|(id, node)| node.stats.iter().map(move |line| (id, line)))
        .filter_map(|(id, line)| Some((id, line.strip_prefix("Grants Skill: ")?)))
        .filter_map(|(id, name)| Some((id, data.gem_by_name(name)?)))
        .filter_map(|(id, gem)| {
            let source = format!("Tree:{id}");
            let existing = groups.iter().find(|group| {
                group.source.as_deref() == Some(source.as_str())
                    && group.gems.first().is_some_and(|first| {
                        first.skill_id.as_deref() == Some(gem.granted_effect_id.as_str())
                    })
            });
            if let Some(group) = existing {
                replaced.insert(source.clone());
                if !group.enabled {
                    return None;
                }
            }
            let level =
                skill::granted_skill_level(data.skill_by_id(&gem.granted_effect_id)?, env.level);
            let regenerated = GemSpec {
                name_spec: gem.name.clone(),
                skill_id: Some(gem.granted_effect_id.clone()),
                gem_id: Some(gem.id.clone()),
                level: Some(level),
                quality: Some(0),
                enabled: true,
                count: 1,
                enable_global1: true,
                enable_global2: true,
                ..GemSpec::default()
            };
            let mut group = existing.cloned().unwrap_or_else(|| SkillGroup {
                enabled: true,
                source: Some(source),
                main_active_skill: 1,
                main_active_skill_calcs: 1,
                ..SkillGroup::default()
            });
            match group.gems.first_mut() {
                Some(first) => *first = regenerated,
                None => group.gems.push(regenerated),
            }
            Some(group)
        })
        .collect();
    (granted, replaced)
}
