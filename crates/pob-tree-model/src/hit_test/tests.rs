//! Tests of the hit test.

use pob_core::Game;

use super::{HitQuery, node_at_slice};
use crate::camera::Camera;
use crate::geometry::Point;
use crate::layout::{GraphNode, NodeStyle, TreeGraph, TreeKind};
use crate::radii::NodeRadii;
use crate::scene::NodeSet;
use crate::test_support::{graph, node};

const KINDS: [NodeStyle; 6] = [
    NodeStyle::Normal,
    NodeStyle::Notable,
    NodeStyle::Keystone,
    NodeStyle::Mastery,
    NodeStyle::Socket,
    NodeStyle::Start,
];

/// The camera at scale 1 with the tree origin at the view origin.
const UNSCALED: Camera = Camera {
    scale: 1.0,
    offset: Point::new(0.0, 0.0),
};

static NO_NODES: std::sync::LazyLock<NodeSet> = std::sync::LazyLock::new(NodeSet::default);

fn query(
    camera: Camera,
    point: Point,
    radii: NodeRadii,
    skip_class_starts: bool,
) -> HitQuery<'static> {
    HitQuery {
        camera,
        point,
        radii,
        skip_class_starts,
        locked: &NO_NODES,
        allocated: &NO_NODES,
        center: None,
    }
}

/// The node at the view point `(x, y)` of an unscaled view with plain radii.
fn id_at(graph: &TreeGraph, x: f64, y: f64) -> Option<u32> {
    graph
        .node_at(&query(UNSCALED, Point::new(x, y), NodeRadii::PLAIN, false))
        .map(|node| node.id)
}

/// A tree of nodes at fixed pseudo-random places, with class starts and nodes on cell edges.
fn scattered_graph() -> TreeGraph {
    let mut seed: u32 = 7;
    let mut next = move || {
        seed = (seed.wrapping_mul(1_103_515_245).wrapping_add(12_345)) % 2_147_483_648;
        f64::from(seed) / 2_147_483_648.0
    };
    let mut nodes: Vec<GraphNode> = (1..=900_u32)
        .zip(KINDS.iter().cycle())
        .map(|(id, &kind)| {
            let x = ((next() - 0.5) * 24_000.0).round();
            let y = ((next() - 0.5) * 24_000.0).round();
            node(id, kind, x, y)
        })
        .collect();
    let edges = [-401.0, -400.0, -399.0, -1.0, 0.0, 1.0, 399.0, 400.0, 401.0];
    for (id, at) in (2000_u32..).zip(edges) {
        nodes.push(node(id, NodeStyle::Normal, at, 400.0 - at));
    }
    // Two nodes at one place: the first one wins.
    nodes.push(node(3000, NodeStyle::Normal, 5.0, 5.0));
    nodes.push(node(3001, NodeStyle::Normal, 5.0, 5.0));
    graph(Game::Poe2, nodes, &[])
}

/// The nearest node in reach by a scan of all nodes: what the grid must find.
fn scan_nearest(graph: &TreeGraph, hit: &HitQuery) -> Option<u32> {
    let world = hit.camera.unproject(hit.point);
    let min_reach = 8.0 / hit.camera.scale;
    let mut best: Option<(f64, u32)> = None;
    for node in graph.nodes() {
        if hit.skip_class_starts && node.is_class_start() {
            continue;
        }
        let distance = node.position.distance(world);
        let in_reach = distance <= hit.radii.of(node.kind).max(min_reach);
        if in_reach && best.is_none_or(|(nearest, _)| distance < nearest) {
            best = Some((distance, node.id));
        }
    }
    best.map(|(_, id)| id)
}

/// The tree points of a coarse grid, and points next to each node, so that many probes hit.
fn probe_points(graph: &TreeGraph) -> Vec<Point> {
    let mut points: Vec<Point> = (-12_400..=12_400)
        .step_by(173)
        .flat_map(|x| {
            (-12_400..=12_400)
                .step_by(211)
                .map(move |y| Point::new(f64::from(x), f64::from(y)))
        })
        .collect();
    for node in graph.nodes() {
        let Point { x, y } = node.position;
        points.push(Point::new(x + 13.0, y - 9.0));
        points.push(Point::new(x - 47.0, y + 31.0));
    }
    points
}

/// The probes where the grid and the scan differ, and whether any probe hits a node.
fn compare(graph: &TreeGraph, scale: f64, radii: NodeRadii, skip: bool) -> (Vec<Point>, bool) {
    let camera = Camera {
        scale,
        offset: Point::new(640.0, 360.0),
    };
    let mut hit = false;
    let mismatches = probe_points(graph)
        .into_iter()
        .filter(|&at| {
            let probe = query(camera, camera.project(at), radii, skip);
            let expected = scan_nearest(graph, &probe);
            hit |= expected.is_some();
            graph.node_at(&probe).map(|node| node.id) != expected
        })
        .collect();
    (mismatches, hit)
}

#[test]
fn finds_the_same_node_as_a_scan_of_all_nodes() {
    let graph = scattered_graph();
    let sprites = NodeRadii::sprites(Game::Poe1, TreeKind::Character);
    for (scale, radii, skip) in [
        // A normal zoom.
        (0.3, NodeRadii::PLAIN, false),
        (1.0, sprites, false),
        // The grab distance spans many cells.
        (0.01, NodeRadii::PLAIN, false),
        (0.004, sprites, true),
        // Hidden class starts.
        (0.05, sprites, true),
    ] {
        assert_eq!(
            compare(&graph, scale, radii, skip),
            (Vec::new(), true),
            "scale {scale}"
        );
    }
}

#[test]
fn finds_nodes_across_cell_edges_and_keeps_the_first_of_equally_near_nodes() {
    let graph = scattered_graph();
    let points = [
        (-400.0, 800.0),
        (400.0, 0.0),
        (401.0, -1.0),
        (5.0, 5.0),
        (30_000.0, 30_000.0),
    ];
    let ids: Vec<_> = points.iter().map(|&(x, y)| id_at(&graph, x, y)).collect();
    assert_eq!(ids, [Some(2001), Some(2007), Some(2008), Some(3000), None]);
}

#[test]
fn finds_the_node_under_a_point_and_nothing_elsewhere() {
    let pair = graph(
        Game::Poe1,
        vec![
            node(1, NodeStyle::Normal, -1000.0, -500.0),
            node(2, NodeStyle::Normal, 1000.0, 500.0),
        ],
        &[],
    );
    assert_eq!(id_at(&pair, 1000.0, 500.0), Some(2));
    assert_eq!(id_at(&pair, 0.0, 0.0), None);
}

#[test]
fn picks_the_nearest_node_in_reach() {
    let close = graph(
        Game::Poe1,
        vec![
            node(1, NodeStyle::Normal, 0.0, 0.0),
            node(2, NodeStyle::Normal, 10.0, 0.0),
        ],
        &[],
    );
    assert_eq!(id_at(&close, 7.0, 0.0), Some(2));
    assert_eq!(id_at(&close, 3.0, 0.0), Some(1));
}

#[test]
fn hits_the_outer_ring_of_a_sprite_node_with_sprite_radii() {
    let single = graph(Game::Poe1, vec![node(1, NodeStyle::Normal, 0.0, 0.0)], &[]);
    let at = Point::new(30.0, 0.0);
    // Distance 30 is outside the plain radius (18), and inside the `PoE` 1 sprite radius (40).
    assert_eq!(id_at(&single, at.x, at.y), None);
    let sprites = query(
        UNSCALED,
        at,
        NodeRadii::sprites(Game::Poe1, TreeKind::Character),
        false,
    );
    assert_eq!(single.node_at(&sprites).map(|node| node.id), Some(1));
}

#[test]
fn skips_hidden_class_starts_and_keeps_ascendancy_starts() {
    let ascendancy_start = GraphNode {
        ascendancy_name: Some("Pathfinder".to_owned()),
        ..node(2, NodeStyle::Start, 200.0, 0.0)
    };
    let list = graph(
        Game::Poe2,
        vec![
            node(1, NodeStyle::Start, 0.0, 0.0),
            ascendancy_start,
            node(3, NodeStyle::Normal, 12.0, 0.0),
        ],
        &[],
    );
    let id = |x: f64, skip: bool| {
        list.node_at(&query(UNSCALED, Point::new(x, 0.0), NodeRadii::PLAIN, skip))
            .map(|node| node.id)
    };
    assert_eq!(id(0.0, false), Some(1));
    assert_eq!(id(0.0, true), Some(3));
    assert_eq!(id(200.0, true), Some(2));
}

#[test]
fn finds_a_locked_node_only_when_it_is_allocated() {
    let graph = graph(
        Game::Poe2,
        vec![
            node(1, NodeStyle::Normal, 0.0, 0.0),
            node(2, NodeStyle::Normal, 25.0, 0.0),
        ],
        &[],
    );
    let locked: NodeSet = [1].into_iter().collect();
    let allocated: NodeSet = [1].into_iter().collect();
    let at = |allocated: &NodeSet| {
        let hit = HitQuery {
            locked: &locked,
            allocated,
            ..query(UNSCALED, Point::new(10.0, 0.0), NodeRadii::PLAIN, false)
        };
        graph.node_at(&hit).map(|node| node.id)
    };
    // The unallocated locked node is no target, so the next node in reach wins.
    assert_eq!(at(&NodeSet::default()), Some(2));
    assert_eq!(at(&allocated), Some(1));
}

#[test]
fn node_at_slice_finds_nearest_compare_only_node() {
    let nodes = [
        node(70_000, NodeStyle::Notable, 100.0, 50.0),
        node(70_001, NodeStyle::Normal, 200.0, 50.0),
    ];
    let hit = |x: f64, y: f64| {
        node_at_slice(&nodes, UNSCALED, Point::new(x, y), NodeRadii::PLAIN).map(|node| node.id)
    };
    assert_eq!(hit(100.0, 50.0), Some(70_000));
    assert_eq!(hit(200.0, 50.0), Some(70_001));
    assert_eq!(hit(400.0, 400.0), None);
}
