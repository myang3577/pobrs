//! Item comparisons, item cards, and item and jewel pool edits.

/// Item affix and Crucible crafting.
pub mod affixes;
#[cfg(test)]
mod affixes_tests;
mod anoint;
pub(crate) mod display;
#[cfg(test)]
mod display_tests;
pub(crate) mod mod_dialogs;
#[cfg(test)]
mod tests;

use crate::SessionError;

use pob_build::{
    BuildError, ComparedItem, ItemComparison, ItemCraftPatch, VariantSlot,
    compatible_build_item_slots,
};
use pob_core::build_xml::RawItem;
use pob_core::item::card::ItemCard;

use crate::{BuildSession, BuildView};

impl BuildSession {
    /// Stat changes of `item` in each place that it fits, outside the session lock.
    ///
    /// # Errors
    ///
    /// Returns an error if the required build data is unavailable or the calculation fails.
    pub fn compare_item(
        &self,
        item: &ComparedItem,
        slot: Option<&str>,
    ) -> Result<Vec<ItemComparison>, SessionError> {
        let snapshot = self.lock()?.item_comparison_snapshot(item, slot)?;
        snapshot.compute().map_err(SessionError::from)
    }

    /// Stat changes of item text `modified` against item text `base` in the same place, outside
    /// the session lock (`ItemsTabClass:AddModComparisonTooltip`).
    ///
    /// # Errors
    ///
    /// Returns an error if the required build data is unavailable or the calculation fails.
    pub fn compare_item_mod(
        &self,
        base: &str,
        modified: &str,
        slot: Option<&str>,
    ) -> Result<Vec<ItemComparison>, SessionError> {
        let snapshot = self.lock()?.mod_comparison_snapshot(base, modified, slot)?;
        snapshot.compute().map_err(SessionError::from)
    }

    /// Builds an item card from item text using the active game's display data.
    ///
    /// # Errors
    ///
    /// Returns an error if the required build data is unavailable or the calculation fails.
    pub fn item_card(&self, raw_text: &str) -> Result<ItemCard, SessionError> {
        self.lock()?.item_card(raw_text).map_err(SessionError::from)
    }

    /// Updates item text to use the current game data.
    ///
    /// # Errors
    ///
    /// Returns an error if the required build data is unavailable or the calculation fails.
    pub fn updated_item_text(&self, raw_text: &str) -> Result<String, SessionError> {
        self.lock()?
            .migrated_item_text(raw_text)
            .map_err(SessionError::from)
    }

    /// The slots of `slots` that accept the item `raw_text` in the active build.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is open or the session is unavailable.
    pub fn item_text_slots(
        &self,
        raw_text: &str,
        slots: &[String],
    ) -> Result<Vec<String>, SessionError> {
        let state = self.lock()?;
        let doc = state.active_build().ok_or(BuildError::NoActiveBuild)?;
        let game_data = state.game_data_shared(doc.game);
        let item = RawItem {
            text: raw_text.to_owned(),
            ..RawItem::default()
        };
        Ok(compatible_build_item_slots(
            doc,
            game_data.as_deref(),
            &item,
            slots,
        ))
    }

    /// Adds item text to the active build's item pool.
    ///
    /// # Errors
    ///
    /// Returns an error if the active build cannot apply the edit or calculate the result.
    pub fn add_item(&self, raw_text: &str) -> Result<BuildView, SessionError> {
        self.edit(|state| state.add_item(raw_text))
    }

    /// Changes whether a modifier line on an item is enabled.
    ///
    /// # Errors
    ///
    /// Returns an error if the active build cannot apply the edit or calculate the result.
    pub fn toggle_item_mod_line(
        &self,
        item_id: u32,
        line: usize,
    ) -> Result<BuildView, SessionError> {
        self.edit(|state| state.toggle_item_mod_line(item_id, line))
    }

    /// Removes an item from the build.
    ///
    /// # Errors
    ///
    /// Returns an error if the active build cannot apply the edit or calculate the result.
    pub fn delete_item(&self, item_id: u32) -> Result<BuildView, SessionError> {
        self.edit(|state| state.delete_item(item_id))
    }

    /// Removes multiple items from the build in one edit.
    ///
    /// # Errors
    ///
    /// Returns an error if the active build cannot apply the edit or calculate the result.
    pub fn delete_items(&self, item_ids: &[u32]) -> Result<BuildView, SessionError> {
        self.edit(|state| state.delete_items(item_ids))
    }

    /// Sets or clears a rune in an item's socket.
    ///
    /// # Errors
    ///
    /// Returns an error if the active build cannot apply the edit or calculate the result.
    pub fn set_item_rune(
        &self,
        item_id: u32,
        socket_index: usize,
        rune_name: Option<String>,
    ) -> Result<BuildView, SessionError> {
        self.edit(|state| state.set_item_rune(item_id, socket_index, rune_name))
    }

    /// Sets or clears a rune in the active character's rune slots.
    ///
    /// # Errors
    ///
    /// Returns an error if the active build cannot apply the edit or calculate the result.
    pub fn set_character_rune(
        &self,
        slot: &str,
        rune_name: Option<&str>,
    ) -> Result<BuildView, SessionError> {
        self.edit(|state| state.set_character_rune(slot, rune_name))
    }

    /// Selects an item's variant.
    ///
    /// # Errors
    ///
    /// Returns an error if the active build cannot apply the edit or calculate the result.
    pub fn set_item_variant(&self, item_id: u32, variant: u32) -> Result<BuildView, SessionError> {
        self.edit(|state| state.set_item_variant(item_id, variant))
    }

    /// Sets the roll position for an item modifier.
    ///
    /// # Errors
    ///
    /// Returns an error if the active build cannot apply the edit or calculate the result.
    pub fn set_item_mod_range(
        &self,
        item_id: u32,
        line_id: usize,
        value: f64,
    ) -> Result<BuildView, SessionError> {
        self.edit(|state| state.set_item_mod_range(item_id, line_id, value))
    }

    /// Applies a crafting patch to an item in the build.
    ///
    /// # Errors
    ///
    /// Returns an error if the active build cannot apply the edit or calculate the result.
    pub fn update_item_craft(
        &self,
        item_id: u32,
        patch: ItemCraftPatch,
    ) -> Result<BuildView, SessionError> {
        self.edit(|state| state.update_item_craft(item_id, patch))
    }

    /// Selects a variant for one of an item's variant slots.
    ///
    /// # Errors
    ///
    /// Returns an error if the active build cannot apply the edit or calculate the result.
    pub fn set_item_variant_slot(
        &self,
        item_id: u32,
        slot: VariantSlot,
        variant_id: u32,
    ) -> Result<BuildView, SessionError> {
        self.edit(|state| state.set_item_variant_slot(item_id, slot, variant_id))
    }

    /// Equips an item from the build's item pool in a slot.
    ///
    /// # Errors
    ///
    /// Returns an error if the active build cannot apply the edit or calculate the result.
    pub fn equip_pool_item(&self, item_id: u32, slot: &str) -> Result<BuildView, SessionError> {
        self.edit(|state| state.equip_pool_item(item_id, slot))
    }

    /// Sorts the active build's item pool.
    ///
    /// # Errors
    ///
    /// Returns an error if the active build cannot apply the edit or calculate the result.
    pub fn sort_item_list(&self) -> Result<BuildView, SessionError> {
        self.edit(pob_build::BuildState::sort_item_list)
    }

    /// Moves an item to another position in the item pool.
    ///
    /// # Errors
    ///
    /// Returns an error if the active build cannot apply the edit or calculate the result.
    pub fn move_item(
        &self,
        item_id: u32,
        before_id: Option<u32>,
    ) -> Result<BuildView, SessionError> {
        self.edit(|state| state.move_item(item_id, before_id))
    }
}

#[cfg(test)]
mod pool_tests;
