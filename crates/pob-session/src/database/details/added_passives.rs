//! The passives that modifiers add to the tree, such as the notables of a cluster jewel.

use std::collections::BTreeMap;

use pob_build::trade::added_notable;
use pob_build::{AffixGroupOption, GameData};
use pob_data_gen::tree::TreeNode;

use super::{EntryEffect, EntryLink, TextBlock};
use crate::database::{DatabaseCategory, EntryId};

/// The passive that each of `groups` adds, with its stats, by the ID of the first tier.
pub(super) fn added_passives(
    game_data: &GameData,
    groups: &[AffixGroupOption],
) -> BTreeMap<String, EntryEffect> {
    let passive = |group: &AffixGroupOption| {
        let node = added_notable(game_data.game, &game_data.tree, &group.display_label)?;
        Some((group.tiers.first()?.id.clone(), effect(node)))
    };
    groups.iter().filter_map(passive).collect()
}

/// The stats of the passive and the link to its card.
pub(in crate::database) fn effect(node: &TreeNode) -> EntryEffect {
    let entry = EntryLink {
        id: EntryId {
            category: DatabaseCategory::Passives,
            key: node.id.to_string(),
        },
        name: node.name.clone(),
    };
    let effects = vec![TextBlock {
        heading: None,
        lines: node.stats.clone(),
    }];
    EntryEffect { entry, effects }
}
