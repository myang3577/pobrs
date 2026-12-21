//! Tests of the graph of the committed `PoE` 2 Atlas: seven trees in one world, the arcs of the
//! connection orbits, the sub-tree backgrounds, and the nodes that the pointer passes through.

use pob_core::Game;
use pob_data_gen::tree::orbit_radius;

use super::TestResult;
use crate::layout::{NodeStyle, TreeGraph, TreeKind};
use crate::test_support::poe2_atlas_tree;

/// The start node of the main tree.
const CORE_START: u32 = 25_703;
/// The start node of the Breach sub-tree.
const BREACH_START: u32 = 5477;
/// A free node of the main tree (Greater Gifts).
const FREE_NODE: u32 = 1948;
/// Arcs and their nodes agree to this many tree units.
const TOLERANCE: f64 = 0.01;

fn graph() -> Result<TreeGraph, Box<dyn std::error::Error>> {
    Ok(TreeGraph::from_atlas(poe2_atlas_tree()?))
}

#[test]
fn has_every_node_of_the_seven_trees_at_poe2_orbit_positions() -> TestResult {
    let tree = poe2_atlas_tree()?;
    let graph = TreeGraph::from_atlas(tree);
    assert_eq!(graph.nodes().len(), 281);
    assert_eq!(graph.game(), Game::Poe2);
    assert_eq!(graph.kind(), TreeKind::Atlas);
    assert_eq!(graph.version(), "1_0");
    let atlas = graph.atlas().ok_or("no atlas layout")?;
    let roots: Vec<u32> = atlas.roots().collect();
    let expected: Vec<u32> = tree.roots().iter().map(|root| root.start_node).collect();
    assert_eq!(roots, expected);
    assert_eq!(roots.len(), 7);
    for root in roots {
        let node = graph.node(root).ok_or("no start node")?;
        assert_eq!(node.kind, NodeStyle::Start);
        assert!(atlas.is_inert(root));
    }
    for node in graph.nodes() {
        assert_eq!(atlas.root_of(node.id), tree.root_of(node.id), "{}", node.id);
    }
    // The Breach sub-tree lies to the left of the main tree, as in the game.
    let core = graph.node(CORE_START).ok_or("no core start")?.position;
    let breach = graph.node(BREACH_START).ok_or("no breach start")?.position;
    assert!(breach.x < core.x - 2000.0, "{breach:?} {core:?}");
    Ok(())
}

#[test]
fn links_nodes_only_within_their_own_tree() -> TestResult {
    let graph = graph()?;
    let atlas = graph.atlas().ok_or("no atlas layout")?;
    // Each of the 300 directed links of the graph file is one edge.
    assert_eq!(graph.edges().len(), 300);
    for edge in graph.edges() {
        let (from, to) = (atlas.root_of(edge.from), atlas.root_of(edge.to));
        assert!(from.is_some());
        assert_eq!(from, to, "edge {}-{}", edge.from, edge.to);
    }
    Ok(())
}

#[test]
fn draws_connection_orbits_as_arcs_through_both_ends() -> TestResult {
    let tree = poe2_atlas_tree()?;
    let graph = TreeGraph::from_atlas(tree);
    let (mut curved, mut straight) = (0, 0);
    for node in &tree.tree.nodes {
        for (&other, &orbit) in &node.connection_orbits {
            let edge = graph
                .edges()
                .iter()
                .find(|edge| (edge.from, edge.to) == (node.id.min(other), node.id.max(other)))
                .ok_or("no edge")?;
            let ends = [edge.from, edge.to].map(|id| graph.node(id).map(|n| n.position));
            let [Some(from), Some(to)] = ends else {
                return Err("no end".into());
            };
            if let Some(arc) = edge.arc {
                curved += 1;
                let radius = orbit_radius(Game::Poe2, orbit.unsigned_abs());
                assert!((arc.radius - radius).abs() < TOLERANCE);
                assert!((from.distance(arc.center) - radius).abs() < TOLERANCE);
                assert!((to.distance(arc.center) - radius).abs() < TOLERANCE);
            } else {
                straight += 1;
                assert_eq!(orbit, i32::MAX, "edge {}-{other}", node.id);
            }
        }
    }
    // The 94 signed orbits curve, and the 11 explicit straight links of the Abyss do not.
    assert_eq!((curved, straight), (94, 11));
    Ok(())
}

#[test]
fn follows_the_shared_orbit_of_nodes_without_a_connection_orbit() -> TestResult {
    let tree = poe2_atlas_tree()?;
    let graph = TreeGraph::from_atlas(tree);
    let mut shared = 0;
    for edge in graph.edges() {
        let (Some(first), Some(second)) = (tree.tree.node(edge.from), tree.tree.node(edge.to))
        else {
            return Err("no node".into());
        };
        let declared = first.connection_orbits.contains_key(&second.id)
            || second.connection_orbits.contains_key(&first.id);
        let same_orbit = first.group_id == second.group_id && first.orbit == second.orbit;
        if declared || !same_orbit || first.orbit == Some(0) {
            continue;
        }
        let arc = edge.arc.ok_or("no arc on a shared orbit")?;
        let group = tree
            .tree
            .groups
            .iter()
            .find(|group| Some(group.id) == first.group_id)
            .ok_or("no group")?;
        assert!((arc.center.x - group.x).abs() < TOLERANCE);
        assert!((arc.center.y - group.y).abs() < TOLERANCE);
        shared += 1;
    }
    assert!(shared > 0);
    Ok(())
}

#[test]
fn places_each_subtree_background_at_its_offset_from_the_start_node() -> TestResult {
    let tree = poe2_atlas_tree()?;
    let graph = TreeGraph::from_atlas(tree);
    let atlas = graph.atlas().ok_or("no atlas layout")?;
    assert_eq!(atlas.subtrees.len(), 6);
    for (layout, subtree) in atlas.subtrees.iter().zip(&tree.subtrees) {
        assert_eq!(layout.start_node, subtree.start_node);
        assert_eq!(layout.background, subtree.background);
        let start = graph.node(subtree.start_node).ok_or("no start")?.position;
        let [dx, dy] = subtree.illustration_offset;
        assert!((layout.background_center.x - (start.x + dx)).abs() < TOLERANCE);
        assert!((layout.background_center.y - (start.y + dy)).abs() < TOLERANCE);
        assert!((layout.background_scale - subtree.background_scale).abs() < f64::EPSILON);
    }
    Ok(())
}

#[test]
fn lets_the_pointer_find_free_nodes_but_not_start_nodes() -> TestResult {
    let graph = graph()?;
    let atlas = graph.atlas().ok_or("no atlas layout")?;
    assert!(!atlas.is_inert(FREE_NODE));
    assert!(atlas.is_inert(BREACH_START));
    assert!(atlas.gateways.is_empty() && atlas.decorative.is_empty());
    Ok(())
}

#[test]
fn lists_the_positions_of_one_tree() -> TestResult {
    let tree = poe2_atlas_tree()?;
    let graph = TreeGraph::from_atlas(tree);
    let breach: Vec<_> = graph.atlas_tree_positions(BREACH_START).collect();
    let expected = tree
        .tree
        .nodes
        .iter()
        .filter(|node| tree.root_of(node.id) == Some(BREACH_START))
        .count();
    assert_eq!(breach.len(), expected);
    assert_eq!(breach.len(), 33);
    assert_eq!(graph.atlas_tree_positions(FREE_NODE).count(), 0);
    Ok(())
}
