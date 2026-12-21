//! Equipped item labels for modifier breakdowns.

use pob_core::build_xml::BuildDocument;

use super::{active_item_set, base_weapon_slot_name, slot_in_use};
use crate::item::{Item, Rarity};
use crate::mod_parser::ModParser;

/// The item of the active item set in `slot` for `weapon_set`.
fn equipped_item(
    doc: &BuildDocument,
    slot: &str,
    weapon_set: u32,
    parser: &ModParser,
) -> Option<Item> {
    active_item_set(doc).and_then(|set| {
        let matches =
            |name: &str| slot_in_use(name, weapon_set) && base_weapon_slot_name(name) == slot;
        let id = set.slots.iter().find(|entry| matches(&entry.name))?.item_id;
        doc.items
            .iter()
            .find(|raw| raw.id == id)
            .map(|raw| Item::from_raw_item(raw, None, parser))
    })
}

pub(in crate::calc) fn breakdown_item_source(
    doc: &BuildDocument,
    slot: &str,
    weapon_set: u32,
    parser: &ModParser,
) -> String {
    equipped_item(doc, slot, weapon_set, parser).map_or_else(
        || format!("Item:{slot}"),
        |item| format!("Item:{}", item.name),
    )
}

/// `colorCodes[item.rarity]..item.name` of the item in `slot`, as the Calcs tab names an item
/// source. Empty when the slot has no item.
pub(in crate::calc) fn colored_item_name(
    doc: &BuildDocument,
    slot: &str,
    weapon_set: u32,
    parser: &ModParser,
) -> String {
    equipped_item(doc, slot, weapon_set, parser).map_or_default(|item| colored_name(&item))
}

/// `colorCodes[item.rarity]..item.name`.
pub(super) fn colored_name(item: &Item) -> String {
    let color = match item.rarity {
        Rarity::Normal => "^xC8C8C8",
        Rarity::Magic => "^x8888FF",
        Rarity::Rare => "^xFFFF77",
        Rarity::Unique => "^xAF6025",
        Rarity::Relic => "^x60C060",
    };
    // Upstream names a titled item `<title>, <base>`, without the variant in parentheses.
    let base = item
        .base_name
        .as_deref()
        .filter(|_| matches!(item.rarity, Rarity::Rare | Rarity::Unique | Rarity::Relic))
        .map(|base| base.split(" (").next().unwrap_or(base));
    match base {
        Some(base) => format!("{color}{}, {base}", item.name),
        None => format!("{color}{}", item.name),
    }
}
