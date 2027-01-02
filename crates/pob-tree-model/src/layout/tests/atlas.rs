//! Tests of the graph of the committed `PoE` 1 Atlas tree.

use pob_core::Game;

use super::TestResult;
use crate::camera::Camera;
use crate::geometry::Point;
use crate::hit_test::HitQuery;
use crate::layout::{NodeStyle, OrbitArc, TreeGraph, TreeKind};
use crate::radii::NodeRadii;
use crate::scene::NodeSet;
use crate::test_support::atlas_tree;

/// The start node of the 3.30 Atlas.
const START: u32 = 29_045;
/// The gateway pairs of the 3.30 Atlas.
const GATEWAYS: [(u32, u32); 2] = [(2017, 54_197), (13_842, 17_000)];

fn atlas_graph() -> Result<TreeGraph, Box<dyn std::error::Error>> {
    Ok(TreeGraph::from_atlas(atlas_tree()?))
}

fn arc_of(graph: &TreeGraph, a: u32, b: u32) -> Result<Option<OrbitArc>, String> {
    graph
        .edges()
        .iter()
        .find(|edge| (edge.from, edge.to) == (a.min(b), a.max(b)))
        .map(|edge| edge.arc)
        .ok_or_else(|| format!("no edge {a}-{b}"))
}

/// The node that a pointer `offset` tree units right of node `id` finds, at scale 1.
fn hit_beside(graph: &TreeGraph, id: u32, offset: f64) -> Result<Option<u32>, String> {
    let at = graph.node(id).ok_or("no node")?.position;
    let none = NodeSet::default();
    let query = HitQuery {
        camera: Camera {
            scale: 1.0,
            offset: Point::default(),
        },
        point: Point::new(at.x + offset, at.y),
        radii: NodeRadii::sprites(Game::Poe1, TreeKind::Atlas),
        skip_class_starts: false,
        locked: &none,
        allocated: &none,
        center: None,
    };
    Ok(graph.node_at(&query).map(|node| node.id))
}

#[test]
fn has_every_node_of_the_atlas_at_poe1_orbit_positions() -> TestResult {
    let tree = atlas_tree()?;
    let graph = TreeGraph::from_atlas(tree);
    assert_eq!(graph.nodes().len(), 1116);
    assert_eq!(graph.nodes().len(), tree.tree.nodes.len());
    assert_eq!(graph.game(), Game::Poe1);
    assert_eq!(graph.kind(), TreeKind::Atlas);
    assert_eq!(graph.version(), "3_30");
    // The start node sits alone at the center of its group.
    let start = graph.node(START).ok_or("no start node")?;
    assert_eq!(start.kind, NodeStyle::Start);
    assert_eq!(start.position, Point::new(42.535, -6724.81));
    assert!(graph.nodes().iter().all(|node| !node.is_expansion_socket));
    Ok(())
}

#[test]
fn links_the_start_node_to_its_eight_neighbors() -> TestResult {
    let graph = atlas_graph()?;
    let atlas = graph.atlas().ok_or("no atlas layout")?;
    assert_eq!(atlas.start_node, START);
    let mut neighbors: Vec<u32> = graph.neighbors(START).collect();
    neighbors.sort_unstable();
    assert_eq!(
        neighbors,
        [8132, 10_884, 23_513, 36_137, 53_410, 55_117, 57_739, 64_048]
    );
    Ok(())
}

#[test]
fn leaves_out_the_links_of_gateway_pairs() -> TestResult {
    let tree = atlas_tree()?;
    let graph = TreeGraph::from_atlas(tree);
    let atlas = graph.atlas().ok_or("no atlas layout")?;
    assert_eq!(atlas.gateways, GATEWAYS);
    for (from, to) in GATEWAYS {
        let linked = tree.tree.node(from).ok_or("no gateway")?;
        assert!(linked.out_edges.contains(&to) || linked.in_edges.contains(&to));
        assert!(!graph.neighbors(from).any(|other| other == to));
        assert_eq!(atlas.gateway_partner(from), Some(to));
        assert_eq!(atlas.gateway_partner(to), Some(from));
        // Each gateway keeps the edges to its own region.
        assert!(graph.neighbors(from).next().is_some());
        assert!(graph.neighbors(to).next().is_some());
    }
    Ok(())
}

#[test]
fn keeps_mastery_markers_off_the_edges_and_the_pointer() -> TestResult {
    let graph = atlas_graph()?;
    let atlas = graph.atlas().ok_or("no atlas layout")?;
    assert_eq!(atlas.decorative.len(), 149);
    for &id in &atlas.decorative {
        assert_eq!(
            graph.node(id).map(|node| node.kind),
            Some(NodeStyle::Mastery)
        );
        assert!(graph.edges_of(id).is_empty(), "mastery {id} has an edge");
        assert_ne!(
            hit_beside(&graph, id, 0.0)?,
            Some(id),
            "mastery {id} is a target"
        );
    }
    assert_eq!(hit_beside(&graph, START, 0.0)?, None);
    Ok(())
}

#[test]
fn hits_a_gateway_as_far_out_as_a_keystone() -> TestResult {
    let graph = atlas_graph()?;
    let radii = NodeRadii::sprites(Game::Poe1, TreeKind::Atlas);
    let reach = f64::midpoint(radii.normal, radii.keystone);
    assert_eq!(hit_beside(&graph, 2017, reach)?, Some(2017));
    let gateway = graph.node(2017).ok_or("no gateway")?;
    assert!((graph.node_radius(&radii, gateway) - radii.keystone).abs() < f64::EPSILON);
    Ok(())
}

#[test]
fn draws_arcs_along_the_connections_of_the_export() -> TestResult {
    let tree = atlas_tree()?;
    let graph = TreeGraph::from_atlas(tree);
    // A connection with orbit 2 follows orbit 3 around the center of the export.
    let arc = arc_of(&graph, 1481, 1733)?.ok_or("no arc")?;
    assert_eq!(arc.center, Point::new(-1530.47, -11_707.6));
    assert!((arc.radius - 335.0).abs() < 1.0);
    // Orbit 0 draws straight, though both nodes share orbit 2 of group 127.
    assert_eq!(arc_of(&graph, 43_387, 10_399)?, None);
    // Without a connection, nodes on one orbit follow it around their group.
    let group = tree
        .tree
        .groups
        .iter()
        .find(|group| group.id == 69)
        .ok_or("no group 69")?;
    let shared = arc_of(&graph, 31, 40_881)?.ok_or("no shared orbit arc")?;
    assert_eq!(shared.center, Point::new(group.x, group.y));
    Ok(())
}

#[test]
fn moves_group_backgrounds_by_the_offsets_of_the_export() -> TestResult {
    let graph = atlas_graph()?;
    let fire = graph
        .group_backgrounds()
        .iter()
        .find(|background| background.image == "GroupBackgroundCleansingFire")
        .ok_or("no background of group 7")?;
    assert_eq!(fire.center, Point::new(-6003.69 + 3.0, -4146.12 - 14.0));
    Ok(())
}

#[test]
fn passes_each_export_arc_through_both_of_its_nodes() -> TestResult {
    let tree = atlas_tree()?;
    let graph = TreeGraph::from_atlas(tree);
    for connection in tree.connections.iter().filter(|c| c.orbit > 0) {
        let arc = arc_of(&graph, connection.from, connection.to)?.ok_or("no arc")?;
        // Each arc follows an orbit of the tree.
        assert!(
            tree.tree
                .orbits()
                .radii()
                .iter()
                .any(|r| (r - arc.radius).abs() < 1.0)
        );
        for id in [connection.from, connection.to] {
            let at = graph.node(id).ok_or("no node")?.position;
            assert!(
                (at.distance(arc.center) - arc.radius).abs() < 1.0,
                "{id} is off its arc"
            );
        }
    }
    Ok(())
}
