//! Read the tree spec list and the spec tooltip, and that preview one passive
//! node alone.

use crate::WorkbenchError;

use pob_build::{NodeDiffPreview, TreeSpecRow, TreeSpecTooltip};

use crate::Workbench;

impl Workbench {
    /// Lists the rows of the active build's tree spec manager.
    ///
    /// # Errors
    ///
    /// Returns an error if the requested data cannot be read or the operation fails.
    pub fn list_tree_spec_rows(&self) -> Result<Vec<TreeSpecRow>, WorkbenchError> {
        self.lock()?
            .list_tree_spec_rows()
            .map_err(WorkbenchError::from)
    }

    /// Returns the tooltip for a tree spec.
    ///
    /// # Errors
    ///
    /// Returns an error if the required build data is unavailable or the calculation fails.
    pub fn tree_spec_tooltip(&self, spec_index: u32) -> Result<TreeSpecTooltip, WorkbenchError> {
        self.lock()?
            .tree_spec_tooltip(spec_index)
            .map_err(WorkbenchError::from)
    }

    /// Calculates the stat changes from toggling only the selected passive.
    ///
    /// # Errors
    ///
    /// Returns an error if the required build data is unavailable or the calculation fails.
    pub fn preview_node_alone(
        &self,
        node_id: u32,
        weapon_set: u32,
    ) -> Result<NodeDiffPreview, WorkbenchError> {
        self.lock()?
            .preview_node_alone(node_id, weapon_set)
            .map_err(WorkbenchError::from)
    }
}
