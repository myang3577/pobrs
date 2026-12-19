//! The stat change of one passive node without its path or its dependent nodes (upstream
//! `PassiveTreeView:AddNodeTooltip` `calcFunc({ addNodes = { [node] = true } })` and
//! `calcFunc({ removeNodes = { [node] = true } })`).

#[cfg(test)]
mod tests;

use super::{
    apply_nodes_allocation, cluster_subgraphs_for, forget_node_choices, preview_data_and_tree,
    validate_node_target,
};
use crate::build_state::BuildState;
use crate::build_state::edit::{active_spec_mut, not_found};
use crate::evaluate::{CLUSTER_NODE_ID_MIN, active_spec, diff_outputs};
use crate::{BuildError, NodeDiffPreview, evaluate_build};

impl BuildState {
    /// Previews the stat change of only `node_id`: for an unallocated node, of allocating it
    /// without the path to it; for an allocated node, of unallocating it while the nodes that
    /// depend on it stay. The build does not change.
    ///
    /// `weapon_set` is `0` for the main tree, or `1`/`2` for `PoE` 2 weapon-set points.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, its game data is not loaded, the build has no
    /// passive spec, the node does not exist, `weapon_set` is invalid, or the calculation fails.
    pub fn preview_node_alone(
        &self,
        node_id: u32,
        weapon_set: u32,
    ) -> Result<NodeDiffPreview, BuildError> {
        let (doc, game_data, tree) = preview_data_and_tree(self, weapon_set)?;
        let allocated = active_spec(doc).is_some_and(|spec| spec.nodes.contains(&node_id));
        let subgraphs = (allocated || node_id >= CLUSTER_NODE_ID_MIN)
            .then(|| cluster_subgraphs_for(doc, tree))
            .flatten();
        validate_node_target(Some(tree), subgraphs.as_ref(), node_id)?;
        let before = self.evaluate_cached_output(doc, game_data)?;
        let mut preview_doc = doc.clone();
        let spec =
            active_spec_mut(&mut preview_doc).ok_or_else(|| not_found("passive tree spec"))?;
        if allocated {
            spec.nodes.retain(|&id| id != node_id);
            forget_node_choices(spec, &[node_id]);
        } else {
            apply_nodes_allocation(
                spec,
                Some(tree),
                &[node_id],
                self.allocation_mode(weapon_set),
            )?;
        }
        let after = evaluate_build(&preview_doc, game_data)?;
        Ok(diff_outputs(
            node_id,
            !allocated,
            Vec::new(),
            &game_data.display,
            (&before, &after),
        ))
    }
}
