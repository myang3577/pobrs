//! The nodes that an unallocated node takes with it (`node.depends`).

use std::collections::HashSet;

use pob_core::build_xml::TreeSpec;
use pob_core::tree_annotations::UnconnectedNodes;
use pob_data_gen::tree::PassiveTreeData;
use pob_poe1::calc::ClusterSubgraphs;

use super::super::choices::settle_choices;
use super::super::weapon_sets::{reachable_allocated_with, remove_from_weapon_sets};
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

/// Unallocates `node_id` and the nodes that were held only through it: the nodes linked to a root
/// only through it, and the nodes that a jewel lets the spec allocate without a path when its
/// socket goes (see [`held_nodes`]).
///
/// Returns every removed node ID (`node_id` first, then orphaned nodes in sorted order).
/// Nodes that were not held before stay as they are.
pub(in crate::build_state::passive) fn unallocate_node(
    spec: &mut TreeSpec,
    graph: UnallocationGraph<'_>,
    node_id: u32,
) -> Result<Vec<u32>, BuildError> {
    let UnallocationGraph {
        tree,
        subgraphs,
        unconnected,
    } = graph;
    let roots = tree.map(|tree| (tree, root_nodes(tree, spec)));
    if roots
        .as_ref()
        .is_some_and(|(_, roots)| roots.contains(&node_id))
    {
        return Err(BuildError::InvalidInput(
            "the class start node cannot be unallocated".to_owned(),
        ));
    }
    let held = |spec: &TreeSpec, tree: &PassiveTreeData, roots: &[u32]| {
        let linked = reachable_allocated_with(tree, roots, spec, |id| {
            neighbors_with_clusters(tree, subgraphs, id)
        });
        held_nodes(spec, linked, unconnected)
    };
    let held_before = roots.as_ref().map(|(tree, roots)| held(spec, tree, roots));
    spec.nodes.retain(|&id| id != node_id);
    remove_from_weapon_sets(spec, &[node_id]);
    let mut removed = vec![node_id];
    if let (Some((tree, roots)), Some(before)) = (&roots, held_before) {
        let after = held(spec, tree, roots);
        let mut orphans: Vec<u32> = before
            .into_iter()
            .filter(|&id| id != node_id && !after.contains(&id))
            .collect();
        orphans.sort_unstable();
        removed.extend(orphans);
        spec.nodes.retain(|id| !removed.contains(id));
    }
    forget_node_choices(spec, &removed);
    if let Some((tree, _)) = roots {
        removed.extend(settle_choices(spec, tree, subgraphs));
    }
    Ok(removed)
}

/// The allocated nodes of `spec` that stay allocated: the `linked` nodes, which have a path to a
/// root, and the nodes that a jewel in a linked socket lets the spec allocate without a path.
/// Like upstream (`PassiveSpec:BuildAllDependsAndPaths`), such a node goes when the last linked
/// socket that supports it goes.
fn held_nodes(spec: &TreeSpec, linked: Vec<u32>, unconnected: &[UnconnectedNodes]) -> HashSet<u32> {
    let mut held: HashSet<u32> = linked.into_iter().collect();
    let supported: Vec<u32> = unconnected
        .iter()
        .filter(|support| held.contains(&support.socket_id))
        .flat_map(|support| &support.node_ids)
        .copied()
        .filter(|id| spec.nodes.contains(id))
        .collect();
    held.extend(supported);
    held
}
