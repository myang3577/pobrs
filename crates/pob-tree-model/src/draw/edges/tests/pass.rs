//! The pass over all edges: connector art by state, stroke buckets, their order, and culling.

use pob_core::Game;

use super::super::palette;
use super::super::route::is_visible;
use super::{
    ArtFixture, Marks, TestResult, ascendancy_node, connected, edge, orbits, poe1_art, source_rows,
    straights, stroke_shapes,
};
use crate::art::Tint;
use crate::geometry::{Point, Size};
use crate::layout::{GraphNode, NodeStyle, OrbitArc, TreeGraph};
use crate::overlay::{SpecCompare, WeaponSet};
use crate::test_support::node;

#[test]
fn draws_connector_art_by_allocation_state_in_painting_order() -> TestResult {
    let art = poe1_art()?;
    let items = Marks::new(&[1, 2]).edges(&connected(Vec::new(), &[]), Some(&art));
    // The frontier edge from 2 to 3 is `Normal` and paints first, under the `Active` orbit.
    assert_eq!(source_rows(&items), [562.0, 479.0]);
    assert_eq!(stroke_shapes(&items).len(), 0);
    Ok(())
}

#[test]
fn strokes_the_edges_whose_art_is_missing() -> TestResult {
    let art = ArtFixture::new(Game::Poe1).build()?;
    let graph = connected(Vec::new(), &[]);
    let items = Marks::new(&[1]).edges(&graph, Some(&art));
    assert_eq!(source_rows(&items).len(), 0);
    assert_eq!(stroke_shapes(&items), [(palette::EDGE, 1.0, 1, 1)]);
    // `PoE` 2 connector images that have not loaded draw as strokes too.
    let pending = ArtFixture {
        images: &[("LineConnectorActive", "tree/orbits/line.png")],
        loaded: None,
        ..ArtFixture::new(Game::Poe2)
    }
    .build()?;
    let poe2 = TreeGraph::from_parts(
        Game::Poe2,
        vec![
            node(1, NodeStyle::Normal, 0.0, 0.0),
            node(2, NodeStyle::Normal, 90.0, 0.0),
        ],
        vec![edge(1, 2, None)],
    );
    let items = Marks::new(&[1, 2]).edges(&poe2, Some(&pending));
    assert_eq!(
        stroke_shapes(&items),
        [(palette::ALLOCATED_EDGE, 2.5, 1, 0)]
    );
    Ok(())
}

#[test]
fn strokes_each_bucket_once_in_painting_order_without_art() {
    let graph = connected(
        vec![
            node(4, NodeStyle::Normal, 0.0, 100.0),
            node(5, NodeStyle::Normal, 0.0, 200.0),
        ],
        &[edge(1, 4, None), edge(4, 5, None)],
    );
    let mut marks = Marks::new(&[1, 2, 4]).with_path(&[3]);
    marks.build.weapon_sets.second = [4].into_iter().collect();
    let items = marks.edges(&graph, None);
    assert_eq!(
        stroke_shapes(&items),
        [
            (palette::EDGE, 1.0, 1, 0),
            (palette::ALLOCATED_EDGE, 2.5, 0, 1),
            (WeaponSet::Second.edge_color(), 2.5, 1, 0),
            (palette::PATH, 3.0, 1, 0),
        ]
    );
}

#[test]
fn draws_the_path_with_intermediate_art_and_strokes_it_without_art() -> TestResult {
    let art = poe1_art()?;
    let graph = connected(Vec::new(), &[]);
    let marks = Marks::new(&[1]).with_path(&[2, 3]);
    assert_eq!(
        source_rows(&marks.edges(&graph, Some(&art))),
        [1580.0, 1112.0]
    );
    let missing = ArtFixture::new(Game::Poe1).build()?;
    let items = marks.edges(&graph, Some(&missing));
    assert_eq!(stroke_shapes(&items), [(palette::PATH, 3.0, 1, 1)]);
    Ok(())
}

#[test]
fn strokes_weapon_set_refund_and_compared_edges_over_the_art() -> TestResult {
    let art = poe1_art()?;
    let graph = connected(Vec::new(), &[]);
    let mut sets = Marks::new(&[1, 2]);
    sets.build.weapon_sets.first = [1, 2].into_iter().collect();
    let items = sets.edges(&graph, Some(&art));
    assert_eq!(straights(&items).len(), 1);
    assert_eq!(
        stroke_shapes(&items),
        [(WeaponSet::First.edge_color(), 2.5, 0, 1)]
    );
    let mut refund = Marks::new(&[1, 2]);
    refund.pointer.refund = [2].into_iter().collect();
    let items = refund.edges(&graph, Some(&art));
    assert_eq!(straights(&items).len(), 1);
    assert_eq!(
        stroke_shapes(&items),
        [(palette::ALLOCATED_EDGE, 2.5, 0, 1)]
    );
    let mut compare = Marks::new(&[1, 2]);
    compare.build.spec_compare = Some(SpecCompare {
        added: [3].into_iter().collect(),
        ..SpecCompare::default()
    });
    let items = compare.edges(&graph, Some(&art));
    assert_eq!(orbits(&items).len(), 1);
    assert_eq!(stroke_shapes(&items), [(palette::EDGE, 1.0, 1, 0)]);
    Ok(())
}

#[test]
fn skips_edges_across_ascendancies_to_locked_nodes_and_to_missing_nodes() -> TestResult {
    let art = poe1_art()?;
    let locked = GraphNode {
        unlock_nodes: vec![99],
        ..node(13, NodeStyle::Normal, 100.0, 100.0)
    };
    let graph = connected(
        vec![
            GraphNode {
                kind: NodeStyle::Start,
                ..ascendancy_node(10, "Juggernaut", 500.0)
            },
            ascendancy_node(11, "Juggernaut", 620.0),
            ascendancy_node(12, "Berserker", 700.0),
            locked,
        ],
        &[
            edge(1, 10, None),
            edge(10, 11, None),
            edge(11, 12, None),
            edge(3, 13, None),
            edge(3, 14, None),
        ],
    );
    let items = Marks::new(&[1, 10, 11]).edges(&graph, Some(&art));
    // The edges 1-2, 2-3, and 10-11 draw.
    assert_eq!(source_rows(&items).len(), 3);
    assert_eq!(stroke_shapes(&items).len(), 0);
    Ok(())
}

#[test]
fn skips_edges_when_either_end_hides_connections() -> TestResult {
    let art = poe1_art()?;
    let hidden = GraphNode {
        hide_connection: true,
        ..node(20, NodeStyle::Notable, 300.0, 0.0)
    };
    let graph = connected(vec![hidden], &[edge(3, 20, None)]);
    let items = Marks::new(&[1, 2, 3, 20]).edges(&graph, Some(&art));
    // Only 1-2 and 2-3 draw; 3-20 is hidden by `hide_connection` (PassiveTreeView.lua:742).
    assert_eq!(source_rows(&items).len(), 2);
    assert_eq!(stroke_shapes(&items).len(), 0);
    Ok(())
}

#[test]
fn skips_edges_to_a_class_start() -> TestResult {
    let art = poe1_art()?;
    let start = GraphNode {
        kind: NodeStyle::Start,
        ..node(20, NodeStyle::Normal, 300.0, 0.0)
    };
    let graph = connected(vec![start], &[edge(3, 20, None)]);
    let items = Marks::new(&[1, 2, 3, 20]).edges(&graph, Some(&art));
    // Only 1-2 and 2-3 draw, also with the start and its neighbor allocated.
    assert_eq!(source_rows(&items).len(), 2);
    assert_eq!(stroke_shapes(&items).len(), 0);
    Ok(())
}

#[test]
fn tints_the_art_of_ascendancies_that_are_not_the_builds_own() -> TestResult {
    let art = poe1_art()?;
    let graph = connected(
        vec![
            ascendancy_node(10, "Juggernaut", 500.0),
            ascendancy_node(11, "Juggernaut", 620.0),
            ascendancy_node(12, "Berserker", 700.0),
            ascendancy_node(13, "Berserker", 750.0),
        ],
        &[edge(10, 11, None), edge(12, 13, None)],
    );
    let mut marks = Marks::new(&[]);
    marks.build.ascendancy_name = Some("Juggernaut".to_owned());
    let tints: Vec<_> = straights(&marks.edges(&graph, Some(&art)))
        .iter()
        .map(|line| line.tint)
        .collect();
    assert_eq!(tints, [None, None, Some(Tint::InactiveGray)]);
    Ok(())
}

#[test]
fn culls_edges_by_the_box_of_their_ends_or_of_their_orbit() {
    let far = |y: f64| {
        vec![
            node(1, NodeStyle::Normal, -5000.0, y),
            node(2, NodeStyle::Normal, 5000.0, y),
        ]
    };
    let mut marks = Marks::new(&[]);
    marks.camera.scale = 1.0;
    let draw = |nodes: Vec<GraphNode>, arc: Option<(Point, f64)>| {
        let graph = TreeGraph::from_parts(Game::Poe1, nodes, vec![edge(1, 2, arc)]);
        stroke_shapes(&marks.edges(&graph, None))
    };
    // The ends are far off the view, but the orbit around the origin crosses it.
    assert_eq!(
        draw(far(0.0), Some((Point::default(), 5000.0))),
        [(palette::EDGE, 1.0, 0, 1)]
    );
    assert_eq!(
        draw(far(0.0), Some((Point::new(30_000.0, 0.0), 5000.0))).len(),
        0
    );
    assert_eq!(draw(far(0.0), None), [(palette::EDGE, 1.0, 1, 0)]);
    assert_eq!(draw(far(-5000.0), None).len(), 0);
    let arc = OrbitArc {
        center: Point::default(),
        radius: 5000.0,
    };
    let ends = (Point::new(-9000.0, -9000.0), Point::new(-9000.0, 9000.0));
    let size = Size::new(800.0, 600.0);
    assert!(is_visible(marks.camera, size, ends, Some(arc)));
    assert!(!is_visible(marks.camera, size, ends, None));
}

#[test]
fn draws_connector_art_at_every_zoom() -> TestResult {
    let art = poe1_art()?;
    let graph = connected(Vec::new(), &[]);
    for scale in [0.03, 0.18] {
        let mut marks = Marks::new(&[1, 2]);
        marks.camera.scale = scale;
        let items = marks.edges(&graph, Some(&art));
        assert_eq!((straights(&items).len(), orbits(&items).len()), (1, 1));
        assert_eq!(stroke_shapes(&items).len(), 0);
        let items = marks.with_path(&[3]).edges(&graph, Some(&art));
        assert_eq!(source_rows(&items), [479.0, 1112.0]);
    }
    Ok(())
}
