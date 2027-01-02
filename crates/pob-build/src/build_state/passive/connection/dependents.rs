//! The nodes that an unallocated node takes with it (`node.depends`).

use std::collections::HashSet;

use pob_core::build_xml::TreeSpec;
use pob_core::tree_annotations::UnconnectedNodes;
use pob_data_gen::tree::PassiveTreeData;
use pob_poe1::calc::ClusterSubgraphs;

use super::super::choices::settle_choices;
use super::super::weapon_sets::{
    is_unlocked, reachable_allocated_with, remove_from_weapon_sets, unallocate_orphans,
};
use super::super::{forget_node_choices, neighbors_with_clusters, root_nodes};
use crate::BuildError;

/// The passive tree of a spec and what it needs to unallocate a node: the mounted `PoE` 1 cluster
/// subgraphs and the nodes that jewels let the spec allocate without a path.
#[derive(Debug, Clone, Copy)]
pub(in crate::build_state::passive) struct UnallocationGraph<'a> {
    pub(in crate::build_state::passive) tree: Option<&'a PassiveTreeData>,
    pub(in crate::build_state::passive) subgraphs: Option<&'a ClusterSubgraphs>,
    pub(in crate::build_state::passive) unconnected: &'a [UnconnectedNodes],
}

impl<'a> UnallocationGraph<'a> {
    /// The graph of `tree` without cluster subgraphs or nodes that jewels hold.
    pub(in crate::build_state::passive) const fn of_tree(
        tree: Option<&'a PassiveTreeData>,
    ) -> Self {
        Self {
            tree,
            subgraphs: None,
            unconnected: &[],
        }
    }
}

/// Unallocates `node_id` and the nodes that were held only through it: the nodes linked to a root
/// only through it, the nodes that it unlocks, and the nodes that a jewel lets the spec allocate
/// without a path when its socket goes (see [`held_nodes`]).
///
/// Returns every removed node ID (`node_id` first, then orphaned nodes in sorted order).
/// Nodes that were not held before stay as they are.
pub(in crate::build_state::passive) fn unallocate_node(
    spec: &mut TreeSpec,
    graph: UnallocationGraph<'_>,
    node_id: u32,
) -> Result<Vec<u32>, BuildError> {
    if graph
        .tree
        .is_some_and(|tree| root_nodes(tree, spec).contains(&node_id))
    {
        return Err(BuildError::InvalidInput(
            "the class start node cannot be unallocated".to_owned(),
        ));
    }
    Ok(unallocate_nodes(spec, graph, &[node_id]))
}

/// Unallocates `node_ids`, which are not roots, and the nodes that were held only through them
/// (upstream `PassiveSpec:DeallocSingleNode`, then `BuildAllDependsAndPaths`).
///
/// Returns every removed node ID (`node_ids` first, then orphaned nodes in sorted order).
pub(in crate::build_state::passive) fn unallocate_nodes(
    spec: &mut TreeSpec,
    graph: UnallocationGraph<'_>,
    node_ids: &[u32],
) -> Vec<u32> {
    let UnallocationGraph {
        tree,
        subgraphs,
        unconnected,
    } = graph;
    let roots = tree.map(|tree| (tree, root_nodes(tree, spec)));
    let held = |spec: &TreeSpec, tree: &PassiveTreeData, roots: &[u32]| {
        let linked = reachable_allocated_with(tree, roots, spec, |id| {
            neighbors_with_clusters(tree, subgraphs, id)
        });
        held_nodes(spec, tree, linked, unconnected)
    };
    let held_before = roots.as_ref().map(|(tree, roots)| held(spec, tree, roots));
    spec.nodes.retain(|id| !node_ids.contains(id));
    remove_from_weapon_sets(spec, node_ids);
    let mut removed = node_ids.to_vec();
    if let (Some((tree, roots)), Some(before)) = (&roots, held_before) {
        removed.extend(unallocate_orphans(spec, before, |spec| {
            held(spec, tree, roots)
        }));
    }
    forget_node_choices(spec, &removed);
    if let Some((tree, _)) = roots {
        removed.extend(settle_choices(spec, tree, subgraphs));
    }
    removed
}

/// The allocated nodes of `spec` that stay allocated: the `linked` nodes, which have a path to a
/// root, and the nodes that something else holds (see [`UnconnectedNodes`]). Like upstream
/// (`PassiveSpec:BuildAllDependsAndPaths`), such a node goes when its last holder goes. A keystone
/// that a jewel holds can hold nodes itself. Nothing holds a node whose unlock constraint is unmet.
fn held_nodes(
    spec: &TreeSpec,
    tree: &PassiveTreeData,
    linked: Vec<u32>,
    unconnected: &[UnconnectedNodes],
) -> HashSet<u32> {
    let mut held: HashSet<u32> = linked.into_iter().collect();
    loop {
        let supported: Vec<u32> = unconnected
            .iter()
            .filter(|support| support.holders.iter().all(|id| held.contains(id)))
            .flat_map(|support| &support.node_ids)
            .copied()
            .filter(|&id| {
                spec.nodes.contains(&id) && !held.contains(&id) && is_unlocked(tree, spec, id)
            })
            .collect();
        if supported.is_empty() {
            return held;
        }
        held.extend(supported);
    }
}
