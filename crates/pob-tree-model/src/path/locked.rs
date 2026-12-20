//! Nodes whose unlock constraint is unmet. Upstream does not show them.

use crate::layout::{GraphNode, TreeGraph};
use crate::scene::NodeSet;

/// The `PoE` 2 node "The Unseen Path". While the pointer is on it unallocated, upstream shows the
/// Oracle nodes that it unlocks (`unseenPathHover`, `PassiveTreeView.lua`).
pub const UNSEEN_PATH_ID: u32 = 5571;

/// Whether the pointer is on the unallocated Unseen Path.
#[must_use]
pub fn is_unseen_path_hover(hover: Option<u32>, allocated: &NodeSet) -> bool {
    hover == Some(UNSEEN_PATH_ID) && !allocated.contains(&UNSEEN_PATH_ID)
}

/// Whether upstream draws green the frames and connectors of the nodes that the hovered Unseen
/// Path unlocks: a path reaches it, and no Shift trace runs (`hoverDep`, `PassiveTreeView.lua`).
#[must_use]
pub fn is_unseen_path_tint(unseen_path_hover: bool, path: &[u32], tracing: bool) -> bool {
    unseen_path_hover && !tracing && path.contains(&UNSEEN_PATH_ID)
}

/// Whether the Unseen Path unlocks the node: it is in the upstream `depends` of node 5571.
#[must_use]
pub fn is_unlocked_by_unseen_path(node: &GraphNode) -> bool {
    node.unlock_nodes.contains(&UNSEEN_PATH_ID)
}

/// Whether a node with the unlock constraint `unlock_nodes` shows, as upstream
/// `checkUnlockConstraints`: all its unlock nodes are allocated, or the pointer is on the
/// unallocated Unseen Path that unlocks it first.
#[must_use]
pub fn is_unlocked(unlock_nodes: &[u32], allocated: &NodeSet, unseen_path_hover: bool) -> bool {
    if unseen_path_hover && unlock_nodes.first() == Some(&UNSEEN_PATH_ID) {
        return true;
    }
    unlock_nodes.iter().all(|id| allocated.contains(id))
}

/// The nodes that upstream hides: their unlock constraint is unmet. Upstream draws no art, no
/// connector, and no search match for them.
#[must_use]
pub fn locked_nodes(graph: &TreeGraph, allocated: &NodeSet, unseen_path_hover: bool) -> NodeSet {
    graph
        .nodes()
        .iter()
        .filter(|node| !is_unlocked(&node.unlock_nodes, allocated, unseen_path_hover))
        .map(|node| node.id)
        .collect()
}

/// Whether the hit test can find node `id`: it shows, or it is allocated. Upstream tests the
/// hover of every node, so a click removes an allocated locked node. An unallocated locked node
/// has no path, so upstream does nothing on its hover or click.
#[must_use]
pub fn is_hit_target(id: u32, locked: &NodeSet, allocated: &NodeSet) -> bool {
    !locked.contains(&id) || allocated.contains(&id)
}

/// The hovered node, unless it is locked: upstream shows no tooltip for a locked node.
#[must_use]
pub fn shown_hover(hover: Option<u32>, locked: &NodeSet) -> Option<u32> {
    hover.filter(|id| !locked.contains(id))
}

/// Names of the required unlock nodes for `node_id` that are not currently allocated
/// (`PoE` 2 `PassiveTreeView.lua:2115-2129`).
#[must_use]
pub fn missing_unlock_nodes(graph: &TreeGraph, allocated: &NodeSet, node_id: u32) -> Vec<String> {
    let Some(node) = graph.node(node_id) else {
        return Vec::new();
    };
    node.unlock_nodes
        .iter()
        .filter(|id| !allocated.contains(id))
        .filter_map(|id| graph.node(*id).map(|req| req.name.clone()))
        .collect()
}
