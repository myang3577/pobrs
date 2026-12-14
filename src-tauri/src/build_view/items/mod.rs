//! Equipped and pool item views for the desktop UI, including variant, roll, and rune metadata.

pub(crate) mod cache;
#[cfg(test)]
mod cache_tests;
pub(crate) mod display;

use std::collections::BTreeMap;
use std::sync::Arc;

use pob_app::{GameBundle, ItemControlsMeta, ItemCraftState, compatible_build_item_slots};
use pob_core::build_xml::BuildDocument;
use pob_core::item::card::ItemCard;
use serde::Serialize;

use self::cache::ItemMeta;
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
    /// Available equipment slots that can accept this item in the active build.
    pub compatible_slots: Vec<String>,
    /// Variant, rollable modifier, and `PoE` 2 rune socket metadata for this item.
    pub controls: ItemControlsMeta,
    /// Structured crafting state parsed from the item text.
    pub craft_state: ItemCraftState,
}

/// Returns the item name lines, stripping `Item Class:`, `Rarity:`, and section separators.
pub(crate) fn item_title(raw: &str) -> String {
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

/// Returns equipped items of the active item set. `metas` holds the metadata of each item of
/// `doc`, in item order.
pub(super) fn items_view(doc: &BuildDocument, metas: &[Arc<ItemMeta>]) -> Vec<ItemView> {
    let Some(set) = active_by_id(&doc.item_sets, doc.active_item_set, |set| set.id) else {
        return Vec::new();
    };
    set.slots
        .iter()
        .filter_map(|slot| {
            let index = doc.items.iter().position(|item| item.id == slot.item_id)?;
            let (item, meta) = (&doc.items[index], metas.get(index)?);
            Some(ItemView {
                id: item.id,
                slot: slot.name.clone(),
                title: meta.title.clone(),
                raw: item.text.clone(),
                active: slot.active,
                craft_state: meta.craft_state.clone(),
            })
        })
        .collect()
}

/// The computed content of the card of each item, by item ID. Empty when no game data is loaded.
/// `metas` holds the metadata of each item of `doc`, in item order.
pub(super) fn item_cards(doc: &BuildDocument, metas: &[Arc<ItemMeta>]) -> BTreeMap<u32, ItemCard> {
    doc.items
        .iter()
        .zip(metas)
        .filter_map(|(item, meta)| Some((item.id, meta.card.clone()?)))
        .collect()
}

/// Returns all items in the build in file order, marking each item's equipped slot in the active
/// item set (if any), every item set that references it, and its parsed control metadata.
/// `metas` holds the metadata of each item of `doc`, in item order.
pub(super) fn all_items(
    doc: &BuildDocument,
    metas: &[Arc<ItemMeta>],
    bundle: Option<&GameBundle>,
    equipment_slots: &[String],
) -> Vec<BuildItemView> {
    let active_set = active_by_id(&doc.item_sets, doc.active_item_set, |set| set.id);
    doc.items
        .iter()
        .zip(metas)
        .map(|(item, meta)| {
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
                title: meta.title.clone(),
                raw: item.text.clone(),
                equipped_slot,
                used_in_sets,
                used_in_specs,
                is_jewel: meta.is_jewel,
                compatible_slots: compatible_build_item_slots(doc, bundle, item, equipment_slots),
                controls: meta.controls.clone(),
                craft_state: meta.craft_state.clone(),
            }
        })
        .collect()
}
