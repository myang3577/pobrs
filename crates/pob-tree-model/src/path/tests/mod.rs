//! Tests of the paths through the tree.

mod clicks;
mod finder;
mod locked;
mod trace;
mod weapon_sets;

use pob_core::Game;

use crate::layout::{NodeStyle, TreeGraph};
use crate::overlay::{WeaponSet, WeaponSetNodes};
use crate::path::{PathFinder, UnconnectedNodes};
use crate::scene::NodeSet;
use crate::test_support::{graph, node};

/// The set of `ids`.
fn set(ids: &[u32]) -> NodeSet {
    ids.iter().copied().collect()
}

/// A `PoE` 2 graph of `nodes` (id and kind) with straight `edges`. Node `id` is at x = `id`.
fn kinds_graph(nodes: &[(u32, NodeStyle)], edges: &[(u32, u32)]) -> TreeGraph {
    let nodes = nodes
        .iter()
        .map(|&(id, kind)| node(id, kind, f64::from(id), 0.0))
        .collect();
    graph(Game::Poe2, nodes, edges)
}

/// The path to `target` in `mode`, with the nodes of weapon set 1 in `set1`.
fn path_with_sets(
    graph: &TreeGraph,
    target: u32,
    allocated: &[u32],
    mode: Option<WeaponSet>,
    set1: &[u32],
) -> Option<Vec<u32>> {
    let allocated = set(allocated);
    let sets = WeaponSetNodes {
        first: set(set1),
        ..WeaponSetNodes::default()
    };
    PathFinder::new(graph, &allocated, &sets, &UnconnectedNodes::default()).path_in(target, mode)
}

/// The path to `target` in the main tree, without weapon sets.
fn path(graph: &TreeGraph, target: u32, allocated: &[u32]) -> Option<Vec<u32>> {
    path_with_sets(graph, target, allocated, None, &[])
}

/// The tree of the path tests. The chain 1-2-3-4 is the long route. The mastery 5 and the
/// class start 6 are short cuts. 9 has no edge.
fn chain_graph() -> TreeGraph {
    use NodeStyle::{Mastery, Normal, Notable, Start};
    kinds_graph(
        &[
            (1, Normal),
            (2, Normal),
            (3, Normal),
            (4, Notable),
            (5, Mastery),
            (6, Start),
            (7, Normal),
            (9, Normal),
        ],
        &[
            (1, 2),
            (2, 3),
            (3, 4),
            (1, 5),
            (5, 4),
            (1, 6),
            (6, 7),
            (7, 4),
        ],
    )
}

/// The tree of the locked node tests. 1 and 3 show. The short route 1-2-3 crosses the notable
/// 2, which needs 9. The long route is 1-4-5-3.
fn locked_graph() -> TreeGraph {
    let mut nodes: Vec<_> = [1, 3, 4, 5, 9]
        .into_iter()
        .map(|id| node(id, NodeStyle::Normal, f64::from(id), 0.0))
        .collect();
    let mut locked = node(2, NodeStyle::Notable, 2.0, 0.0);
    locked.unlock_nodes = vec![9];
    nodes.insert(1, locked);
    graph(Game::Poe2, nodes, &[(1, 2), (2, 3), (1, 4), (4, 5), (5, 3)])
}
