//! Non-mutating item equip preview and unequipped item/jewel pool CRUD.

mod compare;
#[cfg(test)]
mod compare_tests;
#[cfg(test)]
mod order_tests;
mod slot_fit;
#[cfg(test)]
mod slot_tests;
mod slots;
#[cfg(test)]
mod tests;

use pob_core::build_xml::{BuildDocument, RawItem};

pub use self::compare::{ComparedItem, ItemChange, ItemComparison, ItemComparisonSnapshot};
pub(super) use self::slot_fit::validate_item_slot;
pub use self::slot_fit::{compatible_build_item_slots, compatible_item_slots};
use self::slots::checked_slot;
pub use self::slots::equipment_slots;
use super::controls::find_item_ref;
use super::{
    apply_item_text_update, assign_item_slot, equip_item_in_doc, new_raw_item, next_item_id,
    update_equipped_item_in_doc,
};
use crate::evaluate::stat_deltas;
use crate::state::AppState;
use crate::state::edit::not_found;
use crate::state::jewels::is_jewel_text;
use crate::{AppError, ItemDiffPreview, evaluate_build};

impl AppState {
    fn preview_item_change(
        &self,
        slot: &str,
        raw_text: &str,
        apply: impl FnOnce(&mut BuildDocument, &str, &str) -> Result<(), AppError>,
    ) -> Result<ItemDiffPreview, AppError> {
        let (trimmed_slot, trimmed_text) = self.entered_slot_and_text(slot, raw_text)?;
        let doc = self.active_build_ref()?;
        let bundle = self
            .bundle(doc.game)
            .ok_or(AppError::BundleNotLoaded(doc.game))?;
        let before = evaluate_build(doc, bundle)?;
        let mut preview_doc = doc.clone();
        apply(&mut preview_doc, trimmed_slot, &trimmed_text)?;
        let after = evaluate_build(&preview_doc, bundle)?;
        Ok(ItemDiffPreview {
            slot: trimmed_slot.to_owned(),
            deltas: stat_deltas(&bundle.display, &before, &after),
        })
    }

    /// Computes non-mutating headline stat deltas for equipping `raw_text` into `slot`.
    ///
    /// Does not modify the active build document or record an undo step.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, game data for the build's game is not loaded,
    /// `slot` or `raw_text` is empty, or build evaluation fails.
    pub fn preview_equip_item(
        &self,
        slot: &str,
        raw_text: &str,
    ) -> Result<ItemDiffPreview, AppError> {
        self.preview_item_change(slot, raw_text, |doc, trimmed_slot, trimmed_text| {
            validate_item_slot(
                doc,
                trimmed_slot,
                &new_raw_item(0, trimmed_text),
                self.bundle(doc.game),
            )?;
            equip_item_in_doc(doc, trimmed_slot, trimmed_text);
            Ok(())
        })
    }

    /// Computes non-mutating stat deltas for updating the equipped item in `slot` in place.
    ///
    /// Matches [`Self::update_item_text`]: keeps `mod_ranges`, `variant*`, and `slot.active`.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, game data is not loaded, `slot` or `raw_text`
    /// is empty, no item is equipped in `slot`, or evaluation fails.
    pub fn preview_update_item_text(
        &self,
        slot: &str,
        raw_text: &str,
    ) -> Result<ItemDiffPreview, AppError> {
        self.preview_item_change(slot, raw_text, update_equipped_item_in_doc)
    }

    /// Adds an unequipped item (for example a tree jewel or stash item) to the build's item pool.
    ///
    /// Returns the assigned item ID.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported or `raw_text` is empty.
    pub fn add_item(&mut self, raw_text: &str) -> Result<u32, AppError> {
        self.recorded(|state| {
            let trimmed_text = state.entered_item_text(raw_text)?;
            let doc = state.active_build_mut()?;
            let next_id = next_item_id(doc);
            doc.items.push(new_raw_item(next_id, &trimmed_text));
            Ok(next_id)
        })
    }

    /// Equips an existing pool item in the active item set by stable item ID.
    ///
    /// # Errors
    ///
    /// Returns an error if there is no active build, the item is missing, the slot is invalid, or
    /// the item cannot be equipped in `slot`.
    pub fn equip_pool_item(&mut self, item_id: u32, slot: &str) -> Result<(), AppError> {
        self.recorded(|state| {
            let doc = state.active_build_ref()?;
            let game = doc.game;
            let slot = checked_slot(game, slot)?.to_owned();
            let item = find_item_ref(doc, item_id)?;
            validate_item_slot(doc, &slot, item, state.bundle(game))?;
            let doc = state.active_build_mut()?;
            assign_item_slot(doc, &slot, item_id);
            Ok(())
        })
    }

    /// Copies a build item, including its variant selections and legacy roll values.
    ///
    /// Returns the ID of the unequipped copy.
    ///
    /// # Errors
    ///
    /// Returns an error if there is no active build, the item is missing, or there are no IDs left.
    pub fn duplicate_pool_item(&mut self, item_id: u32) -> Result<u32, AppError> {
        let item = find_item_ref(self.active_build_ref()?, item_id)?.clone();
        self.add_item_copy(&item)
    }

    /// Moves item `item_id` before item `before_id` in the item list, or to its end when
    /// `before_id` is `None` (a drag in upstream `ItemListControl`). The file saves the items in
    /// this order.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported or an item is missing.
    pub fn move_item(&mut self, item_id: u32, before_id: Option<u32>) -> Result<(), AppError> {
        self.recorded(|state| {
            let doc = state.active_build_mut()?;
            let position = |id: u32| {
                doc.items
                    .iter()
                    .position(|item| item.id == id)
                    .ok_or_else(|| not_found(format_args!("item {id}")))
            };
            let from = position(item_id)?;
            let before = before_id.map(position).transpose()?;
            let item = doc.items.remove(from);
            let to = before.map_or(doc.items.len(), |index| {
                if index > from { index - 1 } else { index }
            });
            doc.items.insert(to, item);
            Ok(())
        })
    }

    /// Adds a copy of an item, for example of a shared item, to the item pool. Returns its ID.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported or the build has no free item ID.
    pub fn add_item_copy(&mut self, item: &RawItem) -> Result<u32, AppError> {
        self.recorded(|state| {
            let doc = state.active_build_mut()?;
            let mut copy = item.clone();
            let id = next_item_id(doc);
            if doc.items.iter().any(|item| item.id == id) {
                return Err(AppError::InvalidInput(
                    "no free item ID after the last item".to_owned(),
                ));
            }
            copy.id = id;
            doc.items.push(copy);
            Ok(id)
        })
    }

    /// Updates the raw text of any build item by `item_id` in place.
    ///
    /// Preserves the item's `id`, keeps `mod_ranges` when modifier line structure is unchanged, and
    /// clears `variant*` selections when variant lines change. If a socketed jewel is changed to
    /// non-jewel text, it is removed from tree jewel sockets.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported, `raw_text` is empty, or no item has `item_id`.
    pub fn update_item_by_id(&mut self, item_id: u32, raw_text: &str) -> Result<(), AppError> {
        self.recorded(|state| {
            let trimmed_text = state.entered_item_text(raw_text)?;
            let doc = state.active_build_mut()?;
            let item = doc
                .items
                .iter_mut()
                .find(|item| item.id == item_id)
                .ok_or_else(|| not_found(format_args!("item {item_id}")))?;
            apply_item_text_update(item, &trimmed_text);
            if !is_jewel_text(&trimmed_text) {
                for spec in &mut doc.specs {
                    spec.sockets.retain(|_, socketed| *socketed != item_id);
                }
            }
            Ok(())
        })
    }

    /// Deletes an item from the build by `item_id`, clearing any slot or jewel socket references.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported or no item has `item_id`.
    pub fn delete_item(&mut self, item_id: u32) -> Result<(), AppError> {
        self.delete_items(&[item_id])
    }

    /// Deletes items as one undo step. The item sets and tree specs lose them too.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is active or an item is missing. Then no item is deleted.
    pub fn delete_items(&mut self, item_ids: &[u32]) -> Result<(), AppError> {
        self.recorded(|state| {
            let doc = state.active_build_mut()?;
            if let Some(missing) = item_ids
                .iter()
                .find(|id| !doc.items.iter().any(|item| item.id == **id))
            {
                return Err(not_found(format_args!("item {missing}")));
            }
            doc.items.retain(|item| !item_ids.contains(&item.id));
            for set in &mut doc.item_sets {
                for slot in &mut set.slots {
                    if item_ids.contains(&slot.item_id) {
                        slot.item_id = 0;
                        slot.active = false;
                    }
                }
            }
            for spec in &mut doc.specs {
                spec.sockets.retain(|_, id| !item_ids.contains(id));
            }
            Ok(())
        })
    }
}
