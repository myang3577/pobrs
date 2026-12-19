//! The mounted cluster jewel nodes on the tree.

use pob_core::Game;

use super::{ids, pairs};
use crate::layout::{ClusterGraph, NodeStyle, TreeGraph};
use crate::test_support::{graph, node};

/// The class start 1, the outer socket 2491, and the child socket 10532.
fn base_graph() -> TreeGraph {
    graph(
        Game::Poe1,
        vec![
            node(1, NodeStyle::Start, 0.0, 0.0),
            node(2491, NodeStyle::Socket, 100.0, 0.0),
            node(10_532, NodeStyle::Socket, 999.0, 0.0),
        ],
        &[(1, 2491), (2491, 10_532)],
    )
}

/// The cluster notable 65536 and the mounted child socket 10532.
fn cluster(edges: Vec<(u32, u32)>) -> ClusterGraph {
    ClusterGraph {
        nodes: vec![
            node(65_536, NodeStyle::Normal, 200.0, 0.0),
            node(10_532, NodeStyle::Socket, 300.0, 0.0),
        ],
        edges,
    }
}

#[test]
fn keeps_the_tree_without_a_cluster() {
    let base = base_graph();
    let merged = base.with_cluster(&ClusterGraph::default());
    assert_eq!(merged.nodes(), base.nodes());
    assert_eq!(merged.edges(), base.edges());
}

#[test]
fn adds_cluster_nodes_and_edges_and_replaces_mounted_child_sockets() {
    let merged = base_graph().with_cluster(&cluster(vec![
        (2491, 65_536),
        (65_536, 10_532),
        (2491, 65_536),
    ]));
    let placed: Vec<_> = merged
        .nodes()
        .iter()
        .map(|node| (node.id, node.position.x))
        .collect();
    assert_eq!(
        placed,
        [(1, 0.0), (2491, 100.0), (65_536, 200.0), (10_532, 300.0)]
    );
    assert_eq!(
        pairs(&merged),
        [(1, 2491), (2491, 65_536), (65_536, 10_532)]
    );
    assert!(merged.edges().iter().all(|edge| edge.arc.is_none()));
    assert_eq!(merged.neighbors(2491).collect::<Vec<_>>(), [1, 65_536]);
    assert_eq!(merged.neighbors(10_532).collect::<Vec<_>>(), [65_536]);
    assert_eq!(ids(&merged).len(), 4);
}

#[test]
fn lists_the_mounted_child_sockets_with_their_tree_ids() {
    let sockets = cluster(Vec::new()).socket_ids();
    assert_eq!(sockets.into_iter().collect::<Vec<_>>(), [10_532]);
    assert!(ClusterGraph::default().socket_ids().is_empty());
}
