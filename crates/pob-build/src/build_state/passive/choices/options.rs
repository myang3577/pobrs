//! `PoE` 1 multiple-choice options, such as the Ascendant choices: a spec allocates at most one
//! option of each parent node (`PassiveSpec:AllocNode`).

use pob_core::build_xml::TreeSpec;
use pob_data_gen::tree::PassiveTreeData;

/// The allocated multiple-choice options of `spec` that share a parent with one of `new_ids`, the
/// newly allocated nodes, and that are not in `new_ids`. Allocating an option unallocates them.
pub(in crate::build_state::passive) fn other_options(
    spec: &TreeSpec,
    tree: &PassiveTreeData,
    new_ids: &[u32],
) -> Vec<u32> {
    let is_option = |id: u32| {
        tree.node(id)
            .is_some_and(|node| node.multiple_choice_option)
    };
    let mut others: Vec<u32> = new_ids
        .iter()
        .copied()
        .filter(|&id| is_option(id))
        .flat_map(|id| tree.neighbors(id))
        .filter(|&parent| !is_option(parent))
        .flat_map(|parent| tree.neighbors(parent))
        .filter(|&id| is_option(id) && spec.nodes.contains(&id) && !new_ids.contains(&id))
        .collect();
    others.sort_unstable();
    others.dedup();
    others
}
