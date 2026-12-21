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

#[test]
fn detached_free_quest_node_can_be_allocated_alone() {
    use crate::test_support::{graph, node};
    use pob_core::Game;

    let mut quest = node(99, NodeStyle::Normal, 100.0, 0.0);
    quest.free_allocate = true;
    quest.quest_reward = true;
    let tree = graph(
        Game::Poe2,
        vec![node(1, NodeStyle::Start, 0.0, 0.0), quest],
        &[],
    );
    assert_eq!(path_with_sets(&tree, 99, &[1], None, &[]), Some(vec![99]));
    assert_eq!(
        path_with_sets(&tree, 99, &[1], Some(WeaponSet::First), &[]),
        Some(vec![99])
    );
    assert_eq!(
        path_with_sets(&tree, 99, &[1, 99], None, &[]),
        Some(Vec::new())
    );
}

#[test]
fn only_weapon_set_node_requires_weapon_set_mode() {
    use crate::test_support::{graph, node};
    use pob_core::Game;

    let mut parent = node(50, NodeStyle::Notable, 10.0, 0.0);
    parent.ascendancy_name = Some("Master at Arms".to_owned());
    let mut mastery = node(51, NodeStyle::Notable, 20.0, 0.0);
    mastery.ascendancy_name = Some("Master at Arms".to_owned());
    mastery.only_weapon_set = true;
    mastery.free_allocate = true;
    let tree = graph(Game::Poe2, vec![parent, mastery], &[(50, 51)]);

    // Blocked in main mode, reachable in weapon-set mode.
    assert_eq!(path_with_sets(&tree, 51, &[50], None, &[]), None);
    assert_eq!(
        path_with_sets(&tree, 51, &[50], Some(WeaponSet::First), &[]),
        Some(vec![51])
    );
}

#[test]
fn path_seeker_steps_out_to_main_tree_only_from_allocated_option() {
    use crate::test_support::{graph, node};
    use pob_core::Game;

    let mut seeker = node(16433, NodeStyle::Notable, 0.0, 0.0);
    seeker.ascendancy_name = Some("Pathfinder".to_owned());
    let mut sorceress = node(12795, NodeStyle::Normal, 10.0, 0.0);
    sorceress.ascendancy_name = Some("Pathfinder".to_owned());
    let main_entry = node(4739, NodeStyle::Normal, 20.0, 0.0);
    let main_next = node(4740, NodeStyle::Normal, 30.0, 0.0);
    let tree = graph(
        Game::Poe2,
        vec![seeker, sorceress, main_entry, main_next],
        &[(16433, 12795), (12795, 4739), (4739, 4740)],
    );

    // From allocated Path of the Sorceress, stepping out to the main tree works.
    assert_eq!(
        path_with_sets(&tree, 4739, &[16433, 12795], None, &[]),
        Some(vec![4739])
    );
    assert_eq!(
        path_with_sets(&tree, 4740, &[16433, 12795], None, &[]),
        Some(vec![4739, 4740])
    );
    // Cannot path from the main tree back into an unallocated ascendancy option.
    assert_eq!(path_with_sets(&tree, 12795, &[4739], None, &[]), None);
    // Cannot cross an unallocated ascendancy option to reach the main tree.
    assert_eq!(path_with_sets(&tree, 4739, &[16433], None, &[]), None);
}
