//! Equipped item labels for modifier breakdowns.

use pob_core::build_xml::BuildDocument;

use super::{active_item_set, slot_in_use};
use crate::item::Item;

pub(in crate::calc) fn breakdown_item_source(doc: &BuildDocument, slot: &str) -> String {
    let item = active_item_set(doc).and_then(|set| {
        let matches = |name: &str| match name.strip_suffix(" Swap") {
            Some(base) => set.use_second_weapon_set && base == slot,
            None => slot_in_use(name, set.use_second_weapon_set) && name == slot,
        };
        let id = set.slots.iter().find(|entry| matches(&entry.name))?.item_id;
        doc.items
            .iter()
            .find(|raw| raw.id == id)
            .map(Item::from_raw_item)
    });
    item.map_or_else(
        || format!("Item:{slot}"),
        |item| format!("Item:{}", item.name),
    )
}
