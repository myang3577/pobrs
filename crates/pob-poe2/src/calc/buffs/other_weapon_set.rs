//! Buffs of the skills that belong to the weapon set that is not in use.

use pob_core::build_xml::{BuildDocument, SkillGroup};
use pob_data_gen::constants::GameConstantsBundle;
use pob_data_gen::game_data::GameDataBundle;
use pob_data_gen::tree::PassiveTreeData;

use super::{BuffCollector, BuffEnvs, collect_group};
use crate::calc::config;
use crate::calc::items;
use crate::calc::setup::{self, Env};
use crate::calc::skill;

/// Collects the buffs of the groups that belong to the weapon set that is not in use. Only the
/// gem level bonus comes from the environment of that set; upstream also builds the whole skill
/// there (`CalcSetup.lua:2482-2505`), so its buff effect and weapon-dependent skill modifiers
/// come from that set too. Here they still come from the active set.
pub(super) fn collect(
    env: &Env,
    doc: &BuildDocument,
    tree: &PassiveTreeData,
    data: &GameDataBundle,
    constants: Option<&GameConstantsBundle>,
    collector: &mut BuffCollector,
) {
    let Some(set) = skill::active_skill_set(doc) else {
        return;
    };
    let second_set =
        setup::active_item_set(doc).is_some_and(|item_set| item_set.use_second_weapon_set);
    let groups: Vec<&SkillGroup> = set
        .groups
        .iter()
        .filter(|group| {
            group.enabled
                && group.slot.as_deref().is_some_and(|slot| {
                    slot.starts_with("Weapon") && !items::slot_in_use(slot, second_set)
                })
        })
        .collect();
    if groups.is_empty() {
        return;
    }
    let mut other_doc = doc.clone();
    if let Some(item_set) = other_doc
        .item_sets
        .iter_mut()
        .find(|item_set| item_set.id == doc.active_item_set)
    {
        item_set.use_second_weapon_set = !second_set;
    }
    let mut other_env = setup::build_env(&other_doc, tree, data, constants);
    config::apply_consumable_buffs(&mut other_env);
    let envs = BuffEnvs {
        apply: env,
        level: &other_env,
    };
    for group in groups {
        collect_group(envs, group, data, constants, collector);
    }
}
