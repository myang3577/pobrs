//! The display item of the Items tab (upstream `ItemsTab.displayItem`): a copy of an item that the
//! tab edits. The build gets the edits only when the player saves the item or adds it to the build.

#[cfg(test)]
mod tests;

use pob_core::build_xml::{BuildDocument, RawItem};

use super::controls::find_item_ref;
use super::pool::active_set_slots;
use super::{active_item_set_ref, apply_item_text_update, assign_item_slot, next_item_id};
use crate::build_state::BuildState;
use crate::build_state::edit::not_found;
use crate::{BuildError, is_jewel_text};

/// ID of the display item in the item edits. Build items never get it: their IDs count up from 1.
pub const DISPLAY_ITEM_ID: u32 = u32::MAX;

/// The item that the Items tab shows and edits.
#[derive(Debug, Clone, PartialEq)]
pub struct DisplayItem {
    /// The edited copy, with [`DISPLAY_ITEM_ID`].
    pub item: RawItem,
    /// The build item that the copy came from. `None` for a new item.
    pub source_id: Option<u32>,
}

impl DisplayItem {
    /// The build item that the display item replaces when the player saves it. `None` when the
    /// item is new or the build no longer has its source.
    #[must_use]
    pub fn saved_id(&self, doc: &BuildDocument) -> Option<u32> {
        self.source_id
            .filter(|id| doc.items.iter().any(|item| item.id == *id))
    }
}

/// The build item `item_id`, or the display item for [`DISPLAY_ITEM_ID`].
pub(in crate::build_state::items) fn edited_item_ref(
    state: &BuildState,
    item_id: u32,
) -> Result<&RawItem, BuildError> {
    if item_id == DISPLAY_ITEM_ID {
        return state
            .open
            .display_item
            .as_ref()
            .map(|display| &display.item)
            .ok_or_else(|| not_found("display item"));
    }
    find_item_ref(state.active_build_ref()?, item_id)
}

/// Mutable [`edited_item_ref`].
pub(in crate::build_state::items) fn edited_item_mut(
    state: &mut BuildState,
    item_id: u32,
) -> Result<&mut RawItem, BuildError> {
    if item_id == DISPLAY_ITEM_ID {
        return state
            .open
            .display_item
            .as_mut()
            .map(|display| &mut display.item)
            .ok_or_else(|| not_found("display item"));
    }
    super::controls::find_item_mut(state, item_id)
}

/// The build item that edits of `item_id` stand for: the source of the display item, or the item.
pub(in crate::build_state::items) fn build_item_id(
    state: &BuildState,
    item_id: u32,
) -> Option<u32> {
    if item_id == DISPLAY_ITEM_ID {
        return state
            .open
            .display_item
            .as_ref()
            .and_then(|item| item.source_id);
    }
    Some(item_id)
}

impl BuildState {
    /// The item that the Items tab shows, if any.
    #[must_use]
    pub const fn display_item(&self) -> Option<&DisplayItem> {
        self.open.display_item.as_ref()
    }

    /// Shows a copy of build item `item_id` (a double-click in upstream `ItemListControl`).
    ///
    /// # Errors
    ///
    /// Returns an error if no build is active or it has no item `item_id`.
    pub fn open_build_item(&mut self, item_id: u32) -> Result<(), BuildError> {
        let source = find_item_ref(self.active_build_ref()?, item_id)?;
        self.open.display_item = Some(DisplayItem {
            item: RawItem {
                id: DISPLAY_ITEM_ID,
                ..source.clone()
            },
            source_id: Some(item_id),
        });
        Ok(())
    }

    /// Shows the new item `raw_text` (`ItemsTabClass:CreateDisplayItemFromRaw`).
    ///
    /// # Errors
    ///
    /// Returns an error if no build is active or the text is empty.
    pub fn open_item_text(&mut self, raw_text: &str) -> Result<(), BuildError> {
        let text = self.entered_item_text(raw_text)?;
        self.open.display_item = Some(DisplayItem {
            item: super::new_raw_item(DISPLAY_ITEM_ID, &text),
            source_id: None,
        });
        Ok(())
    }

    /// Replaces the text of the display item, which keeps its source (the Edit Item Text dialog).
    ///
    /// # Errors
    ///
    /// Returns an error if no build or display item is active or the text is empty.
    pub fn set_display_item_text(&mut self, raw_text: &str) -> Result<(), BuildError> {
        let text = self.entered_item_text(raw_text)?;
        let display = self
            .open
            .display_item
            .as_mut()
            .ok_or_else(|| not_found("display item"))?;
        apply_item_text_update(&mut display.item, &text);
        Ok(())
    }

    /// Hides the display item without a change to the build (the Cancel button).
    pub fn close_display_item(&mut self) {
        self.open.display_item = None;
    }

    /// Writes the display item to the build and hides it (`ItemsTabClass:AddDisplayItem`). It
    /// replaces its source item, or a new item goes into the first free equipment slot of the
    /// active weapon set that accepts it. Returns the ID of the build item.
    ///
    /// # Errors
    ///
    /// Returns an error if no build or display item is active, or the calculation of the build
    /// fails.
    pub fn save_display_item(&mut self) -> Result<u32, BuildError> {
        let display = self
            .open
            .display_item
            .clone()
            .ok_or_else(|| not_found("display item"))?;
        let saved_id = display.saved_id(self.active_build_ref()?);
        // A new item needs the slots of the build as it is before the edit.
        let output = match saved_id {
            Some(_) => None,
            None => self.evaluate_active_build()?,
        };
        let id = self.recorded(|state| {
            let game = state.active_build_ref()?.game;
            let game_data = state.game_data_shared(game);
            let doc = state.active_build_mut()?;
            if let Some(id) = saved_id {
                let item = doc
                    .items
                    .iter_mut()
                    .find(|item| item.id == id)
                    .ok_or_else(|| not_found(format_args!("item {id}")))?;
                *item = RawItem { id, ..display.item };
                if !is_jewel_text(&item.text) {
                    for spec in &mut doc.specs {
                        spec.sockets.retain(|_, socketed| *socketed != id);
                    }
                }
                return Ok(id);
            }
            let id = next_item_id(doc);
            let item = RawItem { id, ..display.item };
            let free_slot = game_data
                .zip(output.as_ref())
                .and_then(|(game_data, output)| {
                    active_set_slots(doc, &game_data, &item, output)
                        .into_iter()
                        .find(|slot| slot_is_free(doc, slot))
                });
            doc.items.push(item);
            if let Some(slot) = free_slot {
                assign_item_slot(doc, &slot, id);
            }
            Ok(id)
        })?;
        self.open.display_item = None;
        Ok(id)
    }
}

/// Whether the active item set has no item in `slot`.
fn slot_is_free(doc: &BuildDocument, slot: &str) -> bool {
    active_item_set_ref(doc).is_none_or(|set| {
        set.slots
            .iter()
            .find(|entry| entry.name == slot)
            .is_none_or(|entry| entry.item_id == 0)
    })
}
