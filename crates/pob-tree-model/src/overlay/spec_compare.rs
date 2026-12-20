//! The nodes that differ between the active spec and a compared spec.

use crate::layout::GraphNode;
use crate::scene::NodeSet;

/// The nodes that differ between the active spec and a compared spec.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SpecCompare {
    /// Nodes that only the compared spec allocates.
    pub added: NodeSet,
    /// Nodes that only the active spec allocates.
    pub removed: NodeSet,
    /// Nodes that both specs allocate, in different weapon sets.
    pub moved: NodeSet,
    /// Nodes that both specs allocate, with another mastery effect or another jewel.
    pub changed: NodeSet,
    /// Nodes allocated only in the compared spec that are not in the active graph (such as
    /// cluster jewel subgraph nodes of a jewel not mounted in the active spec).
    pub compare_only_nodes: Vec<GraphNode>,
    /// Edges `(from, to)` between compare-only nodes or connecting a compare-only node to a
    /// shared socket.
    pub compare_only_edges: Vec<(u32, u32)>,
}

impl SpecCompare {
    /// Whether the node differs between the specs.
    #[must_use]
    pub fn touches(&self, id: u32) -> bool {
        self.added.contains(&id) || self.removed.contains(&id)
    }

    /// The compare-only node with `id`, if any.
    #[must_use]
    pub fn compare_only_node(&self, id: u32) -> Option<&GraphNode> {
        self.compare_only_nodes.iter().find(|node| node.id == id)
    }
}
