//! Passives named by the shown modifiers of items and runes.

use pob_build::GameData;
use pob_build::trade::added_notable;
use pob_data_gen::tree::{NodeKind, TreeNode};

use crate::database::details::added_passives::effect;
use crate::database::{DetailSection, EffectGroup, EntryEffect, SectionBody};

/// A keystone can be the entire modifier or the subject of a condition.
fn names_keystone(line: &str, name: &str) -> bool {
    const BEFORE: [&str; 6] = [
        "Adds ",
        "have ",
        "Grants ",
        "gain ",
        "Cannot be used with ",
        "in radius of ",
    ];
    const AFTER: [&str; 5] = [" while ", " if ", " during ", " for ", " can be "];
    line.match_indices(name).any(|(at, _)| {
        let prefix = &line[..at];
        let suffix = &line[at + name.len()..];
        (prefix.is_empty() || BEFORE.iter().any(|part| prefix.ends_with(part)))
            && (suffix.is_empty() || AFTER.iter().any(|part| suffix.starts_with(part)))
    })
}

fn names_node(line: &str, node: &TreeNode) -> bool {
    if node.name.is_empty() {
        return false;
    }
    if let Some(name) = line.strip_prefix("Allocates ") {
        if let Some((name, other)) = name.split_once(" if you have the matching modifier on ") {
            return matches!(other, "Forbidden Flame" | "Forbidden Flesh")
                && node.ascendancy_name.is_some()
                && node.name == name;
        }
        return matches!(node.kind, NodeKind::Notable | NodeKind::Keystone)
            && node.ascendancy_name.is_none()
            && node.name == name;
    }
    node.kind == NodeKind::Keystone && names_keystone(line, &node.name)
}

pub(in crate::database) fn section<'a>(
    game_data: &GameData,
    lines: impl Iterator<Item = &'a str>,
) -> Option<DetailSection> {
    let mut rows: Vec<EntryEffect> = Vec::new();
    for line in lines {
        let nodes = game_data
            .tree
            .nodes
            .iter()
            .filter(|node| names_node(line, node));
        let added = line
            .starts_with("1 Added Passive Skill is ")
            .then(|| added_notable(game_data.game, &game_data.tree, line))
            .flatten();
        for node in added.into_iter().chain(nodes) {
            if node.stats.is_empty() {
                continue;
            }
            let row = effect(node);
            if !rows
                .iter()
                .any(|known| known.entry.name == row.entry.name && known.effects == row.effects)
            {
                rows.push(row);
            }
        }
    }
    (!rows.is_empty()).then(|| DetailSection {
        title: "Passive skills".to_owned(),
        body: SectionBody::Effects {
            note: None,
            groups: vec![EffectGroup {
                title: String::new(),
                rows,
            }],
        },
    })
}
