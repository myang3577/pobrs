//! Tests of the refund marks and of the spec comparison rings.

use std::error::Error;

use pob_core::Game;

use super::{COMPARE_ADDED, COMPARE_CHANGED, COMPARE_MOVED, COMPARE_REMOVED, REFUND};
use super::{push_refund_edges, push_refund_rings, push_spec_compare};
use crate::draw::items::{DrawItem, Segment};
use crate::draw::test_items::{camera, line_with_locked_end, run, strokes};
use crate::geometry::Point;
use crate::layout::{Edge, GraphNode, NodeStyle, OrbitArc, TreeGraph};
use crate::overlay::SpecCompare;
use crate::scene::{BuildMarks, NodeSet, PointerMarks};
use crate::test_support::{graph, node, scene};

type TestResult = Result<(), Box<dyn Error>>;

fn set(ids: &[u32]) -> NodeSet {
    ids.iter().copied().collect()
}

/// Normal nodes 1, 2, and 3 at X 0, 100, and 200, joined in a line, with `extra` nodes.
fn line(extra: Vec<GraphNode>, edges: &[(u32, u32)]) -> TreeGraph {
    let mut nodes: Vec<GraphNode> = (0..3)
        .map(|index| node(index + 1, NodeStyle::Normal, f64::from(index) * 100.0, 0.0))
        .collect();
    nodes.extend(extra);
    graph(Game::Poe1, nodes, edges)
}

/// The refund marks of `graph` at scale 1 with the tree origin at (50, 200).
fn refund_marks(graph: &TreeGraph, allocated: &[u32], refund: &[u32]) -> Vec<DrawItem> {
    let build = BuildMarks {
        allocated: set(allocated),
        ..BuildMarks::default()
    };
    let pointer = PointerMarks {
        hover: Some(1),
        refund: set(refund),
        ..PointerMarks::default()
    };
    let mut drawn = scene(graph, None, &build, &pointer);
    drawn.camera = camera(1.0, (50.0, 200.0));
    run(&drawn, |out, frame| {
        push_refund_edges(out, frame);
        push_refund_rings(out, frame);
    })
}

/// The count of the edge segments and of the rings in the refund marks.
fn counts(items: &[DrawItem]) -> (usize, usize) {
    let all = strokes(items);
    let edges = all
        .iter()
        .filter(|stroke| (stroke.width - 3.0).abs() < 1e-9)
        .map(|stroke| stroke.segments.len())
        .sum();
    let rings = all.len()
        - all
            .iter()
            .filter(|stroke| (stroke.width - 3.0).abs() < 1e-9)
            .count();
    (edges, rings)
}

#[test]
fn draws_the_edges_and_rings_of_the_refunded_nodes() {
    let graph = line(Vec::new(), &[(1, 2), (2, 3)]);
    assert_eq!(refund_marks(&graph, &[1, 2, 3], &[]), []);
    let items = refund_marks(&graph, &[1, 2, 3], &[2, 3]);
    assert_eq!(counts(&items), (2, 2));
    assert!(strokes(&items).iter().all(|stroke| stroke.color == REFUND));
}

#[test]
fn draws_no_ring_or_edge_of_a_locked_node() {
    let graph = line_with_locked_end(NodeStyle::Normal, &[(1, 2), (2, 3)]);
    // The ring of 2 and the edge 1-2. The ring of 3 and the edge 2-3 do not draw.
    assert_eq!(counts(&refund_marks(&graph, &[1, 2, 3], &[2, 3])), (1, 1));
}

#[test]
fn draws_no_refund_edge_across_an_ascendancy_boundary() {
    let ascendancy = GraphNode {
        ascendancy_name: Some("Juggernaut".to_owned()),
        ..node(4, NodeStyle::Normal, 300.0, 0.0)
    };
    let graph = line(vec![ascendancy], &[(1, 4)]);
    assert_eq!(counts(&refund_marks(&graph, &[1, 4], &[1, 4])), (0, 2));
}

#[test]
fn draws_a_refund_edge_along_its_orbit_arc() -> TestResult {
    let nodes = vec![
        node(1, NodeStyle::Normal, 100.0, 0.0),
        node(2, NodeStyle::Normal, 0.0, 100.0),
    ];
    let arc = OrbitArc {
        center: Point::new(0.0, 0.0),
        radius: 100.0,
    };
    let edges = vec![Edge {
        from: 1,
        to: 2,
        arc: Some(arc),
    }];
    let graph = TreeGraph::from_parts(Game::Poe1, nodes, edges);
    let items = refund_marks(&graph, &[1, 2], &[2]);
    let edge = strokes(&items)
        .into_iter()
        .find(|stroke| (stroke.width - 3.0).abs() < 1e-9)
        .ok_or("no edge")?;
    let [
        Segment::Arc {
            center,
            radius,
            counterclockwise,
            ..
        },
    ] = edge.segments[..]
    else {
        return Err("expected one arc".into());
    };
    assert_eq!(center, Point::new(50.0, 200.0));
    assert!((radius - 100.0).abs() < 1e-9);
    assert!(!counterclockwise);
    Ok(())
}

fn compare_marks(compare: Option<SpecCompare>) -> Vec<DrawItem> {
    let graph = line(Vec::new(), &[]);
    let build = BuildMarks {
        spec_compare: compare,
        ..BuildMarks::default()
    };
    let pointer = PointerMarks::default();
    let mut drawn = scene(&graph, None, &build, &pointer);
    drawn.camera = camera(1.0, (50.0, 200.0));
    run(&drawn, push_spec_compare)
}

#[test]
fn rings_the_added_removed_moved_and_changed_nodes() {
    let compare = SpecCompare {
        added: set(&[2]),
        removed: set(&[3]),
        moved: set(&[1]),
        changed: set(&[1]),
        ..SpecCompare::default()
    };
    let items = compare_marks(Some(compare));
    let drawn: Vec<_> = strokes(&items)
        .iter()
        .map(|stroke| (stroke.color, stroke.dash.clone()))
        .collect();
    let expected: Vec<_> = [
        COMPARE_ADDED,
        COMPARE_REMOVED,
        COMPARE_MOVED,
        COMPARE_CHANGED,
    ]
    .iter()
    .map(|&(color, dash)| (color, dash.to_vec()))
    .collect();
    assert_eq!(drawn, expected);
    assert_eq!(compare_marks(None), []);
    assert_eq!(compare_marks(Some(SpecCompare::default())), []);
}

#[test]
fn draws_compare_only_nodes_and_edges_outside_the_active_graph() {
    let extra = node(70_000, NodeStyle::Notable, 180.0, 20.0);
    let compare = SpecCompare {
        added: set(&[70_000]),
        compare_only_nodes: vec![extra],
        compare_only_edges: vec![(3, 70_000)],
        ..SpecCompare::default()
    };
    let items = compare_marks(Some(compare));
    let strokes = strokes(&items);
    assert!(
        strokes
            .iter()
            .any(|s| s.color == COMPARE_ADDED.0 && s.dash.is_empty()),
        "draws the solid green edge to the compare-only node"
    );
    assert!(
        strokes
            .iter()
            .any(|s| s.color == COMPARE_ADDED.0 && s.dash == COMPARE_ADDED.1),
        "draws the dashed green compare ring around the compare-only node"
    );
    assert!(
        items
            .iter()
            .any(|item| matches!(item, DrawItem::Fill(fill) if fill.color == COMPARE_ADDED.0)),
        "draws the compare-only node itself"
    );
}
