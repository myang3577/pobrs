//! The art of passive tree nodes for the tree view.

use serde::{Deserialize, Serialize};

/// The frame art of a `PoE 2` node in each state (upstream `nodeOverlay`). A node without it uses
/// the frame of its node type.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NodeOverlay {
    /// Frame of an allocated or hovered node.
    pub alloc: String,
    /// Frame of a node on the previewed path.
    pub path: String,
    /// Frame of any other node.
    pub unalloc: String,
}

/// A `PoE 2` image-only node (upstream `isOnlyImage`): art in the middle of a group, which is not
/// part of the graph. Upstream draws its image faintly behind the group.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TreeImageNode {
    /// Node id.
    pub id: u32,
    /// Group that contains the node.
    pub group_id: u32,
    /// Orbit number inside the group.
    pub orbit: u32,
    /// Position on the orbit.
    pub orbit_index: u32,
    /// The art (upstream `activeEffectImage`).
    pub image: String,
    /// Nodes that must all be allocated before the art shows (upstream `unlockConstraint.nodes`).
    /// Empty for art that always shows.
    pub unlock_nodes: Vec<u32>,
}
