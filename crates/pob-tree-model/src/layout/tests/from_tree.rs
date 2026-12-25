//! The graph of the tree data: nodes, positions, and edges.

use pob_core::Game;
use pob_fixtures::{desktop_mastery_tree, desktop_tree};
use serde_json::json;

use super::{TestResult, graph_of, ids, node_json, pairs, tree_json};
use crate::geometry::Point;
use crate::layout::{GraphNode, NodeStyle, OrbitArc, TreeGraph};

#[test]
fn draws_edges_on_one_group_orbit_as_arcs_around_the_group_center() -> TestResult {
    let graph = graph_of(tree_json(
        Game::Poe1,
        vec![
            node_json(2, Some(7), 2, None),
            node_json(1, Some(7), 2, None),
        ],
        &[(2, 1)],
    ))?;
    let edge = graph.edges().first().ok_or("no edge")?;
    assert_eq!((edge.from, edge.to), (1, 2));
    assert_eq!(
        edge.arc,
        Some(OrbitArc {
            center: Point::new(100.0, 200.0),
            radius: 162.0,
        })
    );
    Ok(())
}

/// A `PoE` 2 graph of node 1 at the center of group 7 and node 2 on its orbit `ring`, straight
/// north of it, with the connection orbit `orbit` listed on node `on` toward the other node.
fn poe2_connection(ring: u32, on: u32, orbit: i32) -> Result<TreeGraph, serde_json::Error> {
    let mut nodes = vec![
        node_json(1, Some(7), 0, None),
        node_json(2, Some(7), ring, None),
    ];
    let other = if on == 1 { 2 } else { 1 };
    if let Some(entry) = nodes.iter_mut().find(|entry| entry["id"] == on) {
        entry["connection_orbits"] = json!({ other.to_string(): orbit });
    }
    graph_of(tree_json(Game::Poe2, nodes, &[(on, other)]))
}

#[test]
fn draws_poe2_connection_orbits_as_arcs_on_the_side_of_the_sign() -> TestResult {
    // Node 1 is at (100, 200) and node 2 at (100, 36). Orbit 3 has radius 334.
    let offset = 334.0_f64.mul_add(334.0, -(82.0 * 82.0)).sqrt();
    let west = Some(OrbitArc {
        center: Point::new(100.0 - offset, 118.0),
        radius: 334.0,
    });
    let east = Some(OrbitArc {
        center: Point::new(100.0 + offset, 118.0),
        radius: 334.0,
    });
    let arc = |on, orbit| -> Result<_, Box<dyn std::error::Error>> {
        Ok(poe2_connection(2, on, orbit)?
            .edges()
            .first()
            .ok_or("no edge")?
            .arc)
    };
    assert_eq!(arc(1, 3)?, west);
    assert_eq!(arc(2, -3)?, west);
    assert_eq!(arc(1, -3)?, east);
    Ok(())
}

#[test]
fn draws_a_poe2_connection_straight_when_its_orbit_cannot_reach_both_nodes() -> TestResult {
    // Node 2 is 334 from node 1, and orbit 1 has radius 82.
    let graph = poe2_connection(3, 1, 1)?;
    assert_eq!(graph.edges().first().ok_or("no edge")?.arc, None);
    Ok(())
}

#[test]
fn draws_other_edges_straight() -> TestResult {
    let graph = graph_of(tree_json(
        Game::Poe1,
        vec![
            node_json(1, Some(7), 2, None),
            node_json(2, Some(8), 2, None),
            node_json(3, Some(7), 0, None),
            node_json(4, Some(7), 0, None),
            node_json(5, Some(7), 2, Some("Juggernaut")),
        ],
        &[(1, 2), (3, 4), (1, 5)],
    ))?;
    assert_eq!(pairs(&graph), [(1, 2), (1, 5), (3, 4)]);
    assert!(graph.edges().iter().all(|edge| edge.arc.is_none()));
    assert_eq!(graph.neighbors(1).collect::<Vec<_>>(), [2, 5]);
    assert_eq!(graph.edges_of(4), [2]);
    Ok(())
}

#[test]
fn leaves_out_poe1_child_expansion_sockets() -> TestResult {
    let graph = graph_of(tree_json(
        Game::Poe1,
        vec![
            node_json(1, Some(7), 0, None),
            node_json(2491, Some(7), 1, None),
            node_json(10_532, Some(7), 2, None),
        ],
        &[(1, 2491), (2491, 10_532)],
    ))?;
    assert_eq!(ids(&graph), [1, 2491]);
    assert_eq!(pairs(&graph), [(1, 2491)]);
    assert!(!graph.contains(10_532));
    Ok(())
}

#[test]
fn flags_only_poe1_outer_expansion_sockets() -> TestResult {
    let nodes = || {
        vec![
            node_json(1, Some(7), 0, None),
            node_json(2491, Some(7), 1, None),
        ]
    };
    let is_expansion = |graph: &TreeGraph, id| graph.node(id).map(|node| node.is_expansion_socket);
    let poe1 = graph_of(tree_json(Game::Poe1, nodes(), &[(1, 2491)]))?;
    assert_eq!(is_expansion(&poe1, 2491), Some(true));
    assert_eq!(is_expansion(&poe1, 1), Some(false));
    let poe2 = graph_of(tree_json(Game::Poe2, nodes(), &[(1, 2491)]))?;
    assert_eq!(is_expansion(&poe2, 2491), Some(false));
    Ok(())
}

#[test]
fn keeps_the_unlock_constraint() -> TestResult {
    let mut locked = node_json(1, Some(7), 0, None);
    locked["unlock_nodes"] = json!([5571]);
    let graph = graph_of(tree_json(
        Game::Poe2,
        vec![locked, node_json(2, Some(7), 0, None)],
        &[],
    ))?;
    let unlocks = |id| graph.node(id).map(|node| node.unlock_nodes.clone());
    assert_eq!(unlocks(1), Some(vec![5571]));
    assert_eq!(unlocks(2), Some(Vec::new()));
    Ok(())
}

#[test]
fn leaves_out_edges_from_a_class_start_into_an_ascendancy() -> TestResult {
    let mut start = node_json(1, Some(7), 0, None);
    start["kind"] = json!("class_start");
    let mut ascendancy_start = node_json(3, Some(8), 0, Some("Juggernaut"));
    ascendancy_start["kind"] = json!("ascendancy_start");
    let graph = graph_of(tree_json(
        Game::Poe1,
        vec![
            start,
            node_json(2, Some(7), 2, None),
            ascendancy_start,
            node_json(4, Some(8), 2, Some("Juggernaut")),
        ],
        &[(1, 2), (1, 3), (3, 4), (4, 2)],
    ))?;
    // The main tree, the ascendancy, and the jump of the notable between them stay.
    assert_eq!(pairs(&graph), [(1, 2), (2, 4), (3, 4)]);
    assert_eq!(graph.node(3).map(|node| node.kind), Some(NodeStyle::Start));
    assert_eq!(graph.node(1).map(GraphNode::is_class_start), Some(true));
    assert_eq!(graph.node(3).map(GraphNode::is_class_start), Some(false));
    Ok(())
}

#[test]
fn positions_nodes_and_leaves_out_proxy_nodes() -> TestResult {
    let tree = desktop_tree(Game::Poe1)?;
    let graph = TreeGraph::from_tree(&tree);
    assert_eq!(graph.version(), tree.tree_version);
    assert_eq!(graph.game(), Game::Poe1);
    assert_eq!(ids(&graph), [1, 2]);
    assert_eq!(pairs(&graph), [(1, 2)]);
    let first = graph.node(1).ok_or("no node 1")?;
    assert_eq!(first.position, Point::new(100.0, 200.0));
    // Slot 0 of orbit 1 is straight above the group center.
    let second = graph.node(2).ok_or("no node 2")?;
    assert!((second.position.x - 100.0).abs() < 1e-9);
    assert!((second.position.y - 118.0).abs() < 1e-9);
    assert_eq!(second.stats, ["+10 to Strength"]);
    Ok(())
}

#[test]
fn keeps_the_effects_of_masteries() -> TestResult {
    let graph = TreeGraph::from_tree(&desktop_mastery_tree()?);
    let mastery = graph.node(4).ok_or("no mastery node")?;
    let effects: Vec<_> = mastery
        .mastery_effects
        .iter()
        .map(|effect| (effect.id, effect.stats.clone()))
        .collect();
    assert_eq!(
        effects,
        [
            (101, vec!["+50 to maximum Life".to_owned()]),
            (102, vec!["+30 to Strength".to_owned()]),
        ]
    );
    Ok(())
}
