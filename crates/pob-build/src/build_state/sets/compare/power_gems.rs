//! The socket group and support gem rows of the compare power report (`CompareTab.lua`,
//! "Skill Gems" and "Support Gems").

use std::collections::HashSet;

use pob_core::build_xml::{BuildDocument, SkillGroup};
use pob_data_gen::game_data::GameDataBundle;

use super::power::{Change, ChangeKind, ComparePowerCategories};
use super::power_rows::{ComparePowerCategory, group_label, group_signature, support_name};
use crate::build_state::edit::active_skill_set_ref;
use crate::build_state::gems::main_group_index;

/// The socket groups and the support gems of the main skill that only the compared build has.
pub(super) fn gem_changes(
    data: &GameDataBundle,
    primary: &BuildDocument,
    compared: &BuildDocument,
    categories: ComparePowerCategories,
) -> Vec<Change> {
    let mut changes = Vec::new();
    let groups = |doc: &BuildDocument| {
        active_skill_set_ref(doc).map_or_else(Vec::new, |set| set.groups.clone())
    };
    let (own, other) = (groups(primary), groups(compared));
    if categories.skill_gems {
        let signatures: HashSet<String> = own
            .iter()
            .map(|group| group_signature(data, group))
            .collect();
        for group in &other {
            let signature = group_signature(data, group);
            if signature.is_empty() || signatures.contains(&signature) {
                continue;
            }
            changes.push(Change {
                category: ComparePowerCategory::SkillGem,
                name: group_label(data, group),
                kind: ChangeKind::Group(Box::new(group.clone())),
                points: None,
                node_id: None,
                item_id: None,
                rarity: None,
            });
        }
    }
    let main =
        |doc: &BuildDocument, groups: &[SkillGroup]| groups.get(main_group_index(doc)).cloned();
    let (Some(own_main), Some(other_main)) = (main(primary, &own), main(compared, &other)) else {
        return changes;
    };
    if !categories.support_gems {
        return changes;
    }
    let own_supports: HashSet<String> = own_main
        .gems
        .iter()
        .filter_map(|gem| support_name(data, gem))
        .collect();
    for gem in &other_main.gems {
        let Some(name) = support_name(data, gem) else {
            continue;
        };
        if own_supports.contains(&name) {
            continue;
        }
        changes.push(Change {
            category: ComparePowerCategory::SupportGem,
            name,
            kind: ChangeKind::Support(Box::new(gem.clone())),
            points: None,
            node_id: None,
            item_id: None,
            rarity: None,
        });
    }
    changes
}
