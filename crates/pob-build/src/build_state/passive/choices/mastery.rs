//! Mastery effect selection of allocated mastery nodes.

use pob_core::build_xml::TreeSpec;
use pob_data_gen::tree::NodeKind;

use super::super::preview_data_and_tree;
use crate::build_state::BuildState;
use crate::build_state::edit::{active_spec_mut, not_found};
use crate::evaluate::{active_spec, diff_outputs};
use crate::{BuildError, NodeDiffPreview, evaluate_build};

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

impl BuildState {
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
}
