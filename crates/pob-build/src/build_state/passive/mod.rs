//! Passive tree allocation, unallocation, mastery selection, weapon sets, cluster subgraphs, and
//! class-switch migration.

mod anoint;
mod choices;
mod class_switch;
mod cluster;
mod connection;
mod node_alone;
mod node_power;
mod node_tooltip;
mod tree_url;
mod weapon_sets;

#[cfg(test)]
mod annotations_tests;
#[cfg(test)]
pub(in crate::build_state) mod cluster_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod weapon_sets_tests;

use pob_core::Game;
use pob_core::build_xml::{BuildDocument, TreeSpec};
use pob_data_gen::tree::{NodeKind, PassiveTreeData};

pub(super) use anoint::AnointRankingCache;
pub use anoint::{
    AnointRankEntry, AnointRankResult, AnointRankingBatch, AnointRankingSnapshot, PowerStat,
    anoint_notable_matches, anoint_ranking_workers, anoint_search, rank_anoints,
};
pub(crate) use choices::settle_loaded_choices;
pub use choices::{PassiveAttribute, accepts_tattoos, is_attribute_node, node_tattoos};
use choices::{
    choose_attribute, choose_first_variants, clear_attributes, clear_variants, ensure_allocatable,
    other_options, restore_variants_from_allocations, settle_choices,
};
pub use class_switch::ClassChange;
use class_switch::class_start_node;
pub(crate) use class_switch::is_start_node;
pub(super) use class_switch::{OldClassState, migrate_class_nodes, spec_class, start_nodes};
pub(super) use cluster::cluster_subgraphs_for;
pub(crate) use cluster::convert_legacy_cluster_ids;
use cluster::{neighbors_with_clusters, validate_node_target};
pub use connection::drop_disconnected_nodes;
pub(in crate::build_state) use connection::drop_disconnected_spec_nodes;
use connection::{UnallocationGraph, toggle_unconnected_nodes, unallocate_node};
pub use node_power::{
    ClusterNotablePower, NodePowerEntry, NodePowerRequest, NodePowerResult, NodePowerSnapshot,
    PowerMetric, node_power_workers,
};
pub(super) use node_power::{NodePowerCache, stat_value, unallocated_within};
pub(crate) use tree_url::decode_legacy_url;
use weapon_sets::{
    assign_weapon_set, ensure_weapon_set_allocatable, other_weapon_set_siblings, promote_branch,
    reachable_allocated_with, remove_from_weapon_sets, validate_weapon_set,
};

use super::BuildState;
use super::edit::{active_spec_mut, not_found};
use crate::evaluate::{
    CLUSTER_NODE_ID_MIN, active_spec, diff_outputs, evaluate_build_without_granted,
    passive_tree_annotations,
};
use crate::{BuildError, NodeDiffPreview, evaluate_build};

/// How newly allocated nodes join the tree.
#[derive(Debug, Clone, Copy)]
struct AllocationMode {
    /// `0` for the main tree, or `1`/`2` for `PoE` 2 weapon-set points.
    weapon_set: u32,
    /// Attribute of the `PoE` 2 attribute nodes.
    attribute: PassiveAttribute,
}

/// Result of toggling a single passive node in a cloned spec.
struct ToggledSpec {
    spec: TreeSpec,
    allocated: bool,
    removed: Vec<u32>,
}

/// Nodes that root the allocated tree: `class_start` plus any allocated start nodes.
pub(super) fn root_nodes_for(
    tree: &PassiveTreeData,
    spec: &TreeSpec,
    class_start: Option<u32>,
) -> Vec<u32> {
    let allocated_starts = spec
        .nodes
        .iter()
        .copied()
        .filter(|&id| is_start_node(tree, id));
    class_start.into_iter().chain(allocated_starts).collect()
}

/// Nodes that root the allocated tree: the class start and the allocated start nodes.
pub(super) fn root_nodes(tree: &PassiveTreeData, spec: &TreeSpec) -> Vec<u32> {
    root_nodes_for(tree, spec, class_start_node(tree, spec))
}

/// Removes the weapon sets, mastery effects, attributes, and variants of unallocated nodes.
fn forget_node_choices(spec: &mut TreeSpec, removed: &[u32]) {
    remove_from_weapon_sets(spec, removed);
    spec.mastery_effects
        .retain(|(mastery, _)| !removed.contains(mastery));
    clear_attributes(spec, removed);
    clear_variants(spec, removed);
}

/// Toggles one node. Returns whether it is allocated afterwards and any removed node IDs.
fn toggle_spec_node(
    spec: &mut TreeSpec,
    graph: UnallocationGraph<'_>,
    node_id: u32,
    mode: AllocationMode,
) -> Result<(bool, Vec<u32>), BuildError> {
    if spec.nodes.contains(&node_id) {
        let removed = unallocate_node(spec, graph, node_id)?;
        return Ok((false, removed));
    }
    let removed = apply_nodes_allocation(spec, graph.tree, &[node_id], mode)?;
    Ok((true, removed))
}

/// Computes the active spec of `doc` after toggling a node.
fn toggled_spec(
    doc: &BuildDocument,
    graph: UnallocationGraph<'_>,
    node_id: u32,
    mode: AllocationMode,
) -> Result<ToggledSpec, BuildError> {
    let mut spec = active_spec(doc)
        .cloned()
        .ok_or_else(|| not_found("passive tree spec"))?;
    let (allocated, removed) = toggle_spec_node(&mut spec, graph, node_id, mode)?;
    Ok(ToggledSpec {
        spec,
        allocated,
        removed,
    })
}

/// Adds missing nodes to `spec` and applies weapon-set assignment or main-tree promotion. New
/// attribute nodes give the attribute of `mode`. A new multiple-choice option or weapon-set-only
/// node unallocates its conflicting siblings. Returns the unallocated siblings.
fn apply_nodes_allocation(
    spec: &mut TreeSpec,
    tree: Option<&PassiveTreeData>,
    node_ids: &[u32],
    mode: AllocationMode,
) -> Result<Vec<u32>, BuildError> {
    ensure_weapon_set_allocatable(spec, tree, node_ids, mode.weapon_set)?;
    let mut new_ids = Vec::new();
    for &id in node_ids {
        if !spec.nodes.contains(&id) {
            spec.nodes.push(id);
            new_ids.push(id);
        }
    }
    choose_attribute(spec, tree, &new_ids, mode.attribute);
    let mut removed = Vec::new();
    if let Some(tree) = tree {
        choose_first_variants(spec, tree, &new_ids);
        removed = other_options(spec, tree, &new_ids);
        removed.extend(other_weapon_set_siblings(
            spec,
            tree,
            &new_ids,
            mode.weapon_set,
        ));
        removed.sort_unstable();
        removed.dedup();
        spec.nodes.retain(|id| !removed.contains(id));
        forget_node_choices(spec, &removed);
    }
    if mode.weapon_set == 0 {
        promote_branch(spec, tree, node_ids);
    } else {
        assign_weapon_set(spec, tree, &new_ids, mode.weapon_set)?;
    }
    Ok(removed)
}

pub(super) fn spec_and_tree<'a>(
    doc: &'a BuildDocument,
    game_data: &'a crate::GameData,
) -> Result<(&'a TreeSpec, &'a PassiveTreeData), BuildError> {
    let spec = active_spec(doc).ok_or_else(|| not_found("passive tree spec"))?;
    let tree = game_data.tree_for_version(spec.tree_version.as_deref())?;
    Ok((spec, tree))
}

pub(super) fn validate_preview_node(
    doc: &BuildDocument,
    tree: &PassiveTreeData,
    node_id: u32,
) -> Result<(bool, Option<pob_poe1::calc::ClusterSubgraphs>), BuildError> {
    let allocated = active_spec(doc).is_some_and(|spec| spec.nodes.contains(&node_id));
    let subgraphs = (allocated || node_id >= CLUSTER_NODE_ID_MIN)
        .then(|| cluster_subgraphs_for(doc, tree))
        .flatten();
    validate_node_target(Some(tree), subgraphs.as_ref(), node_id)?;
    Ok((allocated, subgraphs))
}

fn validate_mastery_target(
    state: &BuildState,
    node_id: u32,
    effect_id: Option<u32>,
) -> Result<(), BuildError> {
    let Some(tree) = state.active_tree()? else {
        return Ok(());
    };
    let node = tree
        .node(node_id)
        .ok_or_else(|| not_found(format_args!("passive node {node_id}")))?;
    if node.kind != NodeKind::Mastery {
        return Err(BuildError::InvalidInput(format!(
            "node {node_id} is not a mastery node"
        )));
    }
    if let Some(eid) = effect_id
        && !node.mastery_effect_ids.contains(&eid)
    {
        return Err(BuildError::InvalidInput(format!(
            "mastery effect {eid} is not offered by node {node_id}"
        )));
    }
    Ok(())
}

/// Rejects `effect_id` when another allocated mastery node of `spec` already uses it.
fn ensure_mastery_effect_unused(
    spec: &TreeSpec,
    node_id: u32,
    effect_id: u32,
) -> Result<(), BuildError> {
    if spec
        .mastery_effects
        .iter()
        .any(|&(id, active)| id != node_id && active == effect_id && spec.nodes.contains(&id))
    {
        return Err(BuildError::InvalidInput(format!(
            "mastery effect {effect_id} is already assigned to another mastery node"
        )));
    }
    Ok(())
}

fn has_only_mastery_effect(spec: &TreeSpec, node_id: u32, effect_id: u32) -> bool {
    spec.mastery_effects
        .iter()
        .filter(|&&(id, _)| id == node_id)
        .eq([(node_id, effect_id)].iter())
}

fn apply_mastery_effect(spec: &mut TreeSpec, node_id: u32, effect_id: Option<u32>) {
    if let Some(eid) = effect_id
        && has_only_mastery_effect(spec, node_id, eid)
    {
        return;
    }
    spec.mastery_effects.retain(|&(id, _)| id != node_id);
    if let Some(eid) = effect_id {
        spec.mastery_effects.push((node_id, eid));
    }
}

fn preview_data_and_tree(
    state: &BuildState,
    weapon_set: u32,
) -> Result<(&BuildDocument, &crate::GameData, &PassiveTreeData), BuildError> {
    let doc = state.active_build_ref()?;
    validate_weapon_set(doc.game, weapon_set)?;
    let game_data = state
        .game_data(doc.game)
        .ok_or(BuildError::GameDataNotLoaded(doc.game))?;
    let spec_version = active_spec(doc).and_then(|spec| spec.tree_version.as_deref());
    Ok((doc, game_data, game_data.tree_for_version(spec_version)?))
}

impl BuildState {
    /// Tree version of the active spec. It is part of the key of each cached calculation.
    fn active_tree_version(&self) -> Result<String, BuildError> {
        let doc = self.active_build_ref()?;
        let game_data = self
            .game_data(doc.game)
            .ok_or(BuildError::GameDataNotLoaded(doc.game))?;
        let (_, tree) = spec_and_tree(doc, game_data)?;
        Ok(tree.tree_version.clone())
    }

    const fn allocation_mode(&self, weapon_set: u32) -> AllocationMode {
        AllocationMode {
            weapon_set,
            attribute: self.path_attribute,
        }
    }

    /// Allocates a passive node of the active spec, or unallocates it and the nodes that it holds:
    /// the nodes that lose their link to the class start or the last jewel that lets the spec
    /// allocate them without a path. A new `PoE` 1 multiple-choice option replaces the other
    /// options of its parent. `weapon_set` is `0` for the main tree, or `1`/`2` for `PoE` 2
    /// weapon-set points. Returns the new state.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, the build has no passive spec, `weapon_set` is
    /// invalid for the game, loaded game data has no node with this ID, or the node is a start.
    pub fn toggle_passive_node(
        &mut self,
        node_id: u32,
        weapon_set: u32,
    ) -> Result<bool, BuildError> {
        self.recorded(|state| {
            let doc = state.active_build_ref()?;
            validate_weapon_set(doc.game, weapon_set)?;
            let tree = state.active_tree()?;
            let needs_clusters = node_id >= CLUSTER_NODE_ID_MIN
                || active_spec(doc).is_some_and(|spec| spec.nodes.contains(&node_id));
            let subgraphs = needs_clusters
                .then(|| tree.and_then(|t| cluster_subgraphs_for(doc, t)))
                .flatten();
            validate_node_target(tree, subgraphs.as_ref(), node_id)?;
            if let (Some(tree), Some(spec)) = (tree, active_spec(doc)) {
                ensure_allocatable(spec, tree, &[node_id])?;
            }
            let game_data = state.game_data(doc.game);
            let unconnected = tree.zip(game_data).map_or_default(|(tree, game_data)| {
                toggle_unconnected_nodes(doc, tree, game_data, node_id)
            });
            let graph = UnallocationGraph {
                tree,
                subgraphs: subgraphs.as_ref(),
                unconnected: &unconnected,
            };
            let toggled = toggled_spec(doc, graph, node_id, state.allocation_mode(weapon_set))?;
            *active_spec_mut(state.active_build_mut()?)
                .ok_or_else(|| not_found("passive tree spec"))? = toggled.spec;
            Ok(toggled.allocated)
        })
    }

    /// Computes non-mutating stat deltas for toggling one passive node.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, no game data is loaded for the build's game,
    /// the build has no passive spec, `weapon_set` is invalid, or the node ID is unknown.
    pub fn preview_node_toggle(
        &self,
        node_id: u32,
        weapon_set: u32,
    ) -> Result<NodeDiffPreview, BuildError> {
        let (doc, game_data, tree) = preview_data_and_tree(self, weapon_set)?;
        let (allocated, subgraphs) = validate_preview_node(doc, tree, node_id)?;
        let before = self.evaluate_cached_output(doc, game_data)?;
        if !allocated
            && passive_tree_annotations(doc, game_data)?
                .anointed_nodes
                .iter()
                .any(|node| node.node_id == node_id)
        {
            let after = evaluate_build_without_granted(doc, game_data, node_id)?;
            let mut preview = diff_outputs(
                node_id,
                false,
                Vec::new(),
                &game_data.display,
                (&before, &after),
            );
            preview.granted = true;
            return Ok(preview);
        }
        let unconnected = toggle_unconnected_nodes(doc, tree, game_data, node_id);
        let graph = UnallocationGraph {
            tree: Some(tree),
            subgraphs: subgraphs.as_ref(),
            unconnected: &unconnected,
        };
        let toggled = toggled_spec(doc, graph, node_id, self.allocation_mode(weapon_set))?;
        let mut preview_doc = doc.clone();
        *active_spec_mut(&mut preview_doc).ok_or_else(|| not_found("passive tree spec"))? =
            toggled.spec;
        let after = evaluate_build(&preview_doc, game_data)?;
        Ok(diff_outputs(
            node_id,
            toggled.allocated,
            toggled.removed,
            &game_data.display,
            (&before, &after),
        ))
    }

    /// Allocates passive nodes of the active spec. Nodes that are already allocated stay, except
    /// the `PoE` 1 multiple-choice options that a new option of the same parent replaces.
    ///
    /// `weapon_set` is `0` for main tree (promoting any weapon-set nodes on the path back to
    /// main), or `1`/`2` for `PoE` 2 weapon-set points.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, the build has no passive spec, `weapon_set` is
    /// invalid, or loaded game data has no node with one of the IDs.
    pub fn allocate_passive_nodes(
        &mut self,
        node_ids: &[u32],
        weapon_set: u32,
    ) -> Result<(), BuildError> {
        self.recorded(|state| {
            let doc = state.active_build_ref()?;
            validate_weapon_set(doc.game, weapon_set)?;
            let tree = state.active_tree()?;
            let needs_clusters = node_ids.iter().any(|&id| id >= CLUSTER_NODE_ID_MIN);
            let subgraphs = needs_clusters
                .then(|| tree.and_then(|t| cluster_subgraphs_for(doc, t)))
                .flatten();
            for &id in node_ids {
                validate_node_target(tree, subgraphs.as_ref(), id)?;
            }
            let mut spec = active_spec(doc)
                .cloned()
                .ok_or_else(|| not_found("passive tree spec"))?;
            if let Some(tree) = tree {
                ensure_allocatable(&spec, tree, node_ids)?;
            }
            apply_nodes_allocation(&mut spec, tree, node_ids, state.allocation_mode(weapon_set))?;
            *active_spec_mut(state.active_build_mut()?)
                .ok_or_else(|| not_found("passive tree spec"))? = spec;
            Ok(())
        })
    }

    /// Computes non-mutating stat deltas for allocating all `node_ids` together.
    ///
    /// The result names the last ID, which is the target of a path. It is always an allocation.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, no game data is loaded for the build's game,
    /// the build has no passive spec, `node_ids` is empty, `weapon_set` is invalid, or one ID
    /// is unknown.
    pub fn preview_nodes_allocation(
        &self,
        node_ids: &[u32],
        weapon_set: u32,
    ) -> Result<NodeDiffPreview, BuildError> {
        let target = *node_ids
            .last()
            .ok_or_else(|| BuildError::InvalidInput("node list is empty".to_owned()))?;
        let (doc, game_data, tree) = preview_data_and_tree(self, weapon_set)?;
        let needs_clusters = node_ids.iter().any(|&id| id >= CLUSTER_NODE_ID_MIN);
        let subgraphs = needs_clusters
            .then(|| cluster_subgraphs_for(doc, tree))
            .flatten();
        for &id in node_ids {
            validate_node_target(Some(tree), subgraphs.as_ref(), id)?;
        }
        let before = self.evaluate_cached_output(doc, game_data)?;
        let mut preview_doc = doc.clone();
        let spec =
            active_spec_mut(&mut preview_doc).ok_or_else(|| not_found("passive tree spec"))?;
        let removed =
            apply_nodes_allocation(spec, Some(tree), node_ids, self.allocation_mode(weapon_set))?;
        let after = evaluate_build(&preview_doc, game_data)?;
        Ok(diff_outputs(
            target,
            true,
            removed,
            &game_data.display,
            (&before, &after),
        ))
    }

    /// Sets or clears the active mastery effect of an allocated mastery node in the active spec.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, the build has no passive spec, the node is
    /// missing or not a mastery node, the node is not allocated when setting an effect, the effect
    /// ID is not offered by that mastery node, or another allocated mastery already uses it.
    pub fn set_mastery_effect(
        &mut self,
        node_id: u32,
        effect_id: Option<u32>,
    ) -> Result<(), BuildError> {
        self.recorded(|state| {
            validate_mastery_target(state, node_id, effect_id)?;
            let spec = active_spec_mut(state.active_build_mut()?)
                .ok_or_else(|| not_found("passive tree spec"))?;
            if let Some(eid) = effect_id {
                if !spec.nodes.contains(&node_id) {
                    return Err(BuildError::InvalidInput(format!(
                        "mastery node {node_id} is not allocated"
                    )));
                }
                ensure_mastery_effect_unused(spec, node_id, eid)?;
            }
            apply_mastery_effect(spec, node_id, effect_id);
            Ok(())
        })
    }

    /// Computes non-mutating stat deltas for selecting `effect_id` on mastery node `node_id`.
    ///
    /// The preview allocates the mastery node when it is not allocated and replaces any effect
    /// it already has.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, no game data is loaded for the build's game,
    /// the build has no passive spec, the node is missing or not a mastery node, the effect ID is
    /// not offered by that node, or another allocated mastery already uses it.
    pub fn preview_mastery_effect(
        &self,
        node_id: u32,
        effect_id: u32,
    ) -> Result<NodeDiffPreview, BuildError> {
        let (doc, game_data, _) = preview_data_and_tree(self, 0)?;
        validate_mastery_target(self, node_id, Some(effect_id))?;
        let current = active_spec(doc).ok_or_else(|| not_found("passive tree spec"))?;
        ensure_mastery_effect_unused(current, node_id, effect_id)?;
        if current.nodes.contains(&node_id) && has_only_mastery_effect(current, node_id, effect_id)
        {
            return Ok(NodeDiffPreview {
                node_id,
                allocated: true,
                granted: false,
                removed_nodes: Vec::new(),
                deltas: Vec::new(),
            });
        }
        let mut preview_doc = doc.clone();
        let spec =
            active_spec_mut(&mut preview_doc).ok_or_else(|| not_found("passive tree spec"))?;
        if !spec.nodes.contains(&node_id) {
            spec.nodes.push(node_id);
        }
        apply_mastery_effect(spec, node_id, Some(effect_id));
        let before = self.evaluate_cached_output(doc, game_data)?;
        let after = evaluate_build(&preview_doc, game_data)?;
        Ok(diff_outputs(
            node_id,
            true,
            Vec::new(),
            &game_data.display,
            (&before, &after),
        ))
    }

    /// Unallocates every node of the active spec except the class and ascendancy start nodes and
    /// clears the mastery selections and weapon-set lists, like upstream `PassiveSpec:ResetNodes`.
    /// `PoE` 1 tattoos and socketed jewels stay. `PoE` 2 attribute and variant node choices reset,
    /// as the upstream `PoE` 2 Reset Tree button wipes `hashOverrides`. Unlike upstream, the reset
    /// is one undoable edit.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, the game data of the build is not loaded, or the
    /// build has no passive spec.
    pub fn reset_tree(&mut self) -> Result<(), BuildError> {
        self.recorded(|state| {
            let doc = state.active_build_ref()?;
            let game = doc.game;
            let tree = state
                .active_tree()?
                .ok_or(BuildError::GameDataNotLoaded(game))?;
            let spec = active_spec(doc).ok_or_else(|| not_found("passive tree spec"))?;
            let starts: Vec<u32> = spec
                .nodes
                .iter()
                .copied()
                .filter(|&id| is_start_node(tree, id))
                .collect();
            let spec = active_spec_mut(state.active_build_mut()?)
                .ok_or_else(|| not_found("passive tree spec"))?;
            spec.nodes = starts;
            spec.mastery_effects.clear();
            spec.weapon_sets.clear();
            if game == Game::Poe2 {
                spec.attribute_overrides.clear();
                spec.variant_overrides.clear();
            }
            Ok(())
        })
    }
}
