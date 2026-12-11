//! Slots of the active item set that the calculation uses.

use pob_core::build_xml::{BuildDocument, ItemSet, SlotAssignment};
use pob_core::mod_db::{EvalConfig, ModStore};
use pob_data_gen::game_data::{BaseItemDef, GameDataBundle};

use super::find_base;
use crate::calc::output::CalcOutput;
use crate::calc::setup::{Env, active_item_set};
use crate::item::{Item, Rarity};

/// Records which of the slots that a modifier gives the build has.
pub(in crate::calc) fn record_slot_flags(env: &Env, out: &mut CalcOutput) {
    for name in ["AdditionalRingSlot", "SocketRunesOnCharacter"] {
        if env.db.flag(&[name], &EvalConfig::default()) {
            out.set_flag(name, true);
        }
    }
}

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
        .map_or(0, |raw| Item::from_raw_item(raw).jewel_sockets);
    (number <= parent_sockets).then_some(slot.item_id)
}

/// Returns whether the item in an off-hand slot goes with the weapon in the main hand
/// (`ItemsTabClass:IsItemValidForSlot`). Upstream unequips other items when it loads a build.
///
/// The keystones that allow more pairs, such as Giant's Blood, count as allocated. Upstream also
/// assumes that on load, but a bow with a wand always needs its flag (`CalcSetup.lua:1248`). An
/// item with an unknown base is valid.
pub(super) fn valid_off_hand(
    env: &Env,
    doc: &BuildDocument,
    set: &ItemSet,
    slot: &SlotAssignment,
    data: &GameDataBundle,
) -> bool {
    let main_slot = match slot.name.as_str() {
        "Weapon 2" => "Weapon 1",
        "Weapon 2 Swap" => "Weapon 1 Swap",
        _ => return true,
    };
    let find_item = |id: u32| {
        doc.items
            .iter()
            .find(|raw| raw.id == id)
            .map(Item::from_raw_item)
    };
    let Some(off_hand) = find_item(slot.item_id) else {
        return true;
    };
    let Some(off_base) = find_base(data, &off_hand) else {
        return true;
    };
    let main_id = set.slots.iter().find(|other| other.name == main_slot);
    let Some(main) = main_id.and_then(|main| find_item(main.item_id)) else {
        return fits_main_hand(None, off_base, off_hand.rarity);
    };
    find_base(data, &main).is_none_or(|main| {
        fits_main_hand(Some(main), off_base, off_hand.rarity)
            || (main.item_type == "Bow"
                && off_base.item_type == "Wand"
                && env.db.flag(&["ArcaneArchery"], &EvalConfig::default()))
    })
}

/// Returns whether no item is in the hands of the active weapon set.
pub(in crate::calc) fn hands_empty(env: &Env, doc: &BuildDocument, data: &GameDataBundle) -> bool {
    active_item_set(doc).is_none_or(|set| {
        !set.slots.iter().any(|slot| {
            slot.item_id != 0
                && slot_in_use(&slot.name, set.use_second_weapon_set)
                && matches!(
                    slot.name.as_str(),
                    "Weapon 1" | "Weapon 2" | "Weapon 1 Swap" | "Weapon 2 Swap"
                )
                && doc.items.iter().any(|item| item.id == slot.item_id)
                && valid_off_hand(env, doc, set, slot, data)
        })
    })
}

fn fits_main_hand(main: Option<&BaseItemDef>, off: &BaseItemDef, rarity: Rarity) -> bool {
    let main_type = main.map(|base| base.item_type.as_str());
    let off_type = off.item_type.as_str();
    match main_type {
        Some("Bow") => off_type == "Quiver",
        Some("Talisman") => {
            off_type == "Sceptre" && !matches!(rarity, Rarity::Unique | Rarity::Relic)
        }
        Some("Staff") => off_type == "Focus",
        _ => {
            main_type.is_none_or(|main| {
                is_one_hand_weapon(main) || is_giants(main) || matches!(main, "Wand" | "Sceptre")
            }) && (matches!(off_type, "Shield" | "Focus" | "Sceptre")
                || (is_one_hand_weapon(off_type)
                    && !matches!(main_type, Some("Wand" | "Sceptre"))
                    && off_type != "Spear")
                || is_giants(off_type))
        }
    }
}

/// Martial weapons for one hand (the `one_hand_weapon` tag).
fn is_one_hand_weapon(item_type: &str) -> bool {
    item_type.starts_with("One Hand") || matches!(item_type, "Claw" | "Dagger" | "Flail" | "Spear")
}

/// Weapons that Giant's Blood allows in one hand.
fn is_giants(item_type: &str) -> bool {
    ["Axe", "Mace", "Sword"]
        .iter()
        .any(|kind| item_type.ends_with(kind))
}
