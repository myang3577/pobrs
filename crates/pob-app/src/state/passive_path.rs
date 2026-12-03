//! Allocation and preview of several passive nodes at once, for example a tree path.

use super::AppState;
use super::edit::{active_spec_mut, not_found};
use crate::evaluate::diff_outputs;
use crate::{AppError, NodeDiffPreview, evaluate_build};

/// Adds the nodes that the spec does not have yet. Returns whether the spec changed.
fn insert_missing_nodes(spec: &mut pob_core::build_xml::TreeSpec, node_ids: &[u32]) -> bool {
    let before = spec.nodes.len();
    for &id in node_ids {
        if !spec.nodes.contains(&id) {
            spec.nodes.push(id);
        }
    }
    spec.nodes.len() != before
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
}
