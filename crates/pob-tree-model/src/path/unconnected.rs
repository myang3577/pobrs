//! The nodes that jewels let a spec allocate without a path to them (`PassiveSpec.lua`
//! `intuitiveLeapLikesAffecting`), and which of them hang free of the class start.

use super::locked::is_unlocked;
use crate::layout::{NodeStyle, TreeGraph};
use crate::scene::NodeSet;

/// The nodes that jewels let the spec allocate without a path: Intuitive Leap, Thread of Hope,
/// and Impossible Escape.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UnconnectedNodes {
    nodes: NodeSet,
    /// The allocated `nodes` with no allocated link to a start (`not node.connectedToStart`).
    floating: NodeSet,
}

impl UnconnectedNodes {
    /// The `nodes` that jewels let the spec allocate without a path, with the `allocated` nodes
    /// of `graph`. A link to a start goes through allocated nodes and does not leave a mastery or
    /// a node whose unlock constraint is unmet, as upstream `PassiveSpec:FindStartFromNode`.
    #[must_use]
    pub fn new(graph: &TreeGraph, allocated: &NodeSet, nodes: NodeSet) -> Self {
        let is_kind =
            |id: u32, kind: NodeStyle| graph.node(id).is_some_and(|node| node.kind == kind);
        let mut linked: NodeSet = allocated
            .iter()
            .copied()
            .filter(|&id| is_kind(id, NodeStyle::Start))
            .collect();
        let mut queue: Vec<u32> = linked.iter().copied().collect();
        while let Some(id) = queue.pop() {
            let locked = graph
                .node(id)
                .is_some_and(|node| !is_unlocked(&node.unlock_nodes, allocated, false));
            if locked || is_kind(id, NodeStyle::Mastery) {
                continue;
            }
            for next in graph.neighbors(id) {
                if allocated.contains(&next) && linked.insert(next) {
                    queue.push(next);
                }
            }
        }
        let floating = nodes
            .iter()
            .copied()
            .filter(|id| allocated.contains(id) && !linked.contains(id))
            .collect();
        Self { nodes, floating }
    }

    /// Whether a jewel lets the spec allocate node `id` without a path.
    #[must_use]
    pub fn contains(&self, id: u32) -> bool {
        self.nodes.contains(&id)
    }

    /// Whether node `id` is allocated without an allocated link to a start. No path starts from
    /// such a node (upstream `rootList`).
    #[must_use]
    pub fn is_floating(&self, id: u32) -> bool {
        self.floating.contains(&id)
    }
}
