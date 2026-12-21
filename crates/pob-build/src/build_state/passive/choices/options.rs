//! Multiple-choice options (`PoE` 1 Ascendant choices, `PoE` 2 `Path Seeker` and `Traditions of
//! Combat`): a spec allocates at most one option of each parent node (`PassiveSpec:AllocNode`).

use pob_core::build_xml::TreeSpec;
use pob_data_gen::tree::PassiveTreeData;

fn is_option(tree: &PassiveTreeData, id: u32) -> bool {
    tree.node(id)
        .is_some_and(|node| node.multiple_choice_option)
}

fn option_parents(tree: &PassiveTreeData, id: u32) -> Vec<u32> {
    let neighbors = tree.neighbors(id);
    let explicit: Vec<u32> = neighbors
        .iter()
        .copied()
        .filter(|&parent| tree.node(parent).is_some_and(|node| node.multiple_choice))
        .collect();
    if explicit.is_empty() {
        neighbors
            .into_iter()
            .filter(|&parent| !is_option(tree, parent))
            .collect()
    } else {
        explicit
    }
}

/// The allocated multiple-choice options of `spec` that share a parent with one of `new_ids`, the
/// newly allocated nodes, and that are not in `new_ids`. Allocating an option unallocates them.
pub(in crate::build_state::passive) fn other_options(
    spec: &TreeSpec,
    tree: &PassiveTreeData,
    new_ids: &[u32],
) -> Vec<u32> {
    let mut others: Vec<u32> = new_ids
        .iter()
        .copied()
        .filter(|&id| is_option(tree, id))
        .flat_map(|id| option_parents(tree, id))
        .flat_map(|parent| tree.neighbors(parent))
        .filter(|&id| is_option(tree, id) && spec.nodes.contains(&id) && !new_ids.contains(&id))
        .collect();
    others.sort_unstable();
    others.dedup();
    others
}
