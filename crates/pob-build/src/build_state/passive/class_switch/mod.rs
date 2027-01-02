//! Start-node migration and pruning when the character class or ascendancy changes.

#[cfg(test)]
mod class_ids_tests;
mod options;
mod select;
#[cfg(test)]
mod select_tests;
#[cfg(test)]
pub(super) mod tests;

pub use options::{
    AscendancyOption, ClassOption, ClassPick, class_options, find_class, selected_class,
};
pub use select::ClassChange;

use pob_core::Game;
use pob_core::build_xml::{BuildDocument, TreeSpec};
use pob_data_gen::tree::{NodeKind, PassiveTreeData, TreeAscendancy, TreeClass, TreeNode};
use pob_poe1::calc::ClusterSubgraphs;

use super::cluster::neighbors_with_clusters;
use super::weapon_sets::{reachable_allocated_with, unallocate_orphans};
use super::{forget_node_choices, root_nodes, root_nodes_for, settle_choices};
use crate::evaluate::active_spec;

/// Previous class and ascendancy captured before header updates are applied.
pub(in crate::build_state) struct OldClassState {
    class_start: Option<u32>,
    /// Upstream ID of the ascendancy whose nodes the ascendancy uses.
    ascendancy_id: Option<String>,
}

impl OldClassState {
    /// Captures the class and ascendancy from `doc` and `tree` before an edit.
    pub(in crate::build_state) fn capture(doc: &BuildDocument, tree: &PassiveTreeData) -> Self {
        let spec = active_spec(doc);
        let class = spec.and_then(|spec| spec_class(tree, spec)).or_else(|| {
            let name = doc.meta.class_name.as_deref()?;
            tree.classes
                .iter()
                .find(|c| c.name.eq_ignore_ascii_case(name))
        });
        let ascendancies = class.map_or(&[][..], |class| class.ascendancies.as_slice());
        let by_position = spec.and_then(|spec| {
            let position = spec.ascend_class_id?.checked_sub(1)?;
            ascendancies.get(usize::try_from(position).ok()?)
        });
        // The position goes first: two ascendancies of a class can have the same name.
        let ascendancy_id = by_position
            .or_else(|| {
                let name = doc.meta.ascend_class_name.as_deref()?;
                ascendancies
                    .iter()
                    .find(|asc| asc.name.eq_ignore_ascii_case(name))
            })
            .map(|asc| node_ascendancy(asc).to_owned());
        Self {
            class_start: class.and_then(|class| class.start_node),
            ascendancy_id,
        }
    }
}

/// Class of `spec`. `None` when the spec has no class ID or the tree does not know it.
pub(in crate::build_state) fn spec_class<'a>(
    tree: &'a PassiveTreeData,
    spec: &TreeSpec,
) -> Option<&'a TreeClass> {
    match tree.game {
        Game::Poe1 => tree
            .classes
            .iter()
            .find(|class| Some(class.id) == spec.class_id),
        Game::Poe2 => pob_poe2::calc::spec_class(tree, spec),
    }
}

/// Start node of the class of `spec`.
pub(super) fn class_start_node(tree: &PassiveTreeData, spec: &TreeSpec) -> Option<u32> {
    spec_class(tree, spec)?.start_node
}

/// Upstream ID of the ascendancy that names the nodes of the ascendancy of `spec`. Its display
/// name can be the ID of a bloodline: the `PoE` 1 ascendancy `Raider` has the name `Warden`. The
/// `PoE` 2 ascendancy `Abyssal Lich` uses the nodes of `Lich`.
fn ascendancy_id_for<'a>(tree: &'a PassiveTreeData, spec: &TreeSpec) -> Option<&'a str> {
    let position = usize::try_from(spec.ascend_class_id?.checked_sub(1)?).ok()?;
    let asc = spec_class(tree, spec)?.ascendancies.get(position)?;
    Some(node_ascendancy(asc))
}

/// Upstream ID of the ascendancy whose nodes `asc` uses.
fn node_ascendancy(asc: &TreeAscendancy) -> &str {
    asc.node_ascendancy.as_deref().unwrap_or(&asc.id)
}

fn ascendancy_start_node(tree: &PassiveTreeData, ascendancy_id: &str) -> Option<u32> {
    tree.nodes
        .iter()
        .find(|node| {
            node.kind == NodeKind::AscendancyStart
                && node.ascendancy_name.as_deref() == Some(ascendancy_id)
        })
        .map(|node| node.id)
}

/// Start nodes of the class, the ascendancy, and the bloodline of `spec`.
pub(in crate::build_state) fn start_nodes(tree: &PassiveTreeData, spec: &TreeSpec) -> Vec<u32> {
    let mut nodes = Vec::new();
    push_unique(&mut nodes, class_start_node(tree, spec));
    let ascendancy = ascendancy_id_for(tree, spec);
    push_unique(
        &mut nodes,
        ascendancy.and_then(|id| ascendancy_start_node(tree, id)),
    );
    let bloodline = tree.alternate_ascendancy(spec.secondary_ascend_class_id);
    push_unique(&mut nodes, bloodline.and_then(|asc| asc.start_node));
    nodes
}

/// Whether `node` belongs to a secondary ascendancy, which no class or ascendancy change affects.
fn is_bloodline_node(tree: &PassiveTreeData, node: &TreeNode) -> bool {
    tree.alternate_ascendancies
        .iter()
        .any(|asc| node.ascendancy_name.as_ref() == Some(&asc.upstream_id))
}

/// Whether an ascendancy change from `old` to `new` removes the ascendancy node. Ascendancies
/// that use the same nodes keep them, as `Lich` and `Abyssal Lich` do.
fn is_removed_asc_node(node: &TreeNode, old: Option<&str>, new: Option<&str>) -> bool {
    let owner = node.ascendancy_name.as_deref();
    match node.kind {
        NodeKind::AscendancyStart => owner != new,
        _ => owner.is_some() && owner == old && owner != new,
    }
}

fn push_unique(nodes: &mut Vec<u32>, id: Option<u32>) {
    if let Some(id) = id
        && !nodes.contains(&id)
    {
        nodes.push(id);
    }
}

/// Swaps class/ascendancy start nodes, drops old ascendancy nodes, and prunes disconnected nodes.
pub(in crate::build_state) fn migrate_class_nodes(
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
    let old_class_start = old.class_start;
    let new_class_start = class_start_node(tree, spec);
    let new_asc = ascendancy_id_for(tree, spec);
    let new_asc_start = new_asc.and_then(|id| ascendancy_start_node(tree, id));

    let old_roots = root_nodes_for(tree, spec, old_class_start);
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
                    is_bloodline_node(tree, node)
                        || (node.kind != NodeKind::ClassStart && node.ascendancy_name.is_none())
                })
        });
    } else if asc_changed {
        spec.nodes.retain(|&id| {
            tree.node(id).is_none_or(|node| {
                is_bloodline_node(tree, node)
                    || !is_removed_asc_node(node, old.ascendancy_id.as_deref(), new_asc)
            })
        });
    }

    push_unique(&mut spec.nodes, new_class_start);
    push_unique(&mut spec.nodes, new_asc_start);

    let roots = root_nodes(tree, spec);
    if let (false, Some(before)) = (roots.is_empty(), linked_before) {
        unallocate_orphans(spec, before, |spec| {
            reachable_allocated_with(tree, &roots, spec, |id| {
                neighbors_with_clusters(tree, subgraphs, id)
            })
            .into_iter()
            .collect()
        });
    }

    let removed: Vec<u32> = before_nodes
        .into_iter()
        .filter(|id| !spec.nodes.contains(id))
        .collect();
    if !removed.is_empty() {
        forget_node_choices(spec, &removed);
    }
    // Upstream `PassiveSpec:SelectClass` and `SelectAscendClass` rebuild the paths
    // (`BuildAllDependsAndPaths`), which drops the attribute options that removed nodes unlocked.
    settle_choices(spec, tree, subgraphs);
}

/// Returns whether `id` is a class or ascendancy start node in `tree`.
pub(crate) fn is_start_node(tree: &PassiveTreeData, id: u32) -> bool {
    tree.node(id)
        .is_some_and(|node| matches!(node.kind, NodeKind::ClassStart | NodeKind::AscendancyStart))
}
