//! Passive tree allocation, unallocation, mastery selection, weapon sets, cluster subgraphs, and
//! class-switch migration.

mod anoint;
mod attributes;
#[cfg(test)]
mod attributes_tests;
mod class_switch;
mod cluster;
mod node_power;
mod weapon_sets;

#[cfg(test)]
mod annotations_tests;
#[cfg(test)]
mod class_switch_tests;
#[cfg(test)]
pub(in crate::state) mod cluster_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod weapon_sets_tests;

use pob_core::Game;
use pob_core::build_xml::{BuildDocument, TreeSpec};
use pob_core::tree_url::decode_tree_url;
use pob_data_gen::tree::{NodeKind, PassiveTreeData};
use pob_poe1::calc::ClusterSubgraphs;

pub(super) use anoint::AnointRankingCache;
pub use anoint::{
    AnointRankEntry, AnointRankResult, AnointRankingBatch, AnointRankingSnapshot,
    anoint_ranking_workers, rank_anoints,
};
pub use attributes::{PassiveAttribute, is_attribute_node};
use attributes::{choose_attribute, clear_attributes};
pub(crate) use class_switch::is_start_node;
pub(super) use class_switch::{OldClassState, migrate_class_nodes};
use class_switch::{
    apply_decoded_spec_update, finish_decoded_spec_update, resolve_decoded_tree_url,
};
pub(super) use cluster::cluster_subgraphs_for;
use cluster::{neighbors_with_clusters, validate_node_target};
pub(super) use node_power::NodePowerCache;
pub use node_power::{
    NodePowerBatch, NodePowerEntry, NodePowerResult, NodePowerSnapshot, PowerStat,
    node_power_workers,
};
use weapon_sets::{
    assign_weapon_set, promote_branch, reachable_allocated_with, remove_from_weapon_sets,
    validate_weapon_set,
};

use super::AppState;
use super::edit::{active_spec_mut, not_found};
use crate::evaluate::{CLUSTER_NODE_ID_MIN, active_spec, diff_outputs};
use crate::{AppError, BuildSummary, NodeDiffPreview, UnifiedCalcOutput, evaluate_build};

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

/// Nodes that root the allocated tree for `class_id` plus any allocated start nodes.
pub(super) fn root_nodes_for(
    tree: &PassiveTreeData,
    spec: &TreeSpec,
    class_id: Option<u32>,
) -> Vec<u32> {
    let class_start = class_id
        .and_then(|id| tree.classes.iter().find(|class| class.id == id))
        .and_then(|class| class.start_node);
    let allocated_starts = spec
        .nodes
        .iter()
        .copied()
        .filter(|&id| is_start_node(tree, id));
    class_start.into_iter().chain(allocated_starts).collect()
}

/// Nodes that root the allocated tree: the class start and the allocated start nodes.
pub(super) fn root_nodes(tree: &PassiveTreeData, spec: &TreeSpec) -> Vec<u32> {
    root_nodes_for(tree, spec, spec.class_id)
}

/// Unallocates `node_id` and the nodes that were linked to a root only through it.
///
/// Returns every removed node ID (`node_id` first, then orphaned nodes in sorted order).
/// Nodes that were not linked to a root before stay as they are.
fn unallocate_node(
    spec: &mut TreeSpec,
    tree: Option<&PassiveTreeData>,
    subgraphs: Option<&ClusterSubgraphs>,
    node_id: u32,
) -> Result<Vec<u32>, AppError> {
    let roots = tree.map(|tree| (tree, root_nodes(tree, spec)));
    if roots
        .as_ref()
        .is_some_and(|(_, roots)| roots.contains(&node_id))
    {
        return Err(AppError::InvalidInput(
            "the class start node cannot be unallocated".to_owned(),
        ));
    }
    let linked_before = roots.as_ref().map(|(tree, roots)| {
        reachable_allocated_with(tree, roots, spec, |id| {
            neighbors_with_clusters(tree, subgraphs, id)
        })
    });
    spec.nodes.retain(|&id| id != node_id);
    remove_from_weapon_sets(spec, &[node_id]);
    let mut removed = vec![node_id];
    if let (Some((tree, roots)), Some(before)) = (&roots, linked_before) {
        let after = reachable_allocated_with(tree, roots, spec, |id| {
            neighbors_with_clusters(tree, subgraphs, id)
        });
        removed.extend(
            before
                .into_iter()
                .filter(|&id| id != node_id && !after.contains(&id)),
        );
        spec.nodes.retain(|id| !removed.contains(id));
    }
    forget_node_choices(spec, &removed);
    Ok(removed)
}

/// Removes the weapon sets, mastery effects, and attributes of unallocated nodes.
fn forget_node_choices(spec: &mut TreeSpec, removed: &[u32]) {
    remove_from_weapon_sets(spec, removed);
    spec.mastery_effects
        .retain(|(mastery, _)| !removed.contains(mastery));
    clear_attributes(spec, removed);
}

/// Toggles one node. Returns whether it is allocated afterwards and any removed node IDs.
fn toggle_spec_node(
    spec: &mut TreeSpec,
    tree: Option<&PassiveTreeData>,
    subgraphs: Option<&ClusterSubgraphs>,
    node_id: u32,
    mode: AllocationMode,
) -> Result<(bool, Vec<u32>), AppError> {
    if spec.nodes.contains(&node_id) {
        let removed = unallocate_node(spec, tree, subgraphs, node_id)?;
        return Ok((false, removed));
    }
    apply_nodes_allocation(spec, tree, &[node_id], mode)?;
    Ok((true, Vec::new()))
}

/// Computes the active spec of `doc` after toggling a node.
fn toggled_spec(
    doc: &BuildDocument,
    tree: Option<&PassiveTreeData>,
    subgraphs: Option<&ClusterSubgraphs>,
    node_id: u32,
    mode: AllocationMode,
) -> Result<ToggledSpec, AppError> {
    let mut spec = active_spec(doc)
        .cloned()
        .ok_or_else(|| not_found("passive tree spec"))?;
    let (allocated, removed) = toggle_spec_node(&mut spec, tree, subgraphs, node_id, mode)?;
    Ok(ToggledSpec {
        spec,
        allocated,
        removed,
    })
}

/// Adds missing nodes to `spec` and applies weapon-set assignment or main-tree promotion. New
/// attribute nodes give the attribute of `mode`.
fn apply_nodes_allocation(
    spec: &mut TreeSpec,
    tree: Option<&PassiveTreeData>,
    node_ids: &[u32],
    mode: AllocationMode,
) -> Result<(), AppError> {
    let mut new_ids = Vec::new();
    for &id in node_ids {
        if !spec.nodes.contains(&id) {
            spec.nodes.push(id);
            new_ids.push(id);
        }
    }
    choose_attribute(spec, tree, &new_ids, mode.attribute);
    if mode.weapon_set == 0 {
        promote_branch(spec, tree, node_ids);
    } else {
        assign_weapon_set(spec, tree, &new_ids, mode.weapon_set)?;
    }
    Ok(())
}

pub(super) fn spec_and_tree<'a>(
    doc: &'a BuildDocument,
    bundle: &'a crate::GameBundle,
) -> Result<(&'a TreeSpec, &'a PassiveTreeData), AppError> {
    let spec = active_spec(doc).ok_or_else(|| not_found("passive tree spec"))?;
    let tree = bundle.tree_for_version(spec.tree_version.as_deref())?;
    Ok((spec, tree))
}

fn validate_mastery_target(
    state: &AppState,
    node_id: u32,
    effect_id: Option<u32>,
) -> Result<(), AppError> {
    let Some(tree) = state.active_tree()? else {
        return Ok(());
    };
    let node = tree
        .node(node_id)
        .ok_or_else(|| not_found(format_args!("passive node {node_id}")))?;
    if node.kind != NodeKind::Mastery {
        return Err(AppError::InvalidInput(format!(
            "node {node_id} is not a mastery node"
        )));
    }
    if let Some(eid) = effect_id
        && !node.mastery_effect_ids.contains(&eid)
    {
        return Err(AppError::InvalidInput(format!(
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
) -> Result<(), AppError> {
    if spec
        .mastery_effects
        .iter()
        .any(|&(id, active)| id != node_id && active == effect_id && spec.nodes.contains(&id))
    {
        return Err(AppError::InvalidInput(format!(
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

fn preview_bundle_and_tree(
    state: &AppState,
    weapon_set: u32,
) -> Result<(&BuildDocument, &crate::GameBundle, &PassiveTreeData), AppError> {
    let doc = state.active_build_ref()?;
    validate_weapon_set(doc.game, weapon_set)?;
    let bundle = state
        .bundle(doc.game)
        .ok_or(AppError::BundleNotLoaded(doc.game))?;
    let spec_version = active_spec(doc).and_then(|spec| spec.tree_version.as_deref());
    Ok((doc, bundle, bundle.tree_for_version(spec_version)?))
}

impl AppState {
    const fn allocation_mode(&self, weapon_set: u32) -> AllocationMode {
        AllocationMode {
            weapon_set,
            attribute: self.path_attribute,
        }
    }

    /// Allocates a passive node of the active spec, or unallocates it. Returns the new state.
    ///
    /// `weapon_set` is `0` for the main tree, or `1`/`2` for `PoE` 2 weapon-set points.
    /// Unallocating a node also unallocates nodes that lose their link to the class start,
    /// along with any mastery effects and weapon-set entries among them.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, the build has no passive spec, `weapon_set` is
    /// invalid for the game, loaded game data has no node with this ID, or the node is a start.
    pub fn toggle_passive_node(&mut self, node_id: u32, weapon_set: u32) -> Result<bool, AppError> {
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
            let toggled = toggled_spec(
                doc,
                tree,
                subgraphs.as_ref(),
                node_id,
                state.allocation_mode(weapon_set),
            )?;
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
    ) -> Result<NodeDiffPreview, AppError> {
        let (doc, bundle, tree) = preview_bundle_and_tree(self, weapon_set)?;
        let needs_clusters = node_id >= CLUSTER_NODE_ID_MIN
            || active_spec(doc).is_some_and(|spec| spec.nodes.contains(&node_id));
        let subgraphs = needs_clusters
            .then(|| cluster_subgraphs_for(doc, tree))
            .flatten();
        validate_node_target(Some(tree), subgraphs.as_ref(), node_id)?;
        let before = self.evaluate_cached_output(doc, bundle)?;
        let toggled = toggled_spec(
            doc,
            Some(tree),
            subgraphs.as_ref(),
            node_id,
            self.allocation_mode(weapon_set),
        )?;
        let mut preview_doc = doc.clone();
        *active_spec_mut(&mut preview_doc).ok_or_else(|| not_found("passive tree spec"))? =
            toggled.spec;
        let after = evaluate_build(&preview_doc, bundle)?;
        Ok(diff_outputs(
            node_id,
            toggled.allocated,
            toggled.removed,
            &before,
            &after,
        ))
    }

    /// Allocates passive nodes of the active spec. Nodes that are already allocated stay.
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
    ) -> Result<(), AppError> {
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
    ) -> Result<NodeDiffPreview, AppError> {
        let target = *node_ids
            .last()
            .ok_or_else(|| AppError::InvalidInput("node list is empty".to_owned()))?;
        let (doc, bundle, tree) = preview_bundle_and_tree(self, weapon_set)?;
        let needs_clusters = node_ids.iter().any(|&id| id >= CLUSTER_NODE_ID_MIN);
        let subgraphs = needs_clusters
            .then(|| cluster_subgraphs_for(doc, tree))
            .flatten();
        for &id in node_ids {
            validate_node_target(Some(tree), subgraphs.as_ref(), id)?;
        }
        let before = self.evaluate_cached_output(doc, bundle)?;
        let mut preview_doc = doc.clone();
        let spec =
            active_spec_mut(&mut preview_doc).ok_or_else(|| not_found("passive tree spec"))?;
        apply_nodes_allocation(spec, Some(tree), node_ids, self.allocation_mode(weapon_set))?;
        let after = evaluate_build(&preview_doc, bundle)?;
        Ok(diff_outputs(target, true, Vec::new(), &before, &after))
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
    ) -> Result<(), AppError> {
        self.recorded(|state| {
            validate_mastery_target(state, node_id, effect_id)?;
            let spec = active_spec_mut(state.active_build_mut()?)
                .ok_or_else(|| not_found("passive tree spec"))?;
            if let Some(eid) = effect_id {
                if !spec.nodes.contains(&node_id) {
                    return Err(AppError::InvalidInput(format!(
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
    ) -> Result<NodeDiffPreview, AppError> {
        let (doc, bundle, _) = preview_bundle_and_tree(self, 0)?;
        validate_mastery_target(self, node_id, Some(effect_id))?;
        let current = active_spec(doc).ok_or_else(|| not_found("passive tree spec"))?;
        ensure_mastery_effect_unused(current, node_id, effect_id)?;
        if current.nodes.contains(&node_id) && has_only_mastery_effect(current, node_id, effect_id)
        {
            return Ok(NodeDiffPreview {
                node_id,
                allocated: true,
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
        let before = self.evaluate_cached_output(doc, bundle)?;
        let after = evaluate_build(&preview_doc, bundle)?;
        Ok(diff_outputs(node_id, true, Vec::new(), &before, &after))
    }

    /// Encodes the active passive tree spec into an official passive skill tree URL.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, the build has no passive spec, or the spec cannot
    /// be encoded into a tree URL (for example, missing `class_id`).
    pub fn export_active_tree_url(&self) -> Result<String, AppError> {
        let doc = self.active_build_ref()?;
        let spec = active_spec(doc).ok_or_else(|| not_found("passive tree spec"))?;
        let tree = self
            .bundle(doc.game)
            .map(|bundle| bundle.tree_for_version(spec.tree_version.as_deref()))
            .transpose()?;
        Ok(crate::export::encode_spec_url(spec, tree)?)
    }

    /// Unallocates every node of the active spec except the class and ascendancy start nodes and
    /// clears the mastery selections and weapon-set lists, like upstream `PassiveSpec:ResetNodes`.
    /// `PoE` 1 tattoos and socketed jewels stay. `PoE` 2 attribute node choices reset, as the
    /// upstream `PoE` 2 Reset Tree button wipes `hashOverrides`. Unlike upstream, the reset is one
    /// undoable edit.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, the game data of the build is not loaded, or the
    /// build has no passive spec.
    pub fn reset_tree(&mut self) -> Result<(), AppError> {
        self.recorded(|state| {
            let doc = state.active_build_ref()?;
            let game = doc.game;
            let tree = state
                .active_tree()?
                .ok_or(AppError::BundleNotLoaded(game))?;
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
            }
            Ok(())
        })
    }

    /// Replaces the active passive tree spec's class, ascendancy, allocated nodes, masteries, and
    /// weapon sets from an official passive skill tree URL, records an undo snapshot, and
    /// re-evaluates the build.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, the game data of the build is not loaded, the
    /// build has no passive spec, the URL cannot be decoded, the class, ascendancy, or secondary
    /// ascendancy ID is invalid for the loaded tree, or evaluation fails.
    pub fn import_tree_url(&mut self, url: &str) -> Result<UnifiedCalcOutput, AppError> {
        let output = self.recorded(|state| {
            let doc_ref = state.active_build_ref()?;
            let game = doc_ref.game;
            let bundle = state
                .bundle_shared(game)
                .ok_or(AppError::BundleNotLoaded(game))?;
            let spec_version = active_spec(doc_ref)
                .ok_or_else(|| not_found("passive tree spec"))?
                .tree_version
                .clone();
            let decoded = decode_tree_url(game, url)?;
            let tree = bundle.tree_for_version(spec_version.as_deref())?;
            let update = resolve_decoded_tree_url(&decoded, tree)?;

            let (doc, summary) = state.build.as_mut().ok_or(AppError::NoActiveBuild)?;
            doc.meta.class_name = Some(update.class_name.clone());
            doc.meta
                .ascend_class_name
                .clone_from(&update.ascend_class_name);
            let spec = active_spec_mut(doc).ok_or_else(|| not_found("passive tree spec"))?;
            apply_decoded_spec_update(game, spec, &decoded, update);
            // Cluster jewels mount only on allocated sockets, so use the updated regular nodes.
            let subgraphs = cluster_subgraphs_for(doc, tree);
            let spec = active_spec_mut(doc).ok_or_else(|| not_found("passive tree spec"))?;
            finish_decoded_spec_update(spec, &decoded, tree, subgraphs.as_ref());
            *summary = BuildSummary::from_document(doc);
            evaluate_build(state.active_build_ref()?, &bundle)
        })?;
        self.store_active_output(&output);
        Ok(output)
    }
}
