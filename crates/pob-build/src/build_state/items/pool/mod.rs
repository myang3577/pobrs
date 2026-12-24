//! Unequipped item and jewel pool edits, item comparisons, and the equipment slots of a build.

mod compare;
#[cfg(test)]
mod compare_tests;
mod equipped;
#[cfg(test)]
mod order_tests;
mod slot_fit;
#[cfg(test)]
mod slot_tests;
mod slots;
mod sort;
#[cfg(test)]
mod tests;

use pob_core::build_xml::RawItem;

pub use self::compare::{ComparedItem, ItemChange, ItemComparison, ItemComparisonSnapshot};
pub use self::equipped::{EquippedSlot, first_equipped_slots};
use self::slot_fit::leave_refused_slots;
pub(super) use self::slot_fit::{active_set_slots, tree_socket_accepts, validate_item_slot};
pub use self::slot_fit::{compatible_build_item_slots, compatible_item_slots};
use self::slots::checked_slot;
pub use self::slots::{equip_slots, equipment_slots};
use super::controls::{find_item_mut, find_item_ref};
use super::{apply_item_text_update, assign_item_slot, new_raw_item, next_item_id};
use crate::BuildError;
use crate::build_state::BuildState;
use crate::build_state::edit::not_found;

impl BuildState {
    /// Adds an unequipped item (for example a tree jewel or stash item) to the build's item pool.
    ///
    /// Returns the assigned item ID.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported or `raw_text` is empty.
    pub fn add_item(&mut self, raw_text: &str) -> Result<u32, BuildError> {
        self.recorded(|state| {
            let trimmed_text = state.entered_item_text(raw_text)?;
            let doc = state.active_build_mut()?;
            let next_id = next_item_id(doc);
            doc.items.push(new_raw_item(next_id, &trimmed_text));
            Ok(next_id)
        })
    }

    /// Replaces the text of the item `item_id` of the build. The item leaves the slots and tree
    /// sockets that do not accept the new text.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is active, the build has no such item, or `raw_text` is empty.
    pub fn set_item_text(&mut self, item_id: u32, raw_text: &str) -> Result<(), BuildError> {
        self.recorded(|state| {
            let text = state.entered_item_text(raw_text)?;
            let game_data = state.game_data_shared(state.active_build_ref()?.game);
            let item = find_item_mut(state, item_id)?;
            apply_item_text_update(item, &text);
            let item = item.clone();
            leave_refused_slots(state.active_build_mut()?, game_data.as_deref(), &item);
            Ok(())
        })
    }

    /// Equips an existing pool item in the active item set by stable item ID.
    ///
    /// # Errors
    ///
    /// Returns an error if there is no active build, the item is missing, the slot is invalid, or
    /// the item cannot be equipped in `slot`.
    pub fn equip_pool_item(&mut self, item_id: u32, slot: &str) -> Result<(), BuildError> {
        self.recorded(|state| {
            let doc = state.active_build_ref()?;
            let game = doc.game;
            let slot = checked_slot(game, slot)?.to_owned();
            let item = find_item_ref(doc, item_id)?;
            validate_item_slot(doc, &slot, item, state.game_data(game))?;
            let doc = state.active_build_mut()?;
            assign_item_slot(doc, &slot, item_id);
            Ok(())
        })
    }

    /// Moves item `item_id` before item `before_id` in the item list, or to its end when
    /// `before_id` is `None` (a drag in upstream `ItemListControl`). The file saves the items in
    /// this order.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported or an item is missing.
    pub fn move_item(&mut self, item_id: u32, before_id: Option<u32>) -> Result<(), BuildError> {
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
    pub fn add_item_copy(&mut self, item: &RawItem) -> Result<u32, BuildError> {
        self.recorded(|state| {
            let doc = state.active_build_mut()?;
            let mut copy = item.clone();
            let id = next_item_id(doc);
            if doc.items.iter().any(|item| item.id == id) {
                return Err(BuildError::InvalidInput(
                    "no free item ID after the last item".to_owned(),
                ));
            }
            copy.id = id;
            doc.items.push(copy);
            Ok(id)
        })
    }

    /// Deletes an item from the build by `item_id`, clearing any slot or jewel socket references.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is imported or no item has `item_id`.
    pub fn delete_item(&mut self, item_id: u32) -> Result<(), BuildError> {
        self.delete_items(&[item_id])
    }

    /// Deletes items as one undo step. The item sets and tree specs lose them too.
    ///
    /// # Errors
    ///
    /// Returns an error if no build is active or an item is missing. Then no item is deleted.
    pub fn delete_items(&mut self, item_ids: &[u32]) -> Result<(), BuildError> {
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
