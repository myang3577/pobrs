//! Slots of the active item set that the calculation uses.

use pob_core::build_xml::{BuildDocument, ItemSet, SlotAssignment};

use super::read_item;

/// Returns whether a slot counts for the active weapon set.
pub(in crate::calc) fn slot_in_use(name: &str, second_set: bool) -> bool {
    if name.contains("Jewel Socket") || name.starts_with("Flask") || name.starts_with("Charm") {
        return false;
    }
    if name.ends_with("Swap") {
        return second_set;
    }
    !(second_set && matches!(name, "Weapon 1" | "Weapon 2"))
}

/// Returns the id of the jewel in a `<slot> Jewel Socket <n>` slot if the item in the parent slot
/// has at least `n` jewel sockets (`CalcSetup.lua:1445-1453`). Jewels in the sockets of an item of
/// the inactive weapon set do not apply (`ItemsTab.lua:219-223`, `CalcSetup.lua:1255`).
pub(in crate::calc) fn item_socketed_jewel(
    doc: &BuildDocument,
    set: &ItemSet,
    slot: &SlotAssignment,
) -> Option<u32> {
    let (parent, number) = slot.name.split_once(" Jewel Socket ")?;
    let number = number.parse::<u32>().ok()?;
    if slot.item_id == 0 || !slot_in_use(parent, set.use_second_weapon_set) {
        return None;
    }
    let parent_sockets = set
        .slots
        .iter()
        .find(|s| s.name == parent)
        .and_then(|s| doc.items.iter().find(|i| i.id == s.item_id))
        .map_or(0, |raw| read_item(raw).jewel_sockets);
    (number <= parent_sockets).then_some(slot.item_id)
}
