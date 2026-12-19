//! The base and path layers, the join of the path, the Split Personality paths, and the tints.

use pob_core::Game;
use rustc_hash::FxHashSet;

use super::super::route::Tints;
use super::super::{push_class_start_path, push_edges, push_path_edges};
use super::{
    Marks, TestResult, ascendancy_node, connected, edge, poe1_art, source_rows, stroke_shapes,
};
use crate::art::{Tint, TreeArt};
use crate::color::Rgba;
use crate::draw::DrawItem;
use crate::draw::frame::Frame;
use crate::draw::palette;
use crate::draw::test_items::row;
use crate::layout::{GraphNode, NodeStyle, TreeGraph};
use crate::path::locked::UNSEEN_PATH_ID;
use crate::test_support::node;

/// The marks of a hover on node 3, which refunds node 2.
fn marked() -> Marks {
    let mut marks = Marks::new(&[1, 2]).with_path(&[3]);
    marks.pointer.hover = Some(3);
    marks.pointer.refund = [2].into_iter().collect();
    marks
}

/// The items of the base layer, without the marks of the pointer.
fn base(marks: &Marks, graph: &TreeGraph) -> Vec<DrawItem> {
    let mut out = Vec::new();
    push_edges(&mut out, &Frame::new(&marks.scene(graph, None), false));
    out
}

/// The items and the end nodes of the path layer.
fn path_layer(
    marks: &Marks,
    graph: &TreeGraph,
    art: Option<&TreeArt>,
) -> (Vec<DrawItem>, FxHashSet<u32>) {
    let mut out = Vec::new();
    let ends = push_path_edges(&mut out, &Frame::new(&marks.scene(graph, art), true));
    (out, ends)
}

#[test]
fn draws_the_base_layer_without_the_path() {
    let items = base(&marked(), &row());
    assert_eq!(
        stroke_shapes(&items),
        [
            (palette::EDGE, 1.0, 2, 0),
            (palette::ALLOCATED_EDGE, 2.5, 1, 0),
        ]
    );
}

#[test]
fn draws_only_the_path_edges_on_the_path_layer_and_returns_their_ends() -> TestResult {
    let graph = row();
    let (items, ends) = path_layer(&marked(), &graph, None);
    assert_eq!(stroke_shapes(&items), [(palette::PATH, 3.0, 1, 0)]);
    assert_eq!(ends, [2, 3].into_iter().collect());
    let art = poe1_art()?;
    let (items, _) = path_layer(&marked(), &connected(Vec::new(), &[]), Some(&art));
    assert_eq!(source_rows(&items), [1112.0]);
    let (items, ends) = path_layer(&Marks::new(&[1]), &graph, None);
    assert_eq!((items.len(), ends.len()), (0, 0));
    Ok(())
}

#[test]
fn joins_the_path_to_the_allocated_nodes_by_its_first_edge_only() {
    let graph = TreeGraph::from_parts(
        Game::Poe1,
        vec![
            node(1, NodeStyle::Normal, 0.0, 0.0),
            node(2, NodeStyle::Normal, 0.0, 100.0),
            node(3, NodeStyle::Normal, 100.0, 50.0),
        ],
        vec![edge(1, 3, None), edge(2, 3, None)],
    );
    let marks = Marks::new(&[1, 2]).with_path(&[3]);
    let (items, ends) = path_layer(&marks, &graph, None);
    assert_eq!(stroke_shapes(&items), [(palette::PATH, 3.0, 1, 0)]);
    assert_eq!(ends, [1, 3].into_iter().collect());
    let all = marks.edges(&graph, None);
    assert_eq!(
        stroke_shapes(&all),
        [(palette::EDGE, 1.0, 1, 0), (palette::PATH, 3.0, 1, 0),]
    );
}

#[test]
fn strokes_the_split_personality_paths_along_their_orbits() {
    let graph = connected(Vec::new(), &[]);
    let mut marks = Marks::new(&[]);
    let mut out = Vec::new();
    push_class_start_path(&mut out, &Frame::new(&marks.scene(&graph, None), false));
    assert_eq!(out.len(), 0);
    marks.build.annotations.class_start_nodes = [1, 2].into_iter().collect();
    push_class_start_path(&mut out, &Frame::new(&marks.scene(&graph, None), false));
    assert_eq!(
        stroke_shapes(&out),
        [(Rgba::rgb(0xff, 0xd6, 0x2a), 4.0, 0, 1)]
    );
}

#[test]
fn tints_gray_the_ascendancies_that_are_not_the_builds_own() {
    let graph = connected(Vec::new(), &[]);
    let main = node(1, NodeStyle::Normal, 0.0, 0.0);
    let lich = ascendancy_node(3, "Lich", 0.0);
    let tints = |ascendancy: Option<&str>| {
        let mut marks = Marks::new(&[]);
        marks.build.ascendancy_name = ascendancy.map(str::to_owned);
        let frame = Frame::new(&marks.scene(&graph, None), true);
        let tints = Tints::new(&frame);
        [tints.of(&main, &main), tints.of(&lich, &lich)]
    };
    assert_eq!(tints(Some("Lich")), [None, None]);
    assert_eq!(tints(Some("Infernalist")), [None, Some(Tint::InactiveGray)]);
    assert_eq!(tints(None), [None, Some(Tint::InactiveGray)]);
}

#[test]
fn tints_green_the_main_tree_connectors_that_the_unseen_path_unlocks() {
    let graph = connected(Vec::new(), &[]);
    let main = node(1, NodeStyle::Normal, 0.0, 0.0);
    let oracle = GraphNode {
        unlock_nodes: vec![UNSEEN_PATH_ID],
        ..node(2, NodeStyle::Normal, 0.0, 0.0)
    };
    let oracle_ascendancy = ascendancy_node(4, "Oracle", 0.0);
    let lich = ascendancy_node(3, "Lich", 0.0);
    let mut marks = Marks::new(&[]).with_path(&[UNSEEN_PATH_ID]);
    marks.pointer.hover = Some(UNSEEN_PATH_ID);
    marks.build.ascendancy_name = Some("Oracle".to_owned());
    let frame = Frame::new(&marks.scene(&graph, None), true);
    assert!(frame.unseen_path_tint);
    let tints = Tints::new(&frame);
    assert_eq!(
        [
            tints.of(&main, &main),
            tints.of(&main, &oracle),
            tints.of(&oracle, &main),
            tints.of(&oracle_ascendancy, &oracle_ascendancy),
            tints.of(&lich, &lich),
        ],
        [
            None,
            Some(Tint::BrightGreen),
            Some(Tint::BrightGreen),
            None,
            Some(Tint::InactiveGray),
        ]
    );
}
