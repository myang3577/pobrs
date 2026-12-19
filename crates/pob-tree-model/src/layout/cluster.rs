//! Mounted `PoE` 1 cluster jewel nodes on the tree.

use rustc_hash::FxHashSet;

use super::{Edge, GraphNode, NodeStyle, TreeGraph};

/// The positioned nodes and straight edges of the mounted cluster jewels of a build.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ClusterGraph {
    /// The nodes of every mounted cluster jewel.
    pub nodes: Vec<GraphNode>,
    /// The edges `(from, to)`, including the links to the outer sockets.
    pub edges: Vec<(u32, u32)>,
}

impl ClusterGraph {
    /// The mounted cluster jewel child sockets. Every socket of the cluster graph is one: the
    /// outer expansion sockets are in the tree data, and the tree leaves out the child sockets
    /// that have no mounted cluster jewel.
    #[must_use]
    pub fn socket_ids(&self) -> FxHashSet<u32> {
        self.nodes
            .iter()
            .filter(|node| node.kind == NodeStyle::Socket)
            .map(|node| node.id)
            .collect()
    }
}

fn edge_key(from: u32, to: u32) -> (u32, u32) {
    (from.min(to), from.max(to))
}

impl TreeGraph {
    /// The graph with the cluster jewel nodes and edges. A node of the tree with the id of a
    /// cluster node is replaced by it, and loses its edges. Returns a copy without a cluster.
    #[must_use]
    pub fn with_cluster(&self, cluster: &ClusterGraph) -> Self {
        let replaced: FxHashSet<u32> = cluster.nodes.iter().map(|node| node.id).collect();
        let nodes = self
            .nodes
            .iter()
            .filter(|node| !replaced.contains(&node.id))
            .chain(&cluster.nodes)
            .cloned()
            .collect();
        let mut seen = FxHashSet::default();
        let tree_edges = self
            .edges
            .iter()
            .filter(|edge| !replaced.contains(&edge.from) && !replaced.contains(&edge.to))
            .copied();
        let cluster_edges = cluster.edges.iter().map(|&(from, to)| Edge {
            from,
            to,
            arc: None,
        });
        let edges = tree_edges
            .chain(cluster_edges)
            .filter(|edge| seen.insert(edge_key(edge.from, edge.to)))
            .collect();
        Self::with_parts(self.game, nodes, edges, self.art.clone())
    }
}
