//! Start-node migration and pruning when the character class or ascendancy changes.

use pob_core::build_xml::{BuildDocument, TreeSpec};
use pob_data_gen::tree::{NodeKind, PassiveTreeData, TreeNode};
use pob_poe1::calc::ClusterSubgraphs;

use super::cluster::neighbors_with_clusters;
use super::weapon_sets::{reachable_allocated_with, remove_from_weapon_sets};
use super::{root_nodes, root_nodes_for};
use crate::evaluate::active_spec;

/// Previous class and ascendancy captured before header updates are applied.
pub(in crate::state) struct OldClassState {
    class_id: Option<u32>,
    ascendancy_name: Option<String>,
}

impl OldClassState {
    /// Captures the class id and ascendancy name from `doc` and `tree` before an edit.
    pub(in crate::state) fn capture(doc: &BuildDocument, tree: &PassiveTreeData) -> Self {
        let spec = active_spec(doc);
        let class_id = spec.and_then(|s| s.class_id).or_else(|| {
            let name = doc.meta.class_name.as_deref()?;
            tree.classes
                .iter()
                .find(|c| c.name.eq_ignore_ascii_case(name))
                .map(|c| c.id)
        });
        let ascendancy_name = doc.meta.ascend_class_name.clone().or_else(|| {
            let cid = class_id?;
            let aid = usize::try_from(spec?.ascend_class_id?.checked_sub(1)?).ok()?;
            tree.classes
                .iter()
                .find(|c| c.id == cid)?
                .ascendancies
                .get(aid)
                .map(|asc| asc.name.clone())
        });
        Self {
            class_id,
            ascendancy_name,
        }
    }
}

fn class_start_node(tree: &PassiveTreeData, class_id: Option<u32>) -> Option<u32> {
    let id = class_id?;
    tree.classes
        .iter()
        .find(|cls| cls.id == id)
        .and_then(|cls| cls.start_node)
}

fn ascendancy_name_for(tree: &PassiveTreeData, spec: &TreeSpec) -> Option<String> {
    let cid = spec.class_id?;
    let aid = usize::try_from(spec.ascend_class_id?.checked_sub(1)?).ok()?;
    tree.classes
        .iter()
        .find(|cls| cls.id == cid)?
        .ascendancies
        .get(aid)
        .map(|asc| asc.name.clone())
}

fn ascendancy_start_node(tree: &PassiveTreeData, asc_name: &str) -> Option<u32> {
    tree.nodes
        .iter()
        .find(|node| {
            node.kind == NodeKind::AscendancyStart
                && node
                    .ascendancy_name
                    .as_deref()
                    .is_some_and(|name| name.eq_ignore_ascii_case(asc_name))
        })
        .map(|node| node.id)
}

fn opt_eq_ignore_ascii_case(a: Option<&str>, b: Option<&str>) -> bool {
    match (a, b) {
        (Some(x), Some(y)) => x.eq_ignore_ascii_case(y),
        (None, None) => true,
        _ => false,
    }
}

fn is_removed_asc_node(node: &TreeNode, old_asc: Option<&str>, new_asc: Option<&str>) -> bool {
    if node.kind == NodeKind::AscendancyStart {
        return !opt_eq_ignore_ascii_case(node.ascendancy_name.as_deref(), new_asc);
    }
    let Some(old_name) = old_asc else {
        return false;
    };
    node.ascendancy_name
        .as_deref()
        .is_some_and(|name| name.eq_ignore_ascii_case(old_name))
}

fn push_unique(nodes: &mut Vec<u32>, id: Option<u32>) {
    if let Some(id) = id
        && !nodes.contains(&id)
    {
        nodes.push(id);
    }
}

/// Swaps class/ascendancy start nodes, drops old ascendancy nodes, and prunes disconnected nodes.
pub(in crate::state) fn migrate_class_nodes(
    spec: &mut TreeSpec,
    tree: &PassiveTreeData,
    subgraphs: Option<&ClusterSubgraphs>,
    old: &OldClassState,
    class_changed: bool,
    asc_changed: bool,
) {
    if !class_changed && !asc_changed {
        return;
    }
    let old_class_start = class_start_node(tree, old.class_id);
    let new_class_start = class_start_node(tree, spec.class_id);
    let new_asc_name = ascendancy_name_for(tree, spec);
    let new_asc_start = new_asc_name
        .as_deref()
        .and_then(|name| ascendancy_start_node(tree, name));

    let old_roots = root_nodes_for(tree, spec, old.class_id);
    let linked_before = (!old_roots.is_empty()).then(|| {
        reachable_allocated_with(tree, &old_roots, spec, |id| {
            neighbors_with_clusters(tree, subgraphs, id)
        })
    });

    let before_nodes = spec.nodes.clone();
    if class_changed {
        spec.nodes.retain(|&id| {
            if Some(id) == new_class_start {
                return true;
            }
            Some(id) != old_class_start
                && tree.node(id).is_none_or(|node| {
                    node.kind != NodeKind::ClassStart && node.ascendancy_name.is_none()
                })
        });
    } else if asc_changed {
        spec.nodes.retain(|&id| {
            tree.node(id).is_none_or(|node| {
                !is_removed_asc_node(
                    node,
                    old.ascendancy_name.as_deref(),
                    new_asc_name.as_deref(),
                )
            })
        });
    }

    push_unique(&mut spec.nodes, new_class_start);
    push_unique(&mut spec.nodes, new_asc_start);

    let roots = root_nodes(tree, spec);
    if let (false, Some(before)) = (roots.is_empty(), linked_before) {
        let linked_after = reachable_allocated_with(tree, &roots, spec, |id| {
            neighbors_with_clusters(tree, subgraphs, id)
        });
        spec.nodes
            .retain(|id| !before.contains(id) || linked_after.contains(id));
    }

    let removed: Vec<u32> = before_nodes
        .into_iter()
        .filter(|id| !spec.nodes.contains(id))
        .collect();
    if !removed.is_empty() {
        remove_from_weapon_sets(spec, &removed);
        spec.mastery_effects
            .retain(|(mastery, _)| !removed.contains(mastery));
    }
}
