//! Tests of the art input of a node: what of the build and the pointer changes its art.

use std::error::Error;

use pob_core::Game;

use super::POE2_ICON;
use crate::art::Tint;
use crate::art::nodes::{FrameState, NodePointer, node_art_input};
use crate::layout::{GraphNode, NodeStyle, TreeGraph};
use crate::overlay::AnnotationIndex;
use crate::path::locked::UNSEEN_PATH_ID;
use crate::scene::BuildMarks;
use crate::test_support;

/// Two nodes named "Shock Chance", two named "Lightning Damage", node 3 allocated.
fn named_nodes() -> (TreeGraph, BuildMarks) {
    let named = |id: u32, name: &str, x: f64| GraphNode {
        name: name.to_owned(),
        icon: Some(POE2_ICON.to_owned()),
        ..test_support::node(id, NodeStyle::Normal, x, 0.0)
    };
    let nodes = vec![
        named(1, "Shock Chance", -100.0),
        named(2, "Shock Chance", 100.0),
        named(3, "Lightning Damage", 0.0),
        named(4, "Lightning Damage", 50.0),
    ];
    let build = BuildMarks {
        allocated: [3].into_iter().collect(),
        ..BuildMarks::default()
    };
    (test_support::graph(Game::Poe2, nodes, &[]), build)
}

fn pointer(hover: Option<u32>) -> NodePointer {
    NodePointer {
        hover,
        on_path: false,
        unseen_path_tint: false,
    }
}

#[test]
fn draws_full_the_icons_of_allocated_nodes_and_of_nodes_named_as_the_hover() {
    let (graph, build) = named_nodes();
    let full_icons = |hover: Option<u32>| -> Vec<u32> {
        graph
            .nodes()
            .iter()
            .filter(|node| node_art_input(&graph, &build, node, pointer(hover)).full_icon)
            .map(|node| node.id)
            .collect()
    };
    assert_eq!(full_icons(None), [3]);
    assert_eq!(full_icons(Some(1)), [1, 2, 3]);
    assert_eq!(full_icons(Some(4)), [3, 4]);
}

#[test]
fn draws_hovered_nodes_allocated_and_path_nodes_as_can_allocate() -> Result<(), Box<dyn Error>> {
    let (graph, build) = named_nodes();
    let node = graph.node(1).ok_or("the graph has node 1")?;
    let state = |pointer| node_art_input(&graph, &build, node, pointer).state;
    assert_eq!(state(pointer(None)), FrameState::Unalloc);
    assert_eq!(state(pointer(Some(1))), FrameState::Alloc);
    let on_path = NodePointer {
        on_path: true,
        ..pointer(None)
    };
    assert_eq!(state(on_path), FrameState::Path);
    let allocated = graph.node(3).ok_or("the graph has node 3")?;
    let input = node_art_input(&graph, &build, allocated, on_path);
    assert_eq!(input.state, FrameState::Alloc);
    assert!(input.allocated);
    Ok(())
}

#[test]
fn draws_green_the_frames_of_the_nodes_that_the_hovered_unseen_path_unlocks() {
    let (graph, build) = named_nodes();
    let oracle = GraphNode {
        unlock_nodes: vec![UNSEEN_PATH_ID],
        ..test_support::node(5, NodeStyle::Normal, 0.0, 0.0)
    };
    let other = test_support::node(6, NodeStyle::Normal, 0.0, 0.0);
    let tinted = NodePointer {
        unseen_path_tint: true,
        ..pointer(None)
    };
    let tint = |node: &GraphNode, pointer| node_art_input(&graph, &build, node, pointer).frame_tint;
    assert_eq!(tint(&oracle, tinted), Some(Tint::BrightGreen));
    assert_eq!(tint(&other, tinted), None);
    assert_eq!(tint(&oracle, pointer(None)), None);
}

#[test]
fn connects_the_masteries_next_to_an_allocated_node() {
    let nodes = vec![
        test_support::node(1, NodeStyle::Mastery, 0.0, 0.0),
        test_support::node(2, NodeStyle::Normal, 10.0, 0.0),
        test_support::node(3, NodeStyle::Mastery, 20.0, 0.0),
    ];
    let graph = test_support::graph(Game::Poe1, nodes, &[(1, 2)]);
    let build = BuildMarks {
        allocated: [2].into_iter().collect(),
        annotations: AnnotationIndex {
            anointed: [2].into_iter().collect(),
            ..AnnotationIndex::default()
        },
        cluster_sockets: [3].into_iter().collect(),
        socket_jewels: [(3, "Cobalt Jewel".to_owned())].into_iter().collect(),
        ..BuildMarks::default()
    };
    let marks: Vec<_> = graph
        .nodes()
        .iter()
        .map(|node| {
            let input = node_art_input(&graph, &build, node, pointer(None));
            (
                input.connected,
                input.anointed,
                input.cluster_socket,
                input.jewel,
            )
        })
        .collect();
    assert_eq!(
        marks,
        [
            (true, false, false, None),
            (false, true, false, None),
            (false, false, true, Some("Cobalt Jewel")),
        ]
    );
}
