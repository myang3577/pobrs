//! The shortest path to a node in the main tree.

use pob_core::Game;
use pob_data_gen::tree::VariantRequirement;

use super::{chain_graph, locked_graph, path, set};
use crate::layout::NodeStyle;
use crate::path::count_unallocated_nodes;
use crate::test_support::{graph, node};

#[test]
fn returns_only_the_target_next_to_an_allocated_node() {
    let graph = chain_graph();
    assert_eq!(path(&graph, 4, &[3]), Some(vec![4]));
    assert_eq!(path(&graph, 2, &[1]), Some(vec![2]));
}

#[test]
fn returns_the_nodes_from_the_allocated_side_to_the_target() {
    let graph = chain_graph();
    assert_eq!(path(&graph, 4, &[1]), Some(vec![2, 3, 4]));
    assert_eq!(path(&graph, 3, &[1]), Some(vec![2, 3]));
    // The nearest allocated node starts the path.
    assert_eq!(path(&graph, 4, &[1, 2]), Some(vec![3, 4]));
}

#[test]
fn returns_no_path_without_an_allocated_node_or_a_route() {
    let graph = chain_graph();
    assert_eq!(path(&graph, 4, &[]), None);
    assert_eq!(path(&graph, 9, &[1]), None);
    assert_eq!(path(&graph, 4, &[9]), None);
    assert_eq!(path(&graph, 42, &[1]), None);
}

#[test]
fn does_not_start_a_path_from_an_allocated_mastery() {
    let graph = chain_graph();
    // 5 is a mastery next to 4 and 1. Only the mastery is allocated.
    assert_eq!(path(&graph, 4, &[5]), None);
    assert_eq!(path(&graph, 2, &[5]), None);
    // With the normal node 1 also allocated, the path does not use the mastery as a bridge.
    assert_eq!(path(&graph, 4, &[5, 1]), Some(vec![2, 3, 4]));
}

#[test]
fn does_not_cross_masteries_or_class_starts() {
    let graph = chain_graph();
    // Through 5 the path is [5, 4], through 6 and 7 it is [6, 7, 4]. Both are shorter.
    assert_eq!(path(&graph, 4, &[1]), Some(vec![2, 3, 4]));
    assert_eq!(path(&graph, 7, &[1]), Some(vec![2, 3, 4, 7]));
}

#[test]
fn allows_a_mastery_next_to_an_allocated_node_and_no_class_start() {
    let graph = chain_graph();
    assert_eq!(path(&graph, 5, &[4]), Some(vec![5]));
    assert_eq!(path(&graph, 5, &[9]), None);
    assert_eq!(path(&graph, 6, &[1]), None);
}

#[test]
fn returns_no_node_for_an_allocated_target() {
    assert_eq!(path(&chain_graph(), 1, &[1]), Some(Vec::new()));
}

#[test]
fn does_not_cross_or_end_at_a_node_whose_unlock_constraint_is_unmet() {
    let graph = locked_graph();
    assert_eq!(path(&graph, 3, &[1]), Some(vec![4, 5, 3]));
    assert_eq!(path(&graph, 3, &[1, 9]), Some(vec![2, 3]));
    assert_eq!(path(&graph, 2, &[1]), None);
    assert_eq!(path(&graph, 2, &[1, 9]), Some(vec![2]));
}

#[test]
fn does_not_start_from_an_allocated_locked_node_which_still_has_an_empty_path() {
    let graph = locked_graph();
    assert_eq!(path(&graph, 3, &[2]), None);
    assert_eq!(path(&graph, 2, &[2]), Some(Vec::new()));
}

#[test]
fn counts_only_the_unallocated_nodes_of_a_path() {
    assert_eq!(count_unallocated_nodes(&[2, 3, 4], &set(&[1, 2, 3])), 1);
    assert_eq!(count_unallocated_nodes(&[], &set(&[1])), 0);
}

#[test]
fn cannot_allocate_a_variant_preview_or_cross_it() {
    let mut preview = node(14, NodeStyle::Notable, 14.0, 0.0);
    preview.variant_requirement = Some(VariantRequirement {
        node_id: 10,
        effect_id: None,
    });
    let tree = graph(
        Game::Poe2,
        vec![
            node(1, NodeStyle::Start, 1.0, 0.0),
            node(10, NodeStyle::Notable, 10.0, 0.0),
            preview,
            node(15, NodeStyle::Normal, 15.0, 0.0),
        ],
        &[(1, 10), (10, 14), (14, 15)],
    );
    let allocated = set(&[1, 10]);
    let shown = tree.with_choices(&allocated, &[]);
    assert_eq!(path(&shown, 14, &[1, 10]), None);
    assert_eq!(path(&shown, 15, &[1, 10]), None);
    assert_eq!(path(&shown, 10, &[1, 10]), Some(Vec::new()));
}
