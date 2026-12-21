//! Point budgets and per-tree point counts for `PoE 1` and `PoE 2` Atlas loadouts.

use std::collections::{BTreeSet, HashMap};

use pob_data_gen::tree::AtlasTreeData;

use super::super::AtlasLoadout;
use super::is_root;

/// Point usage and budget for an Atlas loadout or a single tree within it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AtlasPoints {
    /// Allocated passive points (excludes free roots and `PoE 2` `free_allocate` nodes).
    pub used: usize,
    /// Point budget from the Atlas tree data (for example `150` in `3.30`, or `269` across all
    /// seven `PoE 2` trees).
    pub budget: usize,
}

impl AtlasPoints {
    /// Returns whether `used` exceeds `budget`.
    #[must_use]
    pub const fn is_over_budget(self) -> bool {
        self.used > self.budget
    }

    /// Returns points remaining within budget (`0` when at or over budget).
    #[must_use]
    pub const fn remaining(self) -> usize {
        self.budget.saturating_sub(self.used)
    }

    /// Returns how many points exceed budget (`0` when within budget).
    #[must_use]
    pub const fn over_budget_by(self) -> usize {
        self.used.saturating_sub(self.budget)
    }
}

/// Point usage and budget for one tree of an Atlas (the main tree or a mechanic sub-tree).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AtlasTreePoints {
    /// Start node ID of the tree.
    pub root: u32,
    /// Sub-tree table ID (for example `"Breach"`), or `None` for the main tree.
    pub subtree_id: Option<String>,
    /// Sub-tree display name (for example `"Atziri's Temple"`), or `None` for the main tree.
    pub name: Option<String>,
    /// Point usage and budget for this tree.
    pub points: AtlasPoints,
}

/// Returns whether `node_id` is a `free_allocate` passive node (costs zero points).
fn is_free_allocate(data: &AtlasTreeData, node_id: u32) -> bool {
    data.tree
        .node(node_id)
        .is_some_and(|node| node.free_allocate)
}

/// Returns whether allocating `node_id` costs a passive point.
fn costs_point(data: &AtlasTreeData, node_id: u32) -> bool {
    !is_root(data, node_id) && !is_free_allocate(data, node_id)
}

/// Returns the combined point budget across the main tree and all sub-trees.
#[must_use]
pub fn total_budget(data: &AtlasTreeData) -> usize {
    data.roots().iter().map(|root| root.points as usize).sum()
}

/// Counts point-costing allocated nodes in `nodes`, excluding roots and `free_allocate` nodes.
fn nodes_points_used(data: &AtlasTreeData, nodes: &BTreeSet<u32>) -> usize {
    nodes.iter().filter(|&&id| costs_point(data, id)).count()
}

/// Returns the number of allocated passive points in `loadout`, excluding free roots and
/// `free_allocate` nodes.
#[must_use]
pub fn points_used(data: &AtlasTreeData, loadout: &AtlasLoadout) -> usize {
    nodes_points_used(data, &loadout.nodes)
}

/// Returns total point usage and budget for an allocated node set against `data`.
///
/// Over-budget allocations are permitted and reported via [`AtlasPoints::is_over_budget`].
#[must_use]
pub fn points_for_nodes(data: &AtlasTreeData, nodes: &BTreeSet<u32>) -> AtlasPoints {
    AtlasPoints {
        used: nodes_points_used(data, nodes),
        budget: total_budget(data),
    }
}

/// Returns total point usage and budget for `loadout` against `data`.
///
/// Over-budget allocations are permitted and reported via [`AtlasPoints::is_over_budget`].
#[must_use]
pub fn points(data: &AtlasTreeData, loadout: &AtlasLoadout) -> AtlasPoints {
    points_for_nodes(data, &loadout.nodes)
}

/// Returns per-tree point usage and budget for `loadout` against `data`, in `data.roots()` order
/// (main tree first, then mechanic sub-trees).
#[must_use]
pub fn tree_points(data: &AtlasTreeData, loadout: &AtlasLoadout) -> Vec<AtlasTreePoints> {
    let mut used_by_root: HashMap<u32, usize> = HashMap::new();
    for &node_id in &loadout.nodes {
        if costs_point(data, node_id)
            && let Some(root) = data.root_of(node_id)
        {
            *used_by_root.entry(root).or_insert(0) += 1;
        }
    }
    data.roots()
        .into_iter()
        .map(|root| AtlasTreePoints {
            root: root.start_node,
            subtree_id: root.subtree.map(|subtree| subtree.id.clone()),
            name: root.subtree.map(|subtree| subtree.name.clone()),
            points: AtlasPoints {
                used: used_by_root.get(&root.start_node).copied().unwrap_or(0),
                budget: root.points as usize,
            },
        })
        .collect()
}
