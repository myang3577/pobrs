//! Variant choices of `PoE` 2 multiple-choice variant nodes (`PassiveSpec:SwitchVariantNode`),
//! and the nodes that show only with a variant, such as the passives of a Warband.

use std::collections::BTreeMap;

use pob_core::build_xml::{TreeSpec, Unmodeled, VariantOverride};
use pob_data_gen::tree::{PassiveTreeData, TreeNode};
use pob_poe1::calc::ClusterSubgraphs;

use super::super::{
    UnallocationGraph, apply_nodes_allocation, forget_node_choices, neighbors_with_clusters,
    reachable_allocated_with, root_nodes, validate_node_target, validate_weapon_set,
};
use super::clear_locked_attributes;
use crate::build_state::edit::{active_spec_mut, not_found};
use crate::evaluate::active_spec;
use crate::{BuildError, BuildState};

/// The effect ID of the variant that `spec` chose for `node_id`.
#[must_use]
pub(in crate::build_state::passive) fn chosen_variant(
    spec: &TreeSpec,
    node_id: u32,
) -> Option<u32> {
    spec.variant_overrides
        .iter()
        .find(|entry| entry.node_id == node_id)
        .map(|entry| entry.effect_id)
}

/// Chooses the variant `effect_id` for `node_id`. Like upstream, the overrides are in node order.
pub(in crate::build_state::passive) fn set_variant(
    spec: &mut TreeSpec,
    node_id: u32,
    effect_id: u32,
) {
    if let Some(entry) = spec
        .variant_overrides
        .iter_mut()
        .find(|entry| entry.node_id == node_id)
    {
        entry.effect_id = effect_id;
        return;
    }
    spec.variant_overrides.push(VariantOverride {
        node_id,
        effect_id,
        unmodeled: Unmodeled::default(),
    });
    spec.variant_overrides.sort_by_key(|entry| entry.node_id);
}

/// Removes the variant choices of `ids` (`PassiveSpec:DeallocSingleNode`).
pub(in crate::build_state::passive) fn clear_variants(spec: &mut TreeSpec, ids: &[u32]) {
    spec.variant_overrides
        .retain(|entry| !ids.contains(&entry.node_id));
}

/// Gives the variant nodes among `ids` that have no choice their first variant, as an allocation
/// of upstream does (`PassiveSpec:AllocNode`).
pub(in crate::build_state::passive) fn choose_first_variants(
    spec: &mut TreeSpec,
    tree: &PassiveTreeData,
    ids: &[u32],
) {
    for &id in ids {
        let first = tree.node(id).and_then(|node| node.variants.first());
        if let Some(first) = first
            && chosen_variant(spec, id).is_none()
        {
            set_variant(spec, id, first.effect_id);
        }
    }
}

/// Whether `node` shows: it needs no variant, or its variant node is allocated with the variant
/// that it needs. A preview node shows while its variant node has no variant
/// (`PassiveSpec:IsNodeVariantVisible`).
#[must_use]
fn is_variant_visible(spec: &TreeSpec, node: &TreeNode) -> bool {
    let Some(requirement) = node.variant_requirement else {
        return true;
    };
    let chosen = spec
        .nodes
        .contains(&requirement.node_id)
        .then(|| chosen_variant(spec, requirement.node_id))
        .flatten();
    requirement.effect_id == chosen
}

/// Whether `spec` can keep `node` allocated. A preview node is never allocated.
fn can_allocate(spec: &TreeSpec, node: &TreeNode) -> bool {
    node.variant_requirement
        .is_none_or(|requirement| requirement.effect_id.is_some())
        && is_variant_visible(spec, node)
}

/// Rejects the unallocated nodes among `ids` that `spec` cannot allocate: preview nodes, and
/// nodes that need a variant that `spec` did not choose. Upstream gives them no path
/// (`PassiveSpec:GetAllocationPath`), so `PassiveSpec:AllocNode` does not allocate them.
pub(in crate::build_state::passive) fn ensure_allocatable(
    spec: &TreeSpec,
    tree: &PassiveTreeData,
    ids: &[u32],
) -> Result<(), BuildError> {
    let blocked = ids.iter().find(|&&id| {
        !spec.nodes.contains(&id) && tree.node(id).is_some_and(|node| !can_allocate(spec, node))
    });
    match blocked {
        Some(id) => Err(BuildError::InvalidInput(format!(
            "node {id} needs a variant that the spec did not choose"
        ))),
        None => Ok(()),
    }
}

/// The allocated nodes that need a variant that `spec` did not choose
/// (`PassiveSpec:BuildAllDependsAndPaths`).
pub(in crate::build_state::passive) fn hidden_allocated(
    spec: &TreeSpec,
    tree: &PassiveTreeData,
) -> Vec<u32> {
    spec.nodes
        .iter()
        .copied()
        .filter(|&id| tree.node(id).is_some_and(|node| !can_allocate(spec, node)))
        .collect()
}

/// Chooses the variant of each allocated variant node without a choice from the allocated nodes
/// that need one, as older builds and passive links have only the node IDs
/// (`PassiveSpec:RestoreVariantsFromAllocations`). Nodes that need different variants choose none.
pub(in crate::build_state::passive) fn restore_variants_from_allocations(
    spec: &mut TreeSpec,
    tree: &PassiveTreeData,
) {
    let mut inferred: BTreeMap<u32, Option<u32>> = BTreeMap::new();
    for node in spec.nodes.iter().filter_map(|&id| tree.node(id)) {
        let Some(requirement) = node.variant_requirement else {
            continue;
        };
        let Some(effect) = requirement.effect_id else {
            continue;
        };
        if spec.nodes.contains(&requirement.node_id)
            && chosen_variant(spec, requirement.node_id).is_none()
        {
            let entry = inferred.entry(requirement.node_id).or_insert(Some(effect));
            if *entry != Some(effect) {
                *entry = None;
            }
        }
    }
    for (node_id, effect) in inferred {
        if let Some(effect) = effect {
            set_variant(spec, node_id, effect);
        }
    }
}

/// Imports a multiple-choice option stored as a `VariantOverride` on its parent node
/// (`importChoice` in `PassiveSpec:Load`). An explicit allocation of any option of the parent
/// takes precedence.
fn import_choice(spec: &mut TreeSpec, tree: &PassiveTreeData, parent_id: u32, choice_id: u32) {
    let (Some(parent), Some(choice)) = (tree.node(parent_id), tree.node(choice_id)) else {
        return;
    };
    if !(parent.multiple_choice && choice.multiple_choice_option && spec.nodes.contains(&parent_id))
    {
        return;
    }
    let neighbors = tree.neighbors(parent_id);
    if !neighbors.contains(&choice_id) {
        return;
    }
    let has_explicit = neighbors.iter().any(|&id| {
        tree.node(id)
            .is_some_and(|node| node.multiple_choice_option)
            && spec.nodes.contains(&id)
    });
    if !has_explicit {
        spec.nodes.push(choice_id);
    }
}

/// Gives a loaded `PoE` 2 spec the node choices that a load of upstream keeps
/// (`PassiveSpec:Load`): variants that the nodes offer, legacy multiple-choice overrides, the
/// variants that older builds imply, no nodes that need another variant, and the attribute
/// options that the nodes unlock.
pub(crate) fn settle_loaded_choices(spec: &mut TreeSpec, tree: &PassiveTreeData) {
    let mut valid_variants = Vec::with_capacity(spec.variant_overrides.len());
    for entry in std::mem::take(&mut spec.variant_overrides) {
        if tree
            .node(entry.node_id)
            .is_some_and(|node| node.variant(entry.effect_id).is_some())
        {
            valid_variants.push(entry);
        } else {
            import_choice(spec, tree, entry.node_id, entry.effect_id);
        }
    }
    spec.variant_overrides = valid_variants;
    restore_variants_from_allocations(spec, tree);
    let hidden = hidden_allocated(spec, tree);
    spec.nodes.retain(|id| !hidden.contains(id));
    forget_node_choices(spec, &hidden);
    clear_locked_attributes(spec, tree);
}

/// Unallocates the nodes that need a variant that `spec` did not choose, and the nodes that were
/// linked to a root only through them. Then removes the attribute choices that the allocated
/// nodes no longer unlock. Returns the removed nodes.
pub(in crate::build_state::passive) fn settle_choices(
    spec: &mut TreeSpec,
    tree: &PassiveTreeData,
    subgraphs: Option<&ClusterSubgraphs>,
) -> Vec<u32> {
    let mut removed = Vec::new();
    loop {
        let hidden = hidden_allocated(spec, tree);
        if hidden.is_empty() {
            break;
        }
        let roots = root_nodes(tree, spec);
        let linked = |spec: &TreeSpec| {
            reachable_allocated_with(tree, &roots, spec, |id| {
                neighbors_with_clusters(tree, subgraphs, id)
            })
        };
        let before = linked(spec);
        spec.nodes.retain(|id| !hidden.contains(id));
        let after = linked(spec);
        let orphans = before.into_iter().filter(|id| !after.contains(id));
        let gone: Vec<u32> = hidden.iter().copied().chain(orphans).collect();
        spec.nodes.retain(|id| !gone.contains(id));
        forget_node_choices(spec, &gone);
        removed.extend(gone);
    }
    clear_locked_attributes(spec, tree);
    removed
}

impl BuildState {
    /// Chooses the variant `effect_id` of a `PoE` 2 multiple-choice variant node. An unallocated
    /// node is allocated with the nodes of `path`, as the popup of upstream does
    /// (`TreeTab:ModifyVariantPopup`). The nodes that need another variant are unallocated.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, the game data of the build is not loaded, the
    /// build has no passive spec, `weapon_set` is invalid, the node does not offer the variant,
    /// or a node of `path` is unknown.
    pub fn set_node_variant(
        &mut self,
        node_id: u32,
        effect_id: u32,
        path: &[u32],
        weapon_set: u32,
    ) -> Result<(), BuildError> {
        self.recorded(|state| {
            let game = state.active_build_ref()?.game;
            validate_weapon_set(game, weapon_set)?;
            let Some(tree) = state.active_tree()? else {
                return Err(BuildError::GameDataNotLoaded(game));
            };
            if tree
                .node(node_id)
                .and_then(|node| node.variant(effect_id))
                .is_none()
            {
                return Err(BuildError::InvalidInput(format!(
                    "node {node_id} has no variant {effect_id}"
                )));
            }
            for &id in path {
                validate_node_target(Some(tree), None, id)?;
            }
            let mut spec = active_spec(state.active_build_ref()?)
                .cloned()
                .ok_or_else(|| not_found("passive tree spec"))?;
            ensure_allocatable(&spec, tree, path)?;
            set_variant(&mut spec, node_id, effect_id);
            if !spec.nodes.contains(&node_id) {
                let mut ids = path.to_vec();
                if !ids.contains(&node_id) {
                    ids.push(node_id);
                }
                apply_nodes_allocation(
                    &mut spec,
                    UnallocationGraph::of_tree(Some(tree)),
                    &ids,
                    state.allocation_mode(weapon_set),
                )?;
            }
            settle_choices(&mut spec, tree, None);
            *active_spec_mut(state.active_build_mut()?)
                .ok_or_else(|| not_found("passive tree spec"))? = spec;
            Ok(())
        })
    }
}
