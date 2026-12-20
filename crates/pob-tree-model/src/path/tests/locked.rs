//! Nodes whose unlock constraint is unmet.

use pob_core::Game;

use super::set;
use crate::layout::{GraphNode, NodeStyle, TreeGraph};
use crate::path::locked::{
    UNSEEN_PATH_ID, is_hit_target, is_unlocked, is_unseen_path_hover, is_unseen_path_tint,
    locked_nodes, missing_unlock_nodes, shown_hover,
};
use crate::test_support::{graph, node};

/// A node with the unlock constraint `unlock_nodes`.
fn constrained(id: u32, unlock_nodes: &[u32]) -> GraphNode {
    GraphNode {
        unlock_nodes: unlock_nodes.to_vec(),
        ..node(id, NodeStyle::Normal, 0.0, 0.0)
    }
}

/// The Oracle node 1, the Brotherhood node 2, the forest node 3, and the free node 4.
fn oracle_graph() -> TreeGraph {
    graph(
        Game::Poe2,
        vec![
            constrained(1, &[UNSEEN_PATH_ID]),
            constrained(2, &[10_451]),
            constrained(3, &[28_272, 1594]),
            constrained(4, &[]),
        ],
        &[],
    )
}

fn sorted(ids: impl IntoIterator<Item = u32>) -> Vec<u32> {
    let mut ids: Vec<_> = ids.into_iter().collect();
    ids.sort_unstable();
    ids
}

#[test]
fn needs_every_unlock_node_allocated() {
    assert!(!is_unlocked(&[28_272, 1594], &set(&[28_272]), false));
    assert!(is_unlocked(&[28_272, 1594], &set(&[28_272, 1594]), false));
    assert!(is_unlocked(&[], &set(&[]), false));
}

#[test]
fn shows_the_nodes_that_the_hovered_unseen_path_unlocks_first() {
    assert!(is_unlocked(&[UNSEEN_PATH_ID], &set(&[]), true));
    assert!(!is_unlocked(&[10_451], &set(&[]), true));
}

#[test]
fn hovers_the_unseen_path_only_while_it_is_unallocated() {
    assert!(is_unseen_path_hover(Some(UNSEEN_PATH_ID), &set(&[])));
    assert!(!is_unseen_path_hover(
        Some(UNSEEN_PATH_ID),
        &set(&[UNSEEN_PATH_ID])
    ));
    assert!(!is_unseen_path_hover(Some(10_451), &set(&[])));
    assert!(!is_unseen_path_hover(None, &set(&[])));
}

#[test]
fn tints_the_unlocks_while_a_path_reaches_the_hovered_unseen_path_and_no_trace_runs() {
    let path = [7, UNSEEN_PATH_ID];
    assert!(is_unseen_path_tint(true, &path, false));
    assert!(!is_unseen_path_tint(true, &[], false));
    assert!(!is_unseen_path_tint(true, &path, true));
    assert!(!is_unseen_path_tint(false, &path, false));
}

#[test]
fn lists_the_nodes_whose_unlock_constraint_is_unmet() {
    let graph = oracle_graph();
    assert_eq!(sorted(locked_nodes(&graph, &set(&[10_451]), false)), [1, 3]);
    assert_eq!(
        sorted(locked_nodes(&graph, &set(&[UNSEEN_PATH_ID, 10_451]), false)),
        [3]
    );
    assert_eq!(sorted(locked_nodes(&graph, &set(&[]), true)), [2, 3]);
}

#[test]
fn keeps_allocated_locked_nodes_as_hit_targets_and_shows_no_tooltip_for_locked_nodes() {
    // 1 is allocated with its constraint unmet, as in an imported build. 3 is locked.
    let graph = oracle_graph();
    let allocated = set(&[1, 10_451]);
    let locked = locked_nodes(&graph, &allocated, false);
    let ids = |test: &dyn Fn(u32) -> bool| -> Vec<u32> {
        graph
            .nodes()
            .iter()
            .map(|node| node.id)
            .filter(|&id| test(id))
            .collect()
    };
    assert_eq!(ids(&|id| !locked.contains(&id)), [2, 4]);
    assert_eq!(ids(&|id| is_hit_target(id, &locked, &allocated)), [1, 2, 4]);
    assert_eq!(shown_hover(Some(1), &locked), None);
    assert_eq!(shown_hover(Some(4), &locked), Some(4));
    assert_eq!(shown_hover(None, &locked), None);
}

#[test]
fn reports_unallocated_required_unlock_node_names() {
    let named = |id: u32, name: &str, unlock_nodes: &[u32]| GraphNode {
        name: name.to_owned(),
        unlock_nodes: unlock_nodes.to_vec(),
        ..node(id, NodeStyle::Notable, 0.0, 0.0)
    };
    let graph = graph(
        Game::Poe2,
        vec![
            named(10, "Autumn Forest", &[]),
            named(11, "Spring Forest", &[]),
            named(12, "Viridi's Boon", &[10, 11]),
        ],
        &[],
    );
    assert_eq!(
        missing_unlock_nodes(&graph, &set(&[]), 12),
        ["Autumn Forest", "Spring Forest"]
    );
    assert_eq!(
        missing_unlock_nodes(&graph, &set(&[10]), 12),
        ["Spring Forest"]
    );
    assert_eq!(
        missing_unlock_nodes(&graph, &set(&[10, 11]), 12),
        Vec::<String>::new()
    );
    assert_eq!(
        missing_unlock_nodes(&graph, &set(&[]), 10),
        Vec::<String>::new()
    );
}
