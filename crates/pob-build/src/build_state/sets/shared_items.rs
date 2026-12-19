//! Copies equipment between a build and its game's shared item sets.

use pob_core::build_xml::{ItemSet, RawItem, SlotAssignment};
use serde::{Deserialize, Serialize};

use super::{next_set_id, require_title};
use crate::build_state::edit::not_found;
use crate::build_state::items::next_item_id;
use crate::{BuildError, BuildState};

/// A shared item set with self-contained items.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SharedItemSet {
    /// The name of the set.
    pub title: String,
    /// The source slot and its item, in slot order.
    pub slots: Vec<(SlotAssignment, RawItem)>,
}

impl BuildState {
    /// Copies a build item set into a self-contained set, including inactive equipment slots.
    ///
    /// # Errors
    /// Returns an error if no build is active or the item set is missing.
    pub fn snapshot_item_set(&self, id: u32) -> Result<SharedItemSet, BuildError> {
        let doc = self.active_build_ref()?;
        let set = doc
            .item_sets
            .iter()
            .find(|set| set.id == id)
            .ok_or_else(|| not_found(format!("item set {id}")))?;
        Ok(SharedItemSet {
            title: set
                .title
                .as_deref()
                .filter(|title| !title.trim().is_empty())
                .unwrap_or("Default")
                .to_owned(),
            slots: set
                .slots
                .iter()
                .filter(|slot| slot.item_id != 0)
                .filter_map(|slot| {
                    let item = doc.items.iter().find(|item| item.id == slot.item_id)?;
                    Some((slot.clone(), item.clone()))
                })
                .collect(),
        })
    }

    /// Inserts a copy of a shared item set at the given zero-based position without activating it.
    ///
    /// # Errors
    /// Returns an error if no build is active, the title or position is invalid, or IDs overflow.
    pub fn insert_shared_item_set(
        &mut self,
        shared: SharedItemSet,
        position: usize,
    ) -> Result<(), BuildError> {
        self.edit_document(|doc| {
            let id = next_set_id(&doc.item_sets)?;
            let title = Some(require_title(shared.title)?);
            if position > doc.item_sets.len() {
                return Err(not_found("item set insertion position"));
            }
            let first = next_item_id(doc);
            let count = u32::try_from(shared.slots.len()).map_err(|_| item_id_overflow())?;
            let end = first.checked_add(count).ok_or_else(item_id_overflow)?;
            let mut slots = Vec::with_capacity(shared.slots.len());
            for (item_id, (mut slot, mut item)) in (first..end).zip(shared.slots) {
                item.id = item_id;
                slot.item_id = item_id;
                doc.items.push(item);
                slots.push(slot);
            }
            doc.item_sets.insert(
                position,
                ItemSet {
                    id,
                    title,
                    slots,
                    ..ItemSet::default()
                },
            );
            Ok(())
        })
    }
}

fn item_id_overflow() -> BuildError {
    BuildError::InvalidInput("item ID overflow".to_owned())
}
