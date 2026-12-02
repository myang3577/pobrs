//! Allocation and preview of several passive nodes at once, for example a tree path.

use pob_core::build_xml::{BuildDocument, TreeSpec};
use pob_data_gen::tree::{NodeKind, PassiveTreeData};

use super::AppState;
use super::edit::{active_spec_mut, not_found};
use crate::evaluate::{active_spec, diff_outputs};
use crate::{AppError, NodeDiffPreview, evaluate_build};

/// Nodes that root the allocated tree: the class start and the allocated start nodes.
fn root_nodes(tree: &PassiveTreeData, spec: &TreeSpec) -> Vec<u32> {
    let class_start = spec
        .class_id
        .and_then(|id| tree.classes.iter().find(|class| class.id == id))
        .and_then(|class| class.start_node);
    let allocated_starts = spec.nodes.iter().copied().filter(|&id| {
        tree.node(id).is_some_and(|node| {
            matches!(node.kind, NodeKind::ClassStart | NodeKind::AscendancyStart)
        })
    });
    class_start.into_iter().chain(allocated_starts).collect()
}

/// Unallocates `node_id` and the nodes that were linked to a root only through it.
///
/// Nodes that were not linked to a root before, such as cluster jewel nodes that the tree does
/// not know, stay as they are.
fn unallocate_node(
    spec: &mut TreeSpec,
    tree: Option<&PassiveTreeData>,
    node_id: u32,
) -> Result<(), AppError> {
    let roots = tree.map(|tree| (tree, root_nodes(tree, spec)));
    if roots
        .as_ref()
        .is_some_and(|(_, roots)| roots.contains(&node_id))
    {
        return Err(AppError::InvalidInput(
            "the class start node cannot be unallocated".to_owned(),
        ));
    }
    let linked_before = roots
        .as_ref()
        .map(|(tree, roots)| tree.validate_allocated_from_roots(roots, &spec.nodes));
    spec.nodes.retain(|&id| id != node_id);
    let mut removed = vec![node_id];
    if let (Some((tree, roots)), Some(before)) = (&roots, linked_before) {
        let after = tree.validate_allocated_from_roots(roots, &spec.nodes);
        removed.extend(before.into_iter().filter(|id| !after.contains(id)));
        spec.nodes.retain(|id| !removed.contains(id));
    }
    spec.mastery_effects
        .retain(|(mastery, _)| !removed.contains(mastery));
    Ok(())
}

/// Toggles one node. Returns whether the node is allocated afterwards.
fn toggle_spec_node(
    spec: &mut TreeSpec,
    tree: Option<&PassiveTreeData>,
    node_id: u32,
) -> Result<bool, AppError> {
    if spec.nodes.contains(&node_id) {
        unallocate_node(spec, tree, node_id)?;
        return Ok(false);
    }
    spec.nodes.push(node_id);
    Ok(true)
}

/// The active spec of `doc` after toggling a node, and whether the node is now allocated.
pub(super) fn toggled_spec(
    state: &AppState,
    doc: &BuildDocument,
    node_id: u32,
) -> Result<(TreeSpec, bool), AppError> {
    let mut spec = active_spec(doc)
        .cloned()
        .ok_or_else(|| not_found("passive tree spec"))?;
    let tree = state
        .bundle(doc.game)
        .map(|bundle| bundle.tree_for_version(spec.tree_version.as_deref()));
    let allocated = toggle_spec_node(&mut spec, tree, node_id)?;
    Ok((spec, allocated))
}

/// Adds the nodes that the spec does not have yet. Returns whether the spec changed.
fn insert_missing_nodes(spec: &mut TreeSpec, node_ids: &[u32]) -> bool {
    let before = spec.nodes.len();
    for &id in node_ids {
        if !spec.nodes.contains(&id) {
            spec.nodes.push(id);
        }
    }
    spec.nodes.len() != before
}

fn validate_mastery_target(
    state: &AppState,
    doc: &BuildDocument,
    node_id: u32,
    effect_id: Option<u32>,
) -> Result<(), AppError> {
    let Some(bundle) = state.bundle(doc.game) else {
        return Ok(());
    };
    let spec_version = active_spec(doc).and_then(|spec| spec.tree_version.as_deref());
    let tree = bundle.tree_for_version(spec_version);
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

fn apply_mastery_effect(spec: &mut TreeSpec, node_id: u32, effect_id: Option<u32>) {
    if let Some(eid) = effect_id
        && spec
            .mastery_effects
            .iter()
            .filter(|&&(id, _)| id == node_id)
            .eq([(node_id, eid)].iter())
    {
        return;
    }
    spec.mastery_effects.retain(|&(id, _)| id != node_id);
    if let Some(eid) = effect_id {
        spec.mastery_effects.push((node_id, eid));
    }
}

impl AppState {
    /// Allocates passive nodes of the active spec. Nodes that are already allocated stay.
    ///
    /// The call does not check connectivity. It changes nothing when an error occurs.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, the build has no passive spec, or loaded game
    /// data has no node with one of the IDs.
    pub fn allocate_passive_nodes(&mut self, node_ids: &[u32]) -> Result<(), AppError> {
        self.recorded(|state| {
            let doc = state.active_build_ref()?;
            for &id in node_ids {
                state.validate_node_exists(doc, id)?;
            }
            let spec = active_spec_mut(state.active_build_mut()?)
                .ok_or_else(|| not_found("passive tree spec"))?;
            insert_missing_nodes(spec, node_ids);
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
    /// the build has no passive spec, `node_ids` is empty, or one ID is unknown.
    pub fn preview_nodes_allocation(&self, node_ids: &[u32]) -> Result<NodeDiffPreview, AppError> {
        let target = *node_ids
            .last()
            .ok_or_else(|| AppError::InvalidInput("node list is empty".to_owned()))?;
        let doc = self.active_build_ref()?;
        let bundle = self
            .bundle(doc.game)
            .ok_or(AppError::BundleNotLoaded(doc.game))?;
        for &id in node_ids {
            self.validate_node_exists(doc, id)?;
        }
        let before = evaluate_build(doc, bundle)?;
        let mut preview_doc = doc.clone();
        let spec =
            active_spec_mut(&mut preview_doc).ok_or_else(|| not_found("passive tree spec"))?;
        insert_missing_nodes(spec, node_ids);
        let after = evaluate_build(&preview_doc, bundle)?;
        Ok(diff_outputs(target, true, &before, &after))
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
            let doc = state.active_build_ref()?;
            validate_mastery_target(state, doc, node_id, effect_id)?;
            let spec = active_spec_mut(state.active_build_mut()?)
                .ok_or_else(|| not_found("passive tree spec"))?;
            if let Some(eid) = effect_id {
                if !spec.nodes.contains(&node_id) {
                    return Err(AppError::InvalidInput(format!(
                        "mastery node {node_id} is not allocated"
                    )));
                }
                if spec
                    .mastery_effects
                    .iter()
                    .any(|&(id, active)| id != node_id && active == eid && spec.nodes.contains(&id))
                {
                    return Err(AppError::InvalidInput(format!(
                        "mastery effect {eid} is already assigned to another mastery node"
                    )));
                }
            }
            apply_mastery_effect(spec, node_id, effect_id);
            Ok(())
        })
    }
}
