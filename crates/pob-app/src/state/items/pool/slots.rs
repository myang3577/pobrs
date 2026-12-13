//! Equipment slots and the items that each one accepts.

use pob_core::Game;
use pob_core::build_xml::{BuildDocument, RawItem};
use pob_data_gen::constants::GameConstants;
use pob_data_gen::game_data::{BaseItemDef, GameDataBundle};

use crate::state::items::craft::identity::{
    item_class_from_text, raw_base_name, resolve_base, resolve_item_type,
};
use crate::state::items::{ItemReader, active_item_set_ref, is_toggleable_consumable_slot};
use crate::{AppError, GameBundle, UnifiedCalcOutput, active_spec, evaluate_build};

pub(super) fn equipment_socket(game: Game, slot: &str) -> Option<(&str, u32)> {
    let marker = match game {
        Game::Poe1 => " Abyssal Socket ",
        Game::Poe2 => " Jewel Socket ",
    };
    let (parent, index) = slot.split_once(marker)?;
    let index = index.parse::<u32>().ok().filter(|&index| index > 0)?;
    Some((parent, index))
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
        Game::Poe2 => matches!(
            slot,
            "Weapon 1 Set 3" | "Weapon 2 Set 3" | "Arm 1" | "Arm 2" | "Leg 1" | "Leg 2"
        ),
    }
}

pub(in crate::state::items) fn checked_slot(game: Game, slot: &str) -> Result<&str, AppError> {
    let slot = slot.trim();
    if gear_slot(game, slot)
        || is_toggleable_consumable_slot(game, slot)
        || equipment_socket(game, slot).is_some_and(|(parent, _)| gear_slot(game, parent))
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

const POE2_EQUIP_SLOTS: [&str; 24] = [
    "Weapon 1",
    "Weapon 2",
    "Weapon 1 Swap",
    "Weapon 2 Swap",
    "Weapon 1 Set 3",
    "Weapon 2 Set 3",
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

fn slot_accepts_poe2_flask(slot: &str, base_name: &str) -> bool {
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
) -> bool {
    if equipment_socket(game, slot).is_some() {
        return item_type == "Jewel" && (game == Game::Poe2 || base_name.ends_with("Eye Jewel"));
    }
    let base_slot = slot
        .strip_suffix(" Swap")
        .or_else(|| slot.strip_suffix(" Set 3"))
        .unwrap_or(slot);
    match base_slot {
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
            item_type == "Flask" && slot_accepts_poe2_flask(slot, base_name)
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

/// The equipment slots of a game, ordered like the UI slot list.
pub(super) const fn equip_slots(game: Game) -> &'static [&'static str] {
    match game {
        Game::Poe1 => &POE1_EQUIP_SLOTS,
        Game::Poe2 => &POE2_EQUIP_SLOTS,
    }
}

/// Equipment slots the active tree makes available, including both weapon sets.
#[must_use]
pub fn equipment_slots(
    doc: &BuildDocument,
    bundle: Option<&GameBundle>,
    output: &UnifiedCalcOutput,
) -> Vec<String> {
    let version = active_spec(doc)
        .and_then(|spec| spec.tree_version.as_deref())
        .or_else(|| bundle.map(|bundle| bundle.tree.tree_version.as_str()))
        .unwrap_or_default();
    let third_ring = output.flags.get("AdditionalRingSlot") == Some(&true);
    let third_weapon_set = active_item_set_ref(doc).is_some_and(|set| set.weapon_set == 3)
        || output.flags.get("AdditionalWeaponSet") == Some(&true);
    let mut slots: Vec<_> = equip_slots(doc.game)
        .iter()
        .filter(|slot| available(doc.game, slot, version, third_ring, third_weapon_set))
        .map(|slot| (*slot).to_owned())
        .collect();
    let sockets = gear_socket_slots(doc, bundle, &slots);
    slots.extend(sockets);
    slots
}

fn gear_socket_slots(
    doc: &BuildDocument,
    bundle: Option<&GameBundle>,
    parents: &[String],
) -> Vec<String> {
    let kind = match doc.game {
        Game::Poe1 => "Abyssal",
        Game::Poe2 => "Jewel",
    };
    let Some(set) = active_item_set_ref(doc) else {
        return Vec::new();
    };
    let reader = (doc.game == Game::Poe1)
        .then(|| bundle.map(|bundle| ItemReader::new(doc.game, Some(&bundle.data))))
        .flatten();
    set.slots
        .iter()
        .filter(|entry| parents.contains(&entry.name))
        .filter_map(|entry| {
            let item = doc.items.iter().find(|item| item.id == entry.item_id)?;
            let count = socket_count(doc, bundle, reader.as_ref(), item);
            Some((entry.name.as_str(), count))
        })
        .flat_map(|(parent, count)| {
            (1..=count).map(move |number| format!("{parent} {kind} Socket {number}"))
        })
        .collect()
}

fn socket_count(
    doc: &BuildDocument,
    bundle: Option<&GameBundle>,
    reader: Option<&ItemReader<'_>>,
    item: &RawItem,
) -> u32 {
    match doc.game {
        Game::Poe1 => bundle
            .zip(reader)
            .and_then(|(bundle, reader)| reader.card(item, &bundle.constants, doc.meta.level))
            .map_or(0, |card| card.jewel_sockets),
        Game::Poe2 => pob_poe2::calc::jewel_socket_count(item),
    }
}

fn socket_exists(
    doc: &BuildDocument,
    bundle: Option<&GameBundle>,
    parent: &str,
    number: u32,
) -> bool {
    let item = active_item_set_ref(doc)
        .and_then(|set| set.slots.iter().find(|entry| entry.name == parent))
        .and_then(|entry| doc.items.iter().find(|item| item.id == entry.item_id));
    let reader = (doc.game == Game::Poe1)
        .then(|| bundle.map(|bundle| ItemReader::new(doc.game, Some(&bundle.data))))
        .flatten();
    item.is_some_and(|item| number <= socket_count(doc, bundle, reader.as_ref(), item))
}

fn available(
    game: Game,
    slot: &str,
    version: &str,
    third_ring: bool,
    third_weapon_set: bool,
) -> bool {
    match game {
        Game::Poe1 => pob_poe1::calc::equipment_slot_available(slot, version, third_ring),
        Game::Poe2 => pob_poe2::calc::equipment_slot_available(slot, third_ring, third_weapon_set),
    }
}

pub(in crate::state::items) fn check_slot_available(
    doc: &BuildDocument,
    slot: &str,
    bundle: Option<&GameBundle>,
) -> Result<(), AppError> {
    let slot = checked_slot(doc.game, slot)?;
    let socket = equipment_socket(doc.game, slot);
    let parent = socket.map_or(slot, |(parent, _)| parent);
    let version = active_spec(doc)
        .and_then(|spec| spec.tree_version.as_deref())
        .or_else(|| bundle.map(|bundle| bundle.tree.tree_version.as_str()))
        .unwrap_or_default();
    let third_ring = match (parent, bundle) {
        ("Ring 3", Some(bundle)) => {
            evaluate_build(doc, bundle)?.flags.get("AdditionalRingSlot") == Some(&true)
        }
        _ => false,
    };
    let third_weapon_set = matches!(parent, "Weapon 1 Set 3" | "Weapon 2 Set 3")
        && (active_item_set_ref(doc).is_some_and(|set| set.weapon_set == 3)
            || bundle.is_some_and(|bundle| {
                evaluate_build(doc, bundle)
                    .is_ok_and(|out| out.flags.get("AdditionalWeaponSet") == Some(&true))
            }));
    if !available(doc.game, parent, version, third_ring, third_weapon_set)
        || socket.is_some_and(|(parent, number)| !socket_exists(doc, bundle, parent, number))
    {
        return Err(AppError::InvalidInput(format!(
            "slot '{slot}' is unavailable"
        )));
    }
    Ok(())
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
    accepted_slots(game, raw, data, slots, |_, _| None)
        .into_iter()
        .map(str::to_owned)
        .collect()
}

/// Returns the available destinations in this build that accept the item.
#[must_use]
pub fn compatible_build_item_slots(
    doc: &BuildDocument,
    bundle: Option<&GameBundle>,
    raw: &RawItem,
    slots: &[String],
) -> Vec<String> {
    accepted_build_slots(doc, bundle, raw, slots.iter().map(String::as_str))
        .into_iter()
        .map(str::to_owned)
        .collect()
}

pub(super) fn accepted_build_slots<'a>(
    doc: &BuildDocument,
    bundle: Option<&GameBundle>,
    raw: &RawItem,
    slots: impl Iterator<Item = &'a str>,
) -> Vec<&'a str> {
    let data = bundle.map(|bundle| &bundle.data);
    accepted_slots(doc.game, raw, data, slots, |slot, kind| {
        if let Some((parent, _)) = equipment_socket(doc.game, slot)
            && doc.game == Game::Poe2
        {
            return Some(poe2_socket_accepts(doc, parent, raw, data));
        }
        if kind.is_some_and(|kind| {
            !weapon_type(kind) && !matches!(kind, "Shield" | "Quiver" | "Focus")
        }) {
            return None;
        }
        off_hand_compatible(doc, bundle?, slot, raw)
    })
}

fn accepted_slots<'a>(
    game: Game,
    raw: &RawItem,
    data: Option<&GameDataBundle>,
    slots: impl Iterator<Item = &'a str>,
    build_accepts: impl Fn(&str, Option<&str>) -> Option<bool>,
) -> Vec<&'a str> {
    let base_name = raw_base_name(&raw.text);
    let item_class = item_class_from_text(&raw.text);
    let item_type = resolve_item_type(game, &base_name, item_class, &raw.text, data);
    let base = data.and_then(|bundle| resolve_base(&base_name, bundle));
    let resolved_base = base.map_or(base_name.as_str(), |base| base.name.as_str());
    slots
        .filter(|slot| {
            if equipment_socket(game, slot).is_some()
                && (item_type.as_deref() != Some("Jewel")
                    || (game == Game::Poe2 && is_unique(&raw.text)))
            {
                return false;
            }
            build_accepts(slot, item_type.as_deref()).unwrap_or_else(|| {
                item_type
                    .as_deref()
                    .is_none_or(|kind| slot_accepts_type(game, slot, kind, resolved_base, base))
            })
        })
        .collect()
}

/// Whether the item in the `PoE` 2 equipment slot `parent` takes the base of the jewel `raw`.
fn poe2_socket_accepts(
    doc: &BuildDocument,
    parent: &str,
    raw: &RawItem,
    data: Option<&GameDataBundle>,
) -> bool {
    let base_name = raw_base_name(&raw.text);
    let base = data
        .and_then(|data| resolve_base(&base_name, data))
        .map_or(base_name.as_str(), |base| base.name.as_str());
    active_item_set_ref(doc)
        .and_then(|set| set.slots.iter().find(|entry| entry.name == parent))
        .and_then(|entry| doc.items.iter().find(|item| item.id == entry.item_id))
        .is_none_or(|item| pob_poe2::calc::jewel_socket_accepts(item, base))
}

fn off_hand_compatible(
    doc: &BuildDocument,
    bundle: &GameBundle,
    slot: &str,
    raw: &RawItem,
) -> Option<bool> {
    let main_slot = match slot {
        "Weapon 2" => "Weapon 1",
        "Weapon 2 Swap" => "Weapon 1 Swap",
        "Weapon 2 Set 3" => "Weapon 1 Set 3",
        _ => return None,
    };
    let data = &bundle.data;
    match &bundle.constants {
        GameConstants::Poe1(_) => {
            let main = active_item_set_ref(doc)
                .and_then(|set| set.slots.iter().find(|entry| entry.name == main_slot))
                .and_then(|entry| doc.items.iter().find(|item| item.id == entry.item_id));
            pob_poe1::calc::equipment_off_hand_compatible(main, raw, data)
        }
        GameConstants::Poe2(constants) => {
            let version = active_spec(doc).and_then(|spec| spec.tree_version.as_deref());
            let tree = bundle.tree_for_version(version).ok()?;
            let game = pob_poe2::calc::Poe2GameData {
                tree,
                data,
                constants,
                conquest_source: None,
            };
            pob_poe2::calc::equipment_off_hand_compatible(doc, slot, raw, game)
        }
    }
}

pub(in crate::state::items) fn validate_item_slot(
    doc: &BuildDocument,
    slot: &str,
    raw: &RawItem,
    bundle: Option<&GameBundle>,
) -> Result<(), AppError> {
    check_slot_available(doc, slot, bundle)?;
    if accepted_build_slots(doc, bundle, raw, std::iter::once(slot)).is_empty() {
        return Err(AppError::InvalidInput(format!(
            "item does not fit slot '{slot}'"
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

pub(super) fn is_unique(text: &str) -> bool {
    text.lines()
        .find_map(|line| line.trim().strip_prefix("Rarity:"))
        .is_some_and(|rarity| {
            let rarity = rarity.trim();
            rarity.eq_ignore_ascii_case("unique") || rarity.eq_ignore_ascii_case("relic")
        })
}
