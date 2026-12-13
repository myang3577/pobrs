//! Active weapon-set slot checks for `PoE` 1 socket groups and equipped items.

use pob_core::build_xml::BuildDocument;

/// Slot name used to match item modifiers. Swap weapons use the names of the main slots
/// (`CalcSetup.lua:1688`).
pub(in crate::calc) fn effective_slot(slot: &str) -> String {
    slot.replace(" Swap", "")
}

/// Returns `true` when the socket group slot belongs to the active weapon set.
#[must_use]
pub fn slot_in_active_set(slot: Option<&str>, use_second_weapon_set: bool) -> bool {
    let Some(slot) = slot else {
        return true;
    };
    if slot.starts_with("Weapon 1 Set 3") || slot.starts_with("Weapon 2 Set 3") {
        return false;
    }
    let is_swap = if slot.starts_with("Weapon 1 Swap") || slot.starts_with("Weapon 2 Swap") {
        Some(true)
    } else if slot.starts_with("Weapon 1") || slot.starts_with("Weapon 2") {
        Some(false)
    } else {
        None
    };
    is_swap.is_none_or(|swap| swap == use_second_weapon_set)
}

/// Returns `true` when the active item set uses the second weapon set.
#[must_use]
pub fn use_second_weapon_set(doc: &BuildDocument) -> bool {
    doc.item_sets
        .iter()
        .find(|set| set.id == doc.active_item_set)
        .or_else(|| doc.item_sets.first())
        .is_some_and(|set| set.weapon_set == 2)
}
