//! Items that fit their slots, and off-hand items that the main hand allows
//! (`ItemsTabClass:IsItemValidForSlot`). Upstream unequips the other ones when it loads a build
//! (`ItemSlotControl:Populate`).

use pob_core::build_xml::RawItem;
use pob_data_gen::game_data::GameDataBundle;

use super::item_bases;
use crate::item::{ItemBases, ParsedItem};
use crate::mod_parser::ModParser;

/// Whether the off hand item type `off_type` fits with the main hand item type `main_type`.
/// `one_handed` tells the weapon types that take one hand (`data.weaponTypeInfo`).
fn valid_off_hand(
    one_handed: impl Fn(&str) -> bool,
    main_type: Option<&str>,
    off_type: &str,
) -> bool {
    match main_type {
        None => off_type == "Shield" || one_handed(off_type),
        Some("Bow") => off_type == "Quiver",
        Some(main) => {
            one_handed(main)
                && (off_type == "Shield"
                    || (one_handed(off_type) && (main == "Wand") == (off_type == "Wand")))
        }
    }
}

/// Whether the off-hand item fits. Returns `None` when its base is unknown.
#[must_use]
pub fn equipment_off_hand_compatible(
    main: Option<&RawItem>,
    off: &RawItem,
    data: &GameDataBundle,
    parser: &ModParser,
) -> Option<bool> {
    let options = item_bases(data);
    let weapon_type = |raw| {
        let item = ParsedItem::from_raw_item(raw, &options, parser);
        item.base_name
            .as_deref()
            .and_then(|name| options.get(name))
            .map(|base| base.item_type.as_str())
    };
    let off_type = weapon_type(off)?;
    let one_handed = |kind: &str| data.weapon_type(kind).is_some_and(|kind| kind.one_hand);
    Some(match main.map(weapon_type) {
        Some(None) => true,
        main => valid_off_hand(one_handed, main.flatten(), off_type),
    })
}

/// Whether an item of the type `item_type` fits the slot `slot`. The weapon, jewel, and Wickerman
/// slots have their own rules; a main hand needs a weapon.
fn fits_slot(slot: &str, item_type: &str, is_weapon: bool) -> bool {
    let slot_type = slot
        .rsplit_once(' ')
        .filter(|(_, number)| !number.is_empty() && number.bytes().all(|b| b.is_ascii_digit()))
        .map_or(slot, |(kind, _)| kind);
    match slot_type {
        _ if item_type == slot_type => true,
        "Weapon" if slot == "Weapon 1" => is_weapon,
        "Weapon" | "Head" | "Body" | "Arm" | "Leg" => true,
        "Flask" => item_type == "Tincture",
        _ => slot.contains("Abyssal Socket") && item_type == "Jewel",
    }
}

/// Removes the items that do not fit their slots. An item with an unknown base stays.
pub(super) fn without_misplaced(
    mut worn: Vec<(String, u32, ParsedItem)>,
    options: &ItemBases,
) -> Vec<(String, u32, ParsedItem)> {
    worn.retain(|(slot, _, item)| {
        let base = item.base_name.as_deref().and_then(|name| options.get(name));
        base.is_none_or(|base| fits_slot(slot, &base.item_type, base.weapon.is_some()))
    });
    worn
}

/// Removes the `Weapon 2` item when the `Weapon 1` item does not allow it. An item with an unknown
/// base stays.
pub(super) fn without_invalid_off_hand(
    mut worn: Vec<(String, u32, ParsedItem)>,
    options: &ItemBases,
) -> Vec<(String, u32, ParsedItem)> {
    let item_type = |slot: &str| {
        let (_, _, item) = worn.iter().find(|(name, _, _)| name == slot)?;
        let base = item.base_name.as_deref().and_then(|name| options.get(name));
        Some(base.map(|base| base.item_type.as_str()))
    };
    let main_type = item_type("Weapon 1");
    let valid = match (main_type, item_type("Weapon 2")) {
        (Some(None), _) | (_, None | Some(None)) => true,
        (main, Some(Some(off_type))) => {
            let one_handed =
                |kind: &str| options.weapon_type(kind).is_some_and(|kind| kind.one_hand);
            valid_off_hand(one_handed, main.flatten(), off_type)
        }
    };
    if !valid {
        worn.retain(|(name, _, _)| name != "Weapon 2");
    }
    worn
}

#[cfg(test)]
mod tests {
    use super::{fits_slot, valid_off_hand};

    /// The off hand rule with the one handed types that the tests use.
    fn valid(main_type: Option<&str>, off_type: &str) -> bool {
        let one_handed =
            |kind: &str| matches!(kind, "Claw" | "Dagger" | "One Handed Sword" | "Wand");
        valid_off_hand(one_handed, main_type, off_type)
    }

    #[test]
    fn an_item_fits_a_slot_of_its_type() {
        assert!(fits_slot("Ring 2", "Ring", false));
        assert!(fits_slot("Body Armour", "Body Armour", false));
        assert!(fits_slot("Flask 3", "Tincture", false));
        // Corpse Rose, a wand, in the amulet slot does not count.
        assert!(!fits_slot("Amulet", "Wand", true));
        assert!(!fits_slot("Weapon 1", "Amulet", false));
        assert!(fits_slot("Weapon 1", "Wand", true));
    }

    #[test]
    fn a_quiver_needs_a_bow() {
        assert!(valid(Some("Bow"), "Quiver"));
        for main in [None, Some("Wand"), Some("Staff")] {
            assert!(!valid(main, "Quiver"), "{main:?}");
        }
        assert!(!valid(Some("Bow"), "Shield"));
    }

    #[test]
    fn a_two_handed_weapon_allows_no_off_hand() {
        assert!(!valid(Some("Two Handed Axe"), "Shield"));
        assert!(!valid(Some("Staff"), "Claw"));
    }

    #[test]
    fn a_wand_pairs_only_with_a_wand() {
        assert!(valid(Some("Wand"), "Wand"));
        assert!(!valid(Some("Wand"), "Dagger"));
        assert!(!valid(Some("One Handed Sword"), "Wand"));
        assert!(valid(Some("One Handed Sword"), "Dagger"));
        assert!(valid(None, "Shield"));
    }
}
