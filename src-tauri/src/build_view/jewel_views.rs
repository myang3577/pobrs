//! Jewel sockets of the active tree spec and the jewels that can go into them.

use std::collections::BTreeSet;

use pob_core::build_xml::{BuildDocument, RawItem};
use pob_data_gen::tree::{NodeKind, PassiveTreeData};
use serde::Serialize;

use super::{active_tree_spec, item_title};

/// Name of a socket that the tree data does not list, such as a cluster jewel socket.
const UNKNOWN_SOCKET_NAME: &str = "Jewel Socket";

/// Jewel base types whose name does not end with `Jewel`.
const PLAIN_JEWEL_BASES: [&str; 4] = ["Ruby", "Emerald", "Sapphire", "Diamond"];

/// A jewel socket of the active tree spec and the item in it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TreeJewelSocketView {
    /// Passive node ID of the socket.
    pub node_id: u32,
    /// Display name of the socket node.
    pub node_name: String,
    /// ID of the socketed item.
    pub item_id: Option<u32>,
    /// Title of the socketed item.
    pub item_title: Option<String>,
}

/// A jewel item of the build.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct JewelItemView {
    /// Item ID.
    pub id: u32,
    /// Name and base lines of the item.
    pub title: String,
    /// Raw item text.
    pub raw: String,
}

/// Whether the raw item text is a jewel. Reads the item class, then the name and base lines.
fn is_jewel_text(text: &str) -> bool {
    let header = || {
        text.lines()
            .map(str::trim)
            .take_while(|line| *line != "--------")
    };
    let class_is_jewel = header().any(|line| {
        line.strip_prefix("Item Class:")
            .is_some_and(|class| class.contains("Jewel"))
    });
    class_is_jewel
        || header().any(|line| {
            line.ends_with(" Jewel")
                || line.ends_with(" Jewels")
                || PLAIN_JEWEL_BASES.contains(&line)
                || line.starts_with("Time-Lost ")
        })
}

fn item_by_id(doc: &BuildDocument, id: u32) -> Option<&RawItem> {
    doc.items.iter().find(|item| item.id == id)
}

/// Jewel items of the build in file order.
pub(super) fn jewel_items(doc: &BuildDocument) -> Vec<JewelItemView> {
    doc.items
        .iter()
        .filter(|item| is_jewel_text(&item.text))
        .map(|item| JewelItemView {
            id: item.id,
            title: item_title(&item.text),
            raw: item.text.clone(),
        })
        .collect()
}

/// Allocated jewel sockets of the active spec, sorted by node ID.
///
/// Without tree data, or for nodes that the tree does not list, only nodes that already hold a
/// jewel are known as sockets.
pub(super) fn jewel_sockets(
    doc: &BuildDocument,
    tree: Option<&PassiveTreeData>,
) -> Vec<TreeJewelSocketView> {
    let Some(spec) = active_tree_spec(doc) else {
        return Vec::new();
    };
    let tree_node = |id: u32| tree.and_then(|tree| tree.node(id));
    let allocated_sockets = spec
        .nodes
        .iter()
        .copied()
        .filter(|&id| tree_node(id).is_some_and(|node| node.kind == NodeKind::JewelSocket));
    let node_ids: BTreeSet<u32> = allocated_sockets
        .chain(spec.sockets.keys().copied())
        .collect();
    node_ids
        .into_iter()
        .map(|node_id| {
            let item = spec
                .sockets
                .get(&node_id)
                .and_then(|&id| item_by_id(doc, id));
            TreeJewelSocketView {
                node_id,
                node_name: tree_node(node_id)
                    .map_or_else(|| UNKNOWN_SOCKET_NAME.to_owned(), |node| node.name.clone()),
                item_id: spec.sockets.get(&node_id).copied(),
                item_title: item.map(|item| item_title(&item.text)),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_jewels_from_class_and_base_lines() {
        assert!(is_jewel_text(
            "Rarity: RARE\nBrood Eye\nCobalt Jewel\n--------\n+1"
        ));
        assert!(is_jewel_text(
            "Item Class: Jewels\nRarity: RARE\nMind Gem\nRuby"
        ));
        assert!(is_jewel_text("Rarity: UNIQUE\nX\nTime-Lost Diamond"));
        assert!(!is_jewel_text(
            "Rarity: RARE\nDoom Bite\nSteel Ring\n--------\n+1 Jewel"
        ));
    }
}
