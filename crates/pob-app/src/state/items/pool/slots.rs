//! Equipment slots and the items that each one accepts.

use pob_core::Game;
use pob_core::build_xml::RawItem;
use pob_data_gen::game_data::{BaseItemDef, GameDataBundle, UniqueItemDef};

use crate::AppError;
use crate::state::items::craft::identity::{
    item_class_from_text, raw_base_name, resolve_base, resolve_item_type,
};
use crate::state::items::is_toggleable_consumable_slot;

fn socket_parent(game: Game, slot: &str) -> Option<&str> {
    let marker = match game {
        Game::Poe1 => " Abyssal Socket ",
        Game::Poe2 => " Jewel Socket ",
    };
    let (parent, index) = slot.split_once(marker)?;
    index.parse::<u32>().ok().filter(|&index| index > 0)?;
    Some(parent)
}

fn gear_slot(game: Game, slot: &str) -> bool {
    matches!(
        slot,
        "Weapon 1"
            | "Weapon 2"
            | "Weapon 1 Swap"
            | "Weapon 2 Swap"
            | "Helmet"
            | "Body Armour"
            | "Gloves"
            | "Boots"
            | "Belt"
            | "Amulet"
            | "Ring 1"
            | "Ring 2"
            | "Ring 3"
    ) || match game {
        Game::Poe1 => matches!(
            slot,
            "Graft 1" | "Graft 2" | "Head" | "Body" | "Arm" | "Leg"
        ),
        Game::Poe2 => matches!(slot, "Arm 1" | "Arm 2" | "Leg 1" | "Leg 2"),
    }
}

pub(in crate::state::items) fn checked_slot(game: Game, slot: &str) -> Result<&str, AppError> {
    let slot = slot.trim();
    if gear_slot(game, slot)
        || is_toggleable_consumable_slot(game, slot)
        || socket_parent(game, slot).is_some_and(|parent| gear_slot(game, parent))
    {
        return Ok(slot);
    }
    Err(AppError::InvalidInput(format!(
        "invalid {game:?} item slot '{slot}'"
    )))
}

const POE1_EQUIP_SLOTS: [&str; 24] = [
    "Weapon 1",
    "Weapon 2",
    "Weapon 1 Swap",
    "Weapon 2 Swap",
    "Helmet",
    "Body Armour",
    "Gloves",
    "Boots",
    "Amulet",
    "Ring 1",
    "Ring 2",
    "Ring 3",
    "Belt",
    "Flask 1",
    "Flask 2",
    "Flask 3",
    "Flask 4",
    "Flask 5",
    "Graft 1",
    "Graft 2",
    "Head",
    "Body",
    "Arm",
    "Leg",
];

const POE2_EQUIP_SLOTS: [&str; 22] = [
    "Weapon 1",
    "Weapon 2",
    "Weapon 1 Swap",
    "Weapon 2 Swap",
    "Helmet",
    "Body Armour",
    "Gloves",
    "Boots",
    "Amulet",
    "Ring 1",
    "Ring 2",
    "Ring 3",
    "Belt",
    "Charm 1",
    "Charm 2",
    "Charm 3",
    "Flask 1",
    "Flask 2",
    "Arm 1",
    "Arm 2",
    "Leg 1",
    "Leg 2",
];

fn slot_accepts_poe2_flask(slot: &str, base_name: &str, strict: bool) -> bool {
    let expected = if slot == "Flask 1" {
        "Life Flask"
    } else {
        "Mana Flask"
    };
    if base_name.ends_with(expected) {
        return true;
    }
    if strict {
        return false;
    }
    let lower = base_name.to_ascii_lowercase();
    if lower.contains("life") {
        slot == "Flask 1"
    } else if lower.contains("mana") {
        slot == "Flask 2"
    } else {
        true
    }
}

fn slot_accepts_type(
    game: Game,
    slot: &str,
    item_type: &str,
    base_name: &str,
    base: Option<&BaseItemDef>,
    strict_poe2_flask: bool,
) -> bool {
    if socket_parent(game, slot).is_some() {
        return item_type == "Jewel" && (game == Game::Poe2 || base_name.ends_with("Eye Jewel"));
    }
    match slot.trim_end_matches(" Swap") {
        "Weapon 1" => weapon_type(item_type) && !(game == Game::Poe2 && item_type == "Sceptre"),
        "Weapon 2" => {
            matches!(item_type, "Shield" | "Quiver" | "Focus")
                || (weapon_type(item_type)
                    && !two_handed(item_type)
                    && !(game == Game::Poe2 && item_type == "Spear"))
        }
        "Ring 1" | "Ring 2" | "Ring 3" => item_type == "Ring",
        "Graft 1" | "Graft 2" => game == Game::Poe1 && item_type == "Graft",
        "Arm 1" | "Arm 2" => limb_matches(item_type, base, base_name, "Arm"),
        "Leg 1" | "Leg 2" => limb_matches(item_type, base, base_name, "Leg"),
        "Head" | "Body" | "Arm" | "Leg" if item_type == "Viscera" => {
            let tag = format!("viscera_{}", slot.to_ascii_lowercase());
            base.is_some_and(|base| base.tags.contains(&tag))
        }
        "Flask 1" | "Flask 2" if game == Game::Poe2 => {
            item_type == "Flask" && slot_accepts_poe2_flask(slot, base_name, strict_poe2_flask)
        }
        slot if slot.starts_with("Flask ") => matches!(item_type, "Flask" | "Tincture"),
        slot if slot.starts_with("Charm ") => game == Game::Poe2 && item_type == "Charm",
        slot => item_type == slot,
    }
}

fn limb_matches(item_type: &str, base: Option<&BaseItemDef>, name: &str, part: &str) -> bool {
    item_type == "Transcendent Limb"
        && base.map_or_else(
            || name.ends_with(part),
            |base| {
                base.sub_type
                    .as_deref()
                    .is_some_and(|kind| kind.ends_with(part))
            },
        )
}

pub(in crate::state::items) fn slot_accepts_unique(
    game: Game,
    slot: &str,
    item: &UniqueItemDef,
    data: &GameDataBundle,
) -> bool {
    if socket_parent(game, slot).is_some() && game == Game::Poe2 {
        return false;
    }
    let base = resolve_base(&item.base_name, data);
    slot_accepts_type(game, slot, &item.item_type, &item.base_name, base, true)
}

/// The equipment slots of a game, ordered like the UI slot list.
pub(super) const fn equip_slots(game: Game) -> &'static [&'static str] {
    match game {
        Game::Poe1 => &POE1_EQUIP_SLOTS,
        Game::Poe2 => &POE2_EQUIP_SLOTS,
    }
}

/// Returns the valid equipment slots for `raw` in `game`, ordered like the UI slot list.
///
/// Returns empty for jewels. Unknown item types fall back to all equipment slots.
#[must_use]
pub fn compatible_item_slots(
    game: Game,
    raw: &RawItem,
    data: Option<&GameDataBundle>,
) -> Vec<String> {
    let slots = equip_slots(game).iter().copied();
    accepted_slots(game, raw, data, slots)
        .into_iter()
        .map(str::to_owned)
        .collect()
}

/// Returns the slots of `slots` that accept `raw`. An item of unknown type fits all of them.
pub(super) fn accepted_slots<'a>(
    game: Game,
    raw: &RawItem,
    data: Option<&GameDataBundle>,
    slots: impl Iterator<Item = &'a str>,
) -> Vec<&'a str> {
    let base_name = raw_base_name(&raw.text);
    let item_class = item_class_from_text(&raw.text);
    let Some(item_type) = resolve_item_type(game, &base_name, item_class, &raw.text, data) else {
        return slots.collect();
    };
    let base = data.and_then(|bundle| resolve_base(&base_name, bundle));
    let resolved_base = base.map_or(base_name.as_str(), |base| base.name.as_str());
    slots
        .filter(|slot| slot_accepts_type(game, slot, &item_type, resolved_base, base, false))
        .collect()
}

/// Whether an off-hand item goes with the type of the weapon in the main hand
/// (`ItemsTabClass:IsItemValidForSlot`). Like the calculation, it counts the keystones that allow
/// more pairs of `PoE` 2 weapons as allocated.
pub(super) fn fits_main_hand(game: Game, main: Option<&str>, off: &str) -> bool {
    let one_handed = weapon_type(off) && !two_handed(off);
    match (game, main) {
        (_, Some("Bow")) => off == "Quiver",
        (Game::Poe1, None) => off == "Shield" || one_handed,
        (Game::Poe1, Some(main)) => {
            !two_handed(main)
                && (off == "Shield" || (one_handed && (main == "Wand") == (off == "Wand")))
        }
        (Game::Poe2, Some("Talisman")) => off == "Sceptre",
        (Game::Poe2, Some("Staff")) => off == "Focus",
        (Game::Poe2, main) => {
            main.is_none_or(|main| !two_handed(main) || giants_blood(main))
                && (matches!(off, "Shield" | "Focus" | "Sceptre")
                    || (one_handed
                        && !matches!(main, Some("Wand" | "Sceptre"))
                        && !matches!(off, "Spear" | "Wand"))
                    || giants_blood(off))
        }
    }
}

/// Weapons that Giant's Blood allows in one hand.
fn giants_blood(item_type: &str) -> bool {
    ["Axe", "Mace", "Sword"]
        .iter()
        .any(|kind| item_type.ends_with(kind))
}

pub(super) fn validate_pool_item_slot(
    game: Game,
    slot: &str,
    raw: &RawItem,
    data: Option<&GameDataBundle>,
) -> Result<(), AppError> {
    let base_name = raw_base_name(&raw.text);
    let item_class = item_class_from_text(&raw.text);
    let Some(item_type) = resolve_item_type(game, &base_name, item_class, &raw.text, data) else {
        return Ok(());
    };
    let base = data.and_then(|bundle| resolve_base(&base_name, bundle));
    let resolved_base = base.map_or(base_name.as_str(), |base| base.name.as_str());
    if !slot_accepts_type(game, slot, &item_type, resolved_base, base, false) {
        return Err(AppError::InvalidInput(format!(
            "cannot equip {item_type} into slot '{slot}'"
        )));
    }
    Ok(())
}

fn weapon_type(item_type: &str) -> bool {
    two_handed(item_type)
        || item_type.starts_with("One Hand")
        || matches!(
            item_type,
            "Claw" | "Dagger" | "Rune Dagger" | "Flail" | "Sceptre" | "Spear" | "Wand" | "TrapTool"
        )
}

fn two_handed(item_type: &str) -> bool {
    item_type.starts_with("Two Hand")
        || matches!(
            item_type,
            "Bow" | "Crossbow" | "Staff" | "Warstaff" | "Fishing Rod" | "Talisman"
        )
}
