//! Tests that the base layer and the overlay draw together what the whole tree draws, and that
//! [`BasePointer`] tells when the base layer changes.

use std::error::Error;

use pob_core::Game;

use super::{pointer, scene};
use crate::art::{Tint, TreeArt};
use crate::draw::items::{DrawItem, Stroke};
use crate::draw::test_items::{row, sprites};
use crate::draw::{BasePointer, DrawList};
use crate::layout::{GraphNode, NodeStyle, TreeGraph};
use crate::path::locked::UNSEEN_PATH_ID;
use crate::scene::{BuildMarks, PointerMarks, TreeScene};
use crate::test_support;

type TestResult = Result<(), Box<dyn Error>>;

const ICON: &str = "Art/2DArt/SkillIcons/passives/LightningDamagenode.png";

/// A `PoE` 2 node of `kind` at `x` with an icon.
fn icon_node(id: u32, kind: NodeStyle, x: f64) -> GraphNode {
    let mut node = test_support::node(id, kind, x, 0.0);
    node.icon = Some(ICON.to_owned());
    node
}

/// Node 1, The Unseen Path, and Oracle node 2 that it unlocks, in a row. Nodes 1 and 2 are
/// allocated, so node 2 shows only while the pointer is on The Unseen Path.
fn unseen_path_tree() -> (TreeGraph, BuildMarks) {
    let oracle = GraphNode {
        unlock_nodes: vec![UNSEEN_PATH_ID],
        ..icon_node(2, NodeStyle::Normal, 100.0)
    };
    let nodes = vec![
        icon_node(1, NodeStyle::Normal, -100.0),
        icon_node(UNSEEN_PATH_ID, NodeStyle::Notable, 0.0),
        oracle,
    ];
    let edges = [(1, UNSEEN_PATH_ID), (UNSEEN_PATH_ID, 2)];
    let build = BuildMarks {
        allocated: [1, 2].into_iter().collect(),
        ..BuildMarks::default()
    };
    (test_support::graph(Game::Poe2, nodes, &edges), build)
}

/// The pointer on The Unseen Path, with the path to it when `path`, during a Shift trace when
/// `tracing`.
fn on_unseen_path(path: bool, tracing: bool) -> PointerMarks {
    PointerMarks {
        hover: Some(UNSEEN_PATH_ID),
        path: if path {
            vec![UNSEEN_PATH_ID]
        } else {
            Vec::new()
        },
        tracing,
        ..PointerMarks::default()
    }
}

/// The items of `list`, with one stroke per segment: a layer batches into one stroke the
/// segments that the whole tree splits between the path and the other edges.
fn unbatched(list: DrawList) -> Vec<DrawItem> {
    list.items
        .into_iter()
        .flat_map(|item| match item {
            DrawItem::Stroke(stroke) => stroke
                .segments
                .iter()
                .map(|&segment| {
                    DrawItem::Stroke(Stroke {
                        segments: vec![segment],
                        ..stroke.clone()
                    })
                })
                .collect(),
            item => vec![item],
        })
        .collect()
}

/// The items of the whole tree that neither the base layer nor the overlay draws.
fn missing_from_layers(scene: &TreeScene<'_>) -> Vec<DrawItem> {
    let base = unbatched(DrawList::base(scene));
    let overlay = unbatched(DrawList::overlay(scene));
    unbatched(DrawList::tree(scene))
        .into_iter()
        .filter(|item| !base.contains(item) && !overlay.contains(item))
        .collect()
}

#[test]
fn draws_the_nodes_that_the_hovered_unseen_path_shows_on_the_base_layer() -> TestResult {
    let (graph, build) = unseen_path_tree();
    let art = TreeArt::poe2_node_fixture()?;
    let pointer = on_unseen_path(true, false);
    let scene = test_support::scene(&graph, Some(&art), &build, &pointer);
    assert_eq!(missing_from_layers(&scene), []);
    let base = DrawList::base(&scene).items;
    let green = sprites(&base)
        .iter()
        .filter(|draw| draw.tint == Some(Tint::BrightGreen))
        .count();
    assert_eq!(green, 1);
    Ok(())
}

#[test]
fn the_base_and_the_overlay_draw_the_whole_tree_for_each_pointer() -> TestResult {
    let (graph, build) = unseen_path_tree();
    let art = TreeArt::poe2_node_fixture()?;
    let pointers = [
        PointerMarks::default(),
        on_unseen_path(false, false),
        on_unseen_path(true, false),
        on_unseen_path(true, true),
        PointerMarks {
            hover: Some(1),
            refund: [1, 2].into_iter().collect(),
            ..PointerMarks::default()
        },
    ];
    for pointer in &pointers {
        for art in [None, Some(&art)] {
            let scene = test_support::scene(&graph, art, &build, pointer);
            assert_eq!(missing_from_layers(&scene), [], "{pointer:?}");
        }
    }
    let (row, marks, pointer) = (row(), super::build(), pointer());
    assert_eq!(missing_from_layers(&scene(&row, &marks, &pointer)), []);
    Ok(())
}

#[test]
fn changes_the_base_pointer_only_with_the_unseen_path_hover_and_tint() {
    let (graph, build) = unseen_path_tree();
    let base_pointer = |pointer: &PointerMarks| {
        BasePointer::of(&test_support::scene(&graph, None, &build, pointer))
    };
    let idle = base_pointer(&PointerMarks::default());
    assert_eq!(idle, BasePointer::default());
    let other = PointerMarks {
        hover: Some(1),
        path: vec![1],
        ..PointerMarks::default()
    };
    assert_eq!(base_pointer(&other), idle);
    let hover = BasePointer {
        unseen_path_hover: true,
        unseen_path_tint: false,
    };
    assert_eq!(base_pointer(&on_unseen_path(false, false)), hover);
    assert_eq!(base_pointer(&on_unseen_path(true, true)), hover);
    let tint = BasePointer {
        unseen_path_tint: true,
        ..hover
    };
    assert_eq!(base_pointer(&on_unseen_path(true, false)), tint);
}
