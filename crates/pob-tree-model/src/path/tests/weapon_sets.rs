//! The paths of the `PoE` 2 weapon sets.

use super::{chain_graph, kinds_graph, path_with_sets, set};
use crate::layout::{NodeStyle, TreeGraph};
use crate::overlay::WeaponSet;
use crate::path::count_unallocated_nodes;

#[test]
fn isolates_the_sets_and_promotes_a_weapon_set_branch_in_the_main_tree() {
    // Chain 1 (main) - 2 (set 1) - 3 (set 1) - 4 (target).
    let graph = chain_graph();
    let allocated = [1, 2, 3];
    let set1 = [2, 3];
    // Set 1 continues from its node 3.
    assert_eq!(
        path_with_sets(&graph, 4, &allocated, Some(WeaponSet::First), &set1),
        Some(vec![4])
    );
    // Set 2 can start only from the main node 1, and no unallocated route connects 1 to 4
    // without the mastery, the class start, or the nodes of set 1.
    assert_eq!(
        path_with_sets(&graph, 4, &allocated, Some(WeaponSet::Second), &set1),
        None
    );
    // The main tree takes the branch [2, 3] of set 1 with the target 4, for 1 point.
    let promoted = path_with_sets(&graph, 4, &allocated, None, &set1);
    assert_eq!(promoted, Some(vec![2, 3, 4]));
    assert_eq!(count_unallocated_nodes(&[2, 3, 4], &set(&allocated)), 1);
}

/// 1 - 2 - 3 (keystone) - 4, and 1 - 5 (socket) - 6.
fn global_graph() -> TreeGraph {
    use NodeStyle::{Keystone, Normal, Socket};
    kinds_graph(
        &[
            (1, Normal),
            (2, Normal),
            (3, Keystone),
            (4, Normal),
            (5, Socket),
            (6, Normal),
        ],
        &[(1, 2), (2, 3), (3, 4), (1, 5), (5, 6)],
    )
}

#[test]
fn blocks_main_tree_nodes_behind_weapon_set_nodes_in_a_set() {
    let graph = global_graph();
    let set1 = Some(WeaponSet::First);
    assert_eq!(path_with_sets(&graph, 3, &[1], set1, &[]), None);
    assert_eq!(path_with_sets(&graph, 3, &[1, 2], set1, &[2]), None);
    assert_eq!(path_with_sets(&graph, 4, &[1], set1, &[]), None);
    assert_eq!(
        path_with_sets(&graph, 3, &[1, 2], None, &[2]),
        Some(vec![2, 3])
    );
}

#[test]
fn ends_a_set_path_at_a_main_tree_node_but_does_not_cross_it() {
    let graph = global_graph();
    let set1 = Some(WeaponSet::First);
    assert_eq!(path_with_sets(&graph, 5, &[1], set1, &[]), Some(vec![5]));
    assert_eq!(path_with_sets(&graph, 6, &[1], set1, &[]), None);
    assert_eq!(path_with_sets(&graph, 6, &[1], None, &[]), Some(vec![5, 6]));
    assert_eq!(path_with_sets(&graph, 6, &[1, 5], set1, &[]), Some(vec![6]));
}

#[test]
fn promotes_a_mastery_anchor_branch_and_prefers_main_anchors() {
    use NodeStyle::{Mastery, Normal};
    // 1 (main) - 2 (set 1) - 3 (mastery), and 3 - 4 (main).
    let graph = kinds_graph(
        &[(1, Normal), (2, Normal), (3, Mastery), (4, Normal)],
        &[(1, 2), (2, 3), (3, 4)],
    );
    // The mastery takes the main node 4 over the set node 2.
    assert_eq!(
        path_with_sets(&graph, 3, &[1, 2, 4], None, &[2]),
        Some(vec![3])
    );
    // Without 4, the mastery promotes the branch of set 1 back to the main tree.
    assert_eq!(
        path_with_sets(&graph, 3, &[1, 2], None, &[2]),
        Some(vec![2, 3])
    );
}
