//! Node clicks and the rules of the global nodes in a weapon set.

use pob_core::Game;

use super::{chain_graph, kinds_graph, set};
use crate::layout::{GraphNode, NodeStyle, TreeGraph};
use crate::overlay::{WeaponSet, WeaponSetNodes};
use crate::path::{GlobalNodeBlock, NodeClick, PathFinder, UnconnectedNodes};
use crate::test_support::{graph, node};

/// 1 - 10 (a node of `kind`), 3 - 10, and 7 with no edge.
fn global_graph(kind: NodeStyle) -> TreeGraph {
    kinds_graph(
        &[
            (1, NodeStyle::Normal),
            (3, NodeStyle::Normal),
            (7, NodeStyle::Normal),
            (10, kind),
        ],
        &[(1, 10), (3, 10)],
    )
}

/// The block of a click on node 10 in `mode`.
fn block(
    graph: &TreeGraph,
    allocated: &[u32],
    sets: &WeaponSetNodes,
    mode: Option<WeaponSet>,
) -> Option<GlobalNodeBlock> {
    let allocated = set(allocated);
    PathFinder::new(graph, &allocated, sets, &UnconnectedNodes::default()).global_block(10, mode)
}

fn blocked(warning: &str, tip: &str) -> GlobalNodeBlock {
    GlobalNodeBlock {
        warning: warning.to_owned(),
        tip: tip.to_owned(),
    }
}

#[test]
fn blocks_a_global_node_in_a_weapon_set() {
    let keystone = global_graph(NodeStyle::Keystone);
    let none = WeaponSetNodes::default();
    let set1 = Some(WeaponSet::First);
    assert_eq!(
        block(&keystone, &[1], &none, set1),
        Some(blocked(
            "Cannot allocate keystones while weapon set 1 is selected",
            "Tip: Switch to main tree (Alt+scroll) to allocate keystones",
        ))
    );
    let notable = global_graph(NodeStyle::Notable);
    assert_eq!(block(&notable, &[1], &none, set1), None);
    // No path reaches the keystone from 7.
    assert_eq!(block(&keystone, &[7], &none, set1), None);
}

#[test]
fn blocks_a_global_node_next_to_the_nodes_of_a_weapon_set() {
    let sets = WeaponSetNodes {
        first: set(&[3]),
        ..WeaponSetNodes::default()
    };
    assert_eq!(
        block(&global_graph(NodeStyle::Socket), &[1, 3], &sets, None),
        Some(blocked(
            "Cannot allocate jewel sockets - connected to weapon set nodes",
            "Tip: Deallocate weapon set nodes in the connection path to allow allocation",
        ))
    );
    assert_eq!(
        block(&global_graph(NodeStyle::Keystone), &[1, 7], &sets, None),
        None
    );
}

#[test]
fn keeps_an_allocated_main_tree_global_node_from_a_weapon_set() {
    let keystone = global_graph(NodeStyle::Keystone);
    let none = WeaponSetNodes::default();
    assert_eq!(
        block(&keystone, &[10], &none, Some(WeaponSet::Second)),
        Some(blocked(
            "Cannot deallocate global keystones from weapon set 2",
            "Tip: Switch to main tree (Alt+scroll) to deallocate keystones",
        ))
    );
    assert_eq!(block(&keystone, &[10], &none, None), None);
    let set2 = WeaponSetNodes {
        second: set(&[10]),
        ..WeaponSetNodes::default()
    };
    assert_eq!(
        block(&keystone, &[10], &set2, Some(WeaponSet::Second)),
        None
    );
}

#[test]
fn allocates_a_keystone_from_the_main_tree_only() {
    let graph = kinds_graph(
        &[(1, NodeStyle::Start), (10, NodeStyle::Keystone)],
        &[(1, 10)],
    );
    let (allocated, sets) = (set(&[1]), WeaponSetNodes::default());
    let none = UnconnectedNodes::default();
    let finder = PathFinder::new(&graph, &allocated, &sets, &none);
    // A path reaches the keystone in the weapon set, so only the rule stops the click.
    assert_eq!(finder.path_in(10, Some(WeaponSet::First)), Some(vec![10]));
    assert_eq!(finder.click(10, Some(WeaponSet::First), None), None);
    assert_eq!(finder.click(10, None, None), Some(NodeClick::Toggle(10)));
}

#[test]
fn allocates_a_path_or_the_trace_that_ends_at_the_node() {
    let graph = chain_graph();
    let (allocated, sets) = (set(&[1]), WeaponSetNodes::default());
    let none = UnconnectedNodes::default();
    let finder = PathFinder::new(&graph, &allocated, &sets, &none);
    assert_eq!(
        finder.click(4, None, None),
        Some(NodeClick::AllocatePath(vec![2, 3, 4]))
    );
    assert_eq!(finder.click(2, None, None), Some(NodeClick::Toggle(2)));
    assert_eq!(finder.click(1, None, None), Some(NodeClick::Toggle(1)));
    assert_eq!(finder.click(9, None, None), None);
    let trace = [2, 3, 4, 7];
    assert_eq!(
        finder.click(7, None, Some(&trace)),
        Some(NodeClick::AllocatePath(trace.to_vec()))
    );
    // A trace that ends elsewhere does not change the click.
    assert_eq!(
        finder.click(3, None, Some(&trace)),
        Some(NodeClick::AllocatePath(vec![2, 3]))
    );
}

#[test]
fn allocates_an_ascendancy_node_in_the_main_tree_on_a_weapon_set_click() {
    let mut nodes = vec![node(1, NodeStyle::Normal, 0.0, 0.0)];
    nodes.push(GraphNode {
        ascendancy_name: Some("Oracle".to_owned()),
        ..node(2, NodeStyle::Normal, 1.0, 0.0)
    });
    let graph = graph(Game::Poe2, nodes, &[]);
    let (allocated, sets) = (set(&[]), WeaponSetNodes::default());
    let none = UnconnectedNodes::default();
    let finder = PathFinder::new(&graph, &allocated, &sets, &none);
    let second = WeaponSet::Second;
    assert_eq!(finder.weapon_set_click_mode(1, second), Some(second));
    assert_eq!(finder.weapon_set_click_mode(2, second), None);
}

#[test]
fn allocates_a_node_that_a_jewel_supports_alone() {
    let graph = chain_graph();
    let (allocated, sets) = (set(&[1]), WeaponSetNodes::default());
    let unconnected = UnconnectedNodes::new(&graph, &allocated, set(&[4]));
    let finder = PathFinder::new(&graph, &allocated, &sets, &unconnected);
    assert!(finder.allocates_without_path(4));
    assert_eq!(finder.path_in(4, None), Some(vec![4]));
    assert_eq!(finder.click(4, None, None), Some(NodeClick::Toggle(4)));
    // The other nodes keep their paths.
    assert_eq!(
        finder.click(3, None, None),
        Some(NodeClick::AllocatePath(vec![2, 3]))
    );
}

/// Start 1, the chain 1-2-3-4-5, and the long route 1-6-7-8-5.
fn jewel_graph() -> TreeGraph {
    let mut nodes = vec![(1, NodeStyle::Start)];
    nodes.extend((2..=8).map(|id| (id, NodeStyle::Normal)));
    kinds_graph(
        &nodes,
        &[
            (1, 2),
            (2, 3),
            (3, 4),
            (4, 5),
            (1, 6),
            (6, 7),
            (7, 8),
            (8, 5),
        ],
    )
}

#[test]
fn paths_from_the_connected_tree_past_a_node_that_a_jewel_holds_alone() {
    let graph = jewel_graph();
    let sets = WeaponSetNodes::default();
    // A jewel holds 4 alone. 5 is outside its radius.
    let allocated = set(&[1, 4]);
    let unconnected = UnconnectedNodes::new(&graph, &allocated, set(&[4]));
    assert!(unconnected.is_floating(4));
    let finder = PathFinder::new(&graph, &allocated, &sets, &unconnected);
    // The path crosses 4 for free and costs 3 points, not 1.
    assert_eq!(finder.path_in(5, None), Some(vec![2, 3, 4, 5]));
    assert_eq!(
        finder.click(5, None, None),
        Some(NodeClick::AllocatePath(vec![2, 3, 4, 5]))
    );
    assert_eq!(finder.path_in(3, None), Some(vec![2, 3]));
    // Once linked to the start, 4 starts paths again.
    let allocated = set(&[1, 2, 3, 4]);
    let unconnected = UnconnectedNodes::new(&graph, &allocated, set(&[4]));
    assert!(!unconnected.is_floating(4));
    let finder = PathFinder::new(&graph, &allocated, &sets, &unconnected);
    assert_eq!(finder.click(5, None, None), Some(NodeClick::Toggle(5)));
}

#[test]
fn a_mastery_does_not_link_a_node_to_the_start() {
    use NodeStyle::{Mastery, Normal, Notable, Start};
    let graph = kinds_graph(
        &[
            (1, Start),
            (2, Notable),
            (3, Mastery),
            (4, Notable),
            (5, Normal),
        ],
        &[(1, 2), (2, 3), (3, 4), (4, 5)],
    );
    let allocated = set(&[1, 2, 3, 4, 5]);
    let unconnected = UnconnectedNodes::new(&graph, &allocated, set(&[2, 4, 5]));
    assert!(!unconnected.is_floating(2));
    assert!(unconnected.is_floating(4));
    assert!(unconnected.is_floating(5));
}
