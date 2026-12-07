//! Equipped and pool item views for the desktop UI, including variant, roll, and rune metadata.

use pob_app::{
    ItemControlsMeta, ItemCraftState, compatible_item_slots, is_jewel_text,
    item_controls_meta_batch, item_craft_state_with_data,
};
use pob_core::build_xml::BuildDocument;
use pob_data_gen::game_data::GameDataBundle;
use serde::Serialize;

use super::active_by_id;

/// An item assigned to a slot of the active item set.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ItemView {
    /// Stable item ID in the build document.
    pub id: u32,
    /// Slot name, for example `Weapon 1`.
    pub slot: String,
    /// Name and base lines of the item, without the `Rarity:` line.
    pub title: String,
    /// Raw item text.
    pub raw: String,
    /// Whether the slot is marked active (for example, a flask slot).
    pub active: bool,
    /// Structured crafting state parsed from the item text.
    pub craft_state: ItemCraftState,
}

/// Any item in the build document, whether equipped in an active slot or unequipped in the pool.
#[derive(Debug, Clone, PartialEq, Serialize)]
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
    /// 1-based indices of all tree specs whose socket map holds this item.
    #[serde(default)]
    pub used_in_specs: Vec<u32>,
    /// Whether the item is a jewel that can be socketed into a passive tree socket.
    pub is_jewel: bool,
    /// Equipment slots that can accept this item in the active game. Empty for jewels.
    pub compatible_slots: Vec<String>,
    /// Variant, rollable modifier, and `PoE` 2 rune socket metadata for this item.
    pub controls: ItemControlsMeta,
    /// Structured crafting state parsed from the item text.
    pub craft_state: ItemCraftState,
}

/// Returns the item name lines, stripping `Item Class:`, `Rarity:`, and section separators.
pub(super) fn item_title(raw: &str) -> String {
    raw.lines()
        .map(str::trim)
        .filter(|line| {
            !line.is_empty() && !line.starts_with("Item Class:") && !line.starts_with("Rarity:")
        })
        .take_while(|line| *line != "--------")
        .take(2)
        .collect::<Vec<_>>()
        .join(" — ")
}

/// Returns equipped items of the active item set.
pub(super) fn items_view(doc: &BuildDocument, data: Option<&GameDataBundle>) -> Vec<ItemView> {
    let Some(set) = active_by_id(&doc.item_sets, doc.active_item_set, |set| set.id) else {
        return Vec::new();
    };
    set.slots
        .iter()
        .filter_map(|slot| {
            let item = doc.items.iter().find(|item| item.id == slot.item_id)?;
            Some(ItemView {
                id: item.id,
                slot: slot.name.clone(),
                title: item_title(&item.text),
                raw: item.text.clone(),
                active: slot.active,
                craft_state: item_craft_state_with_data(doc.game, item, data),
            })
        })
        .collect()
}

/// Returns all items in the build in file order, marking each item's equipped slot in the active
/// item set (if any), every item set that references it, and its parsed control metadata.
pub(super) fn all_items(doc: &BuildDocument, data: Option<&GameDataBundle>) -> Vec<BuildItemView> {
    let active_set = active_by_id(&doc.item_sets, doc.active_item_set, |set| set.id);
    let controls_list = item_controls_meta_batch(doc.game, &doc.items, data);
    doc.items
        .iter()
        .zip(controls_list)
        .map(|(item, controls)| {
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
            let used_in_specs = (1_u32..)
                .zip(&doc.specs)
                .filter(|(_, spec)| spec.sockets.values().any(|&id| id == item.id))
                .map(|(spec_id, _)| spec_id)
                .collect();
            BuildItemView {
                id: item.id,
                title: item_title(&item.text),
                raw: item.text.clone(),
                equipped_slot,
                used_in_sets,
                used_in_specs,
                is_jewel: is_jewel_text(&item.text),
                compatible_slots: compatible_item_slots(doc.game, item, data),
                controls,
                craft_state: item_craft_state_with_data(doc.game, item, data),
            }
        })
        .collect()
}
