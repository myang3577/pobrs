//! All build items (equipped and unequipped) for the desktop UI item and jewel pool.

use pob_app::is_jewel_text;
use pob_core::build_xml::BuildDocument;
use serde::Serialize;

use super::{active_by_id, item_title};

/// Any item in the build document, whether equipped in an active slot or unequipped in the pool.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct BuildItemView {
    /// Item ID in the build document.
    pub id: u32,
    /// Name and base lines of the item, without the `Rarity:` line.
    pub title: String,
    /// Raw item text.
    pub raw: String,
    /// Equipped slot name in the active item set, or `None` when unequipped.
    pub equipped_slot: Option<String>,
    /// IDs of all item sets that reference this item in any slot.
    pub used_in_sets: Vec<u32>,
    /// Whether the item is a jewel that can be socketed into a passive tree socket.
    pub is_jewel: bool,
}

/// Returns all items in the build in file order, marking each item's equipped slot in the active
/// item set (if any) and every item set that references it.
pub(super) fn all_items(doc: &BuildDocument) -> Vec<BuildItemView> {
    let active_set = active_by_id(&doc.item_sets, doc.active_item_set, |set| set.id);
    doc.items
        .iter()
        .map(|item| {
            let equipped_slot = active_set.and_then(|set| {
                set.slots
                    .iter()
                    .find(|slot| slot.item_id == item.id)
                    .map(|slot| slot.name.clone())
            });
            let used_in_sets = doc
                .item_sets
                .iter()
                .filter(|set| set.slots.iter().any(|slot| slot.item_id == item.id))
                .map(|set| set.id)
                .collect();
            BuildItemView {
                id: item.id,
                title: item_title(&item.text),
                raw: item.text.clone(),
                equipped_slot,
                used_in_sets,
                is_jewel: is_jewel_text(&item.text),
            }
        })
        .collect()
}
