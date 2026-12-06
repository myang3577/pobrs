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
    /// Whether the item is a jewel that can be socketed into a passive tree socket.
    pub is_jewel: bool,
}

/// Returns all items in the build in file order, marking each item's equipped slot in the active
/// item set (if any).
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
            BuildItemView {
                id: item.id,
                title: item_title(&item.text),
                raw: item.text.clone(),
                equipped_slot,
                is_jewel: is_jewel_text(&item.text),
            }
        })
        .collect()
}
