//! Jewel sockets of the active tree spec and the jewels that can go into them.

use std::collections::BTreeSet;

use pob_app::is_jewel_text;
use pob_core::build_xml::{BuildDocument, RawItem};
use pob_data_gen::tree::{NodeKind, PassiveTreeData};
use serde::Serialize;

use super::{active_tree_spec, item_title};

/// Name of a socket that the tree data does not list, such as a cluster jewel socket.
const UNKNOWN_SOCKET_NAME: &str = "Jewel Socket";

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

/// Allocated jewel sockets of the active spec, sorted by node ID, as upstream `UpdateSockets`.
///
/// Without tree data, or for nodes that the tree does not list, only allocated nodes that already
/// hold a jewel are known as sockets.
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
    let allocated: BTreeSet<u32> = spec.nodes.iter().copied().collect();
    let node_ids: BTreeSet<u32> = allocated_sockets
        .chain(
            spec.sockets
                .keys()
                .copied()
                .filter(|id| allocated.contains(id)),
        )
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
    fn socket_list_skips_unallocated_nodes_that_hold_a_jewel()
    -> Result<(), Box<dyn std::error::Error>> {
        let doc = BuildDocument::parse(
            r#"<PathOfBuilding><Build level="1" className="Marauder"/>
            <Tree activeSpec="1"><Spec classId="1" nodes="3,4">
              <Sockets><Socket nodeId="3" itemId="1"/><Socket nodeId="9" itemId="1"/></Sockets>
            </Spec></Tree>
            <Items activeItemSet="1"><Item id="1">Rarity: RARE
Brood Eye
Cobalt Jewel</Item></Items></PathOfBuilding>"#,
        )?;
        let ids: Vec<u32> = jewel_sockets(&doc, None)
            .iter()
            .map(|socket| socket.node_id)
            .collect();
        assert_eq!(ids, [3]);
        Ok(())
    }
}
