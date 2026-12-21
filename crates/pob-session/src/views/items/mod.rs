//! Equipped and pool item views for the desktop UI, including variant, roll, and rune metadata.

pub(crate) mod cache;
#[cfg(test)]
mod cache_tests;
pub mod card;
pub mod clipboard;
pub mod crafting;
pub mod database;
#[cfg(test)]
mod database_tests;
pub(crate) mod display;
pub mod item_text;
pub mod mod_dialogs;
pub mod pool;
#[cfg(test)]
mod pool_tests;
pub mod slots;
#[cfg(test)]
mod slots_tests;

use std::collections::BTreeMap;
use std::sync::Arc;

use pob_build::{
    EquippedSlot, GameData, ItemCardContext, ItemControlsMeta, ItemCraftState,
    compatible_build_item_slots, first_equipped_slots,
};
use pob_core::build_xml::BuildDocument;
use pob_core::item::card::ItemCard;
use pob_data_gen::game_data::WeaponTypeDef;

use self::cache::ItemMeta;
use super::active_by_id;

/// An item assigned to a slot of the active item set.
#[derive(Debug, Clone, PartialEq)]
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
#[derive(Debug, Clone, PartialEq)]
pub struct BuildItemView {
    /// Item type of the resolved base, when the data has it.
    pub item_type: Option<String>,
    /// The weapon type of [`Self::item_type`] (`data.weaponTypeInfo`). Absent for other item
    /// types.
    pub weapon_type: Option<WeaponTypeDef>,
    /// Upstream metadata path of the resolved base, when the data has it.
    pub base_id: Option<String>,
    /// Item ID in the build document.
    pub id: u32,
    /// Name and base lines of the item, without the `Rarity:` line.
    pub title: String,
    /// Upstream item name: see [`item_name`].
    pub name: String,
    /// Raw item text.
    pub raw: String,
    /// Equipped slot name in the active item set, or `None` when unequipped.
    pub equipped_slot: Option<String>,
    /// IDs of all item sets that reference this item in any slot.
    pub used_in_sets: Vec<u32>,
    /// 1-based indices of all tree specs whose socket map holds this item.
    pub used_in_specs: Vec<u32>,
    /// First slot that equips the item in any item set or the active tree, in slot list order.
    pub first_equipped: Option<EquippedSlot>,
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

/// Returns the item name of upstream `Item.lua`: `<title>, <base>` for identified rare and unique
/// items, with a ` (…)` suffix removed from the base, else the name line.
pub(crate) fn item_name(raw: &str) -> String {
    let lines: Vec<&str> = raw
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect();
    let mut rest = lines.as_slice();
    let mut item_class = None;
    if let Some((line, tail)) = rest.split_first()
        && let Some(class) = line.strip_prefix("Item Class:")
    {
        item_class = Some(class.trim());
        rest = tail;
    }
    let mut rarity = None;
    if let Some((line, tail)) = rest.split_first()
        && let Some(value) = line.strip_prefix("Rarity:")
    {
        rarity = Some(value.trim().to_ascii_uppercase());
        rest = tail;
    }
    if let Some((&"--------", tail)) = rest.split_first() {
        rest = tail;
    }
    let one_line = lines.contains(&"Unidentified")
        || matches!(rarity.as_deref(), Some("NORMAL" | "MAGIC"))
        || (rarity.is_none() && item_class == Some("Viscera"));
    match rest {
        [title, base, ..] if !one_line && *base != "--------" => {
            format!("{title}, {}", without_parenthesized_suffix(base))
        }
        [name, ..] => (*name).to_owned(),
        [] => String::new(),
    }
}

/// Removes ` (…)` like Lua `gsub(" %(.+%)", "")`: from the first ` (` to the last `)`.
fn without_parenthesized_suffix(base: &str) -> String {
    match (base.find(" ("), base.rfind(')')) {
        (Some(start), Some(end)) if end > start => {
            format!("{}{}", &base[..start], &base[end + 1..])
        }
        _ => base.to_owned(),
    }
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

/// The computed content of the card of each item, by item ID, with what `context` of the
/// calculation gives it. Empty when no game data is loaded. `metas` holds the metadata of each
/// item of `doc`, in item order.
pub(super) fn item_cards(
    doc: &BuildDocument,
    metas: &[Arc<ItemMeta>],
    context: Option<&ItemCardContext>,
) -> BTreeMap<u32, ItemCard> {
    doc.items
        .iter()
        .zip(metas)
        .filter_map(|(item, meta)| {
            let mut card = meta.card.clone()?;
            if let Some(context) = context {
                context.apply(&mut card);
            }
            Some((item.id, card))
        })
        .collect()
}

/// Returns all items in the build in file order, marking each item's equipped slot in the active
/// item set (if any), every item set that references it, and its parsed control metadata.
/// `metas` holds the metadata of each item of `doc`, in item order.
pub(super) fn all_items(
    doc: &BuildDocument,
    metas: &[Arc<ItemMeta>],
    game_data: Option<&GameData>,
    equipment_slots: &[String],
) -> Vec<BuildItemView> {
    let active_set = active_by_id(&doc.item_sets, doc.active_item_set, |set| set.id);
    let mut first_equipped = first_equipped_slots(doc, game_data);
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
            let base = game_data
                .and_then(|game_data| game_data.data.base_by_name(&meta.craft_state.base_name));
            let weapon_type = base
                .zip(game_data)
                .and_then(|(base, game_data)| game_data.data.weapon_type(&base.item_type).cloned());
            BuildItemView {
                item_type: base.map(|base| base.item_type.clone()),
                weapon_type,
                base_id: meta
                    .card
                    .as_ref()
                    .and_then(|card| card.base_id.clone())
                    .or_else(|| base.and_then(|base| base.base_id.clone())),
                id: item.id,
                title: meta.title.clone(),
                name: meta.name.clone(),
                raw: item.text.clone(),
                equipped_slot,
                used_in_sets,
                used_in_specs,
                first_equipped: first_equipped.remove(&item.id),
                is_jewel: meta.is_jewel,
                compatible_slots: compatible_build_item_slots(
                    doc,
                    game_data,
                    item,
                    equipment_slots,
                ),
                controls: meta.controls.clone(),
                craft_state: meta.craft_state.clone(),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::item_name;

    #[test]
    fn rare_and_unique_names_join_title_and_base() {
        let rare =
            "Item Class: Rings\nRarity: Rare\nDoom Bite\nSteel Ring\n--------\n+20 to Strength";
        assert_eq!(item_name(rare), "Doom Bite, Steel Ring");
        let unique =
            "Rarity: UNIQUE\nTwo-Toned Shoes\nTwo-Toned Boots (Armour/Evasion)\nItem Level: 84";
        assert_eq!(item_name(unique), "Two-Toned Shoes, Two-Toned Boots");
    }

    #[test]
    fn magic_normal_and_unidentified_names_are_the_name_line() {
        let magic = "Rarity: MAGIC\nAlchemist's Basalt Flask of the Dove\nUnique ID: dec0cb2a5a5f\n\
                     Item Level: 84";
        assert_eq!(item_name(magic), "Alchemist's Basalt Flask of the Dove");
        let normal = "Item Class: Belts\nRarity: Normal\nLeather Belt\n--------\nItem Level: 80";
        assert_eq!(item_name(normal), "Leather Belt");
        let unidentified = "Rarity: RARE\nSteel Ring\n--------\nUnidentified";
        assert_eq!(item_name(unidentified), "Steel Ring");
        let viscera = "Item Class: Viscera\nHateful Heart\n--------\nItem Level: 1";
        assert_eq!(item_name(viscera), "Hateful Heart");
    }
}
