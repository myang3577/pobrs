//! Structured item affix pool queries and affix crafting.

use pob_build::{
    AffixQuery, AffixSlotPatch, ApplyAffixRequest, CrucibleNode, ItemAffixPool, ItemAffixPreviews,
};

use crate::WorkbenchError;

use crate::{BuildView, Workbench};

impl Workbench {
    /// Lists the affixes available for the selected item and craft.
    ///
    /// # Errors
    ///
    /// Returns an error if the required build data is unavailable or the calculation fails.
    pub fn available_item_affixes(
        &self,
        item_id: u32,
        query: &AffixQuery,
    ) -> Result<ItemAffixPool, WorkbenchError> {
        self.lock()?
            .available_item_affixes(item_id, query)
            .map_err(WorkbenchError::from)
    }

    /// Applies the selected affix to an item.
    ///
    /// # Errors
    ///
    /// Returns an error if the active build cannot apply the edit or calculate the result.
    pub fn apply_item_affix(
        &self,
        item_id: u32,
        request: &ApplyAffixRequest,
    ) -> Result<BuildView, WorkbenchError> {
        self.edit(|state| state.apply_item_affix(item_id, request))
    }

    /// Sets or clears an affix in a crafting slot.
    ///
    /// # Errors
    ///
    /// Returns an error if the active build cannot apply the edit or calculate the result.
    pub fn set_item_affix_slot(
        &self,
        item_id: u32,
        patch: &AffixSlotPatch,
    ) -> Result<BuildView, WorkbenchError> {
        self.edit(|state| state.set_item_affix_slot(item_id, patch))
    }

    /// Calculates stat changes for candidate affixes.
    ///
    /// # Errors
    ///
    /// Returns an error if the required build data is unavailable or the calculation fails.
    pub fn item_affix_previews(
        &self,
        item_id: u32,
        affix_ids: &[String],
    ) -> Result<ItemAffixPreviews, WorkbenchError> {
        self.lock()?
            .item_affix_previews(item_id, affix_ids)
            .map_err(WorkbenchError::from)
    }
}

impl Workbench {
    /// Lists the Crucible passive choices for an item.
    ///
    /// # Errors
    ///
    /// Returns an error if the required build data is unavailable or the calculation fails.
    pub fn crucible_nodes(&self, item_id: u32) -> Result<Vec<CrucibleNode>, WorkbenchError> {
        self.lock()?
            .crucible_nodes(item_id)
            .map(|nodes| nodes.map_or_else(Vec::new, Vec::from))
            .map_err(WorkbenchError::from)
    }

    /// Returns the item text for a proposed Crucible selection.
    ///
    /// # Errors
    ///
    /// Returns an error if the required build data is unavailable or the calculation fails.
    pub fn crucible_preview(
        &self,
        item_id: u32,
        selections: &[String; 5],
    ) -> Result<String, WorkbenchError> {
        self.lock()?
            .crucible_preview(item_id, selections)
            .map_err(WorkbenchError::from)
    }

    /// Calculates stat changes for candidate Crucible modifiers.
    ///
    /// # Errors
    ///
    /// Returns an error if the required build data is unavailable or the calculation fails.
    pub fn crucible_mod_previews(
        &self,
        item_id: u32,
        mod_ids: &[String],
    ) -> Result<ItemAffixPreviews, WorkbenchError> {
        self.lock()?
            .crucible_mod_previews(item_id, mod_ids)
            .map_err(WorkbenchError::from)
    }
}
