//! The Enchant Item, Corrupt Item / Corrupted Item, and Add Implicit dialogs.

use pob_build::{
    AddImplicitRequest, CorruptItemRequest, ImplicitSourceId, ItemAffixPreviews,
    ItemCorruptOptions, ItemEnchantmentCatalog, ItemImplicitOptions,
};

use crate::WorkbenchError;

use crate::{BuildView, Workbench};

impl Workbench {
    /// Lists the enchantments available for an item.
    ///
    /// # Errors
    ///
    /// Returns an error if the required build data is unavailable or the calculation fails.
    pub fn item_enchantments(
        &self,
        item_id: u32,
    ) -> Result<ItemEnchantmentCatalog, WorkbenchError> {
        self.lock()?
            .item_enchantments(item_id)
            .map_err(WorkbenchError::from)
    }

    /// Sets or clears an enchantment on an item.
    ///
    /// # Errors
    ///
    /// Returns an error if the active build cannot apply the edit or calculate the result.
    pub fn enchant_item(
        &self,
        item_id: u32,
        slot: usize,
        line: Option<&str>,
    ) -> Result<BuildView, WorkbenchError> {
        self.edit(|state| state.enchant_item(item_id, slot, line))
    }

    /// Calculates stat changes for candidate enchantments.
    ///
    /// # Errors
    ///
    /// Returns an error if the required build data is unavailable or the calculation fails.
    pub fn enchant_item_previews(
        &self,
        item_id: u32,
        slot: usize,
        lines: &[String],
    ) -> Result<ItemAffixPreviews, WorkbenchError> {
        self.lock()?
            .enchant_item_previews(item_id, slot, lines)
            .map_err(WorkbenchError::from)
    }

    /// Lists the corruption options for an item.
    ///
    /// # Errors
    ///
    /// Returns an error if the required build data is unavailable or the calculation fails.
    pub fn item_corrupt_options(&self, item_id: u32) -> Result<ItemCorruptOptions, WorkbenchError> {
        self.lock()?
            .item_corrupt_options(item_id)
            .map_err(WorkbenchError::from)
    }

    /// Applies a corruption outcome to an item.
    ///
    /// # Errors
    ///
    /// Returns an error if the active build cannot apply the edit or calculate the result.
    pub fn corrupt_item(
        &self,
        item_id: u32,
        request: &CorruptItemRequest,
    ) -> Result<BuildView, WorkbenchError> {
        self.edit(|state| state.corrupt_item(item_id, request))
    }

    /// Calculates stat changes for candidate corruption modifiers.
    ///
    /// # Errors
    ///
    /// Returns an error if the required build data is unavailable or the calculation fails.
    pub fn corrupt_mod_previews(
        &self,
        item_id: u32,
        source: &str,
        affix_ids: &[String],
    ) -> Result<ItemAffixPreviews, WorkbenchError> {
        self.lock()?
            .corrupt_mod_previews(item_id, source, affix_ids)
            .map_err(WorkbenchError::from)
    }

    /// Returns the item text for a proposed corruption outcome.
    ///
    /// # Errors
    ///
    /// Returns an error if the required build data is unavailable or the calculation fails.
    pub fn corrupt_item_preview(
        &self,
        item_id: u32,
        request: &CorruptItemRequest,
    ) -> Result<String, WorkbenchError> {
        self.lock()?
            .corrupt_item_preview(item_id, request)
            .map_err(WorkbenchError::from)
    }

    /// Lists the available implicit modifier sources for an item.
    ///
    /// # Errors
    ///
    /// Returns an error if the required build data is unavailable or the calculation fails.
    pub fn item_implicit_options(
        &self,
        item_id: u32,
    ) -> Result<ItemImplicitOptions, WorkbenchError> {
        self.lock()?
            .item_implicit_options(item_id)
            .map_err(WorkbenchError::from)
    }

    /// Adds an implicit modifier to an item.
    ///
    /// # Errors
    ///
    /// Returns an error if the active build cannot apply the edit or calculate the result.
    pub fn add_item_implicit(
        &self,
        item_id: u32,
        request: &AddImplicitRequest,
    ) -> Result<BuildView, WorkbenchError> {
        self.edit(|state| state.add_item_implicit(item_id, request))
    }

    /// Calculates stat changes for candidate implicit modifiers.
    ///
    /// # Errors
    ///
    /// Returns an error if the required build data is unavailable or the calculation fails.
    pub fn implicit_mod_previews(
        &self,
        item_id: u32,
        source: ImplicitSourceId,
        mod_ids: &[String],
    ) -> Result<ItemAffixPreviews, WorkbenchError> {
        self.lock()?
            .implicit_mod_previews(item_id, source, mod_ids)
            .map_err(WorkbenchError::from)
    }
}
