//! Equipment slot definitions and availability in a build.

use pob_core::Game;
use pob_core::build_xml::{BuildDocument, RawItem};

use crate::build_state::items::charms;
use crate::build_state::items::{
    CardCharacter, ItemReader, active_item_set_ref, is_toggleable_consumable_slot,
};
use crate::{
    BuildError, GameData, UnifiedCalcOutput, active_spec, evaluate_build, weapon_set_count,
};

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
            "Weapon 1 Set 3"
                | "Weapon 2 Set 3"
                | "Arm 1"
                | "Arm 2"
                | "Leg 1"
                | "Leg 2"
                | "Prospero's Coin 1"
                | "Prospero's Coin 2"
        ),
    }
}

pub(in crate::build_state::items) fn checked_slot(
    game: Game,
    slot: &str,
) -> Result<&str, BuildError> {
    let slot = slot.trim();
    if gear_slot(game, slot)
        || is_toggleable_consumable_slot(game, slot)
        || equipment_socket(game, slot).is_some_and(|(parent, _)| gear_slot(game, parent))
    {
        return Ok(slot);
    }
    Err(BuildError::InvalidInput(format!(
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

const POE2_EQUIP_SLOTS: [&str; 29] = [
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
    "Charm 4",
    "Charm 5",
    "Charm 6",
    "Flask 1",
    "Flask 2",
    "Arm 1",
    "Arm 2",
    "Leg 1",
    "Leg 2",
    "Prospero's Coin 1",
    "Prospero's Coin 2",
];

/// The equipment slots of a game, ordered like the UI slot list.
#[must_use]
pub const fn equip_slots(game: Game) -> &'static [&'static str] {
    match game {
        Game::Poe1 => &POE1_EQUIP_SLOTS,
        Game::Poe2 => &POE2_EQUIP_SLOTS,
    }
}

/// Equipment slots the active tree makes available, including both weapon sets.
#[must_use]
pub fn equipment_slots(
    doc: &BuildDocument,
    game_data: Option<&GameData>,
    output: &UnifiedCalcOutput,
) -> Vec<String> {
    let version = active_spec(doc)
        .and_then(|spec| spec.tree_version.as_deref())
        .or_else(|| game_data.map(|game_data| game_data.tree.tree_version.as_str()))
        .unwrap_or_default();
    let unlocks = pob_poe2::calc::SlotUnlocks {
        third_ring: output.flags.get("AdditionalRingSlot") == Some(&true),
        weapon_sets: weapon_set_count(
            doc,
            game_data.map(|game_data| &game_data.constants),
            output.flags.get("AdditionalWeaponSet") == Some(&true),
        ),
        prosperos_coins: output.flags.get("EnableProsperosCoins") == Some(&true),
    };
    let mut slots: Vec<_> = equip_slots(doc.game)
        .iter()
        .filter(|slot| {
            available(doc.game, slot, version, unlocks)
                && (doc.game != Game::Poe2 || charms::visible(slot, charms::limit(output)))
        })
        .map(|slot| (*slot).to_owned())
        .collect();
    let sockets = gear_socket_slots(doc, game_data, &slots);
    slots.extend(sockets);
    slots
}

pub(super) fn gear_socket_slots(
    doc: &BuildDocument,
    game_data: Option<&GameData>,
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
        .then(|| game_data.map(|game_data| ItemReader::new(doc.game, Some(game_data))))
        .flatten();
    set.slots
        .iter()
        .filter(|entry| parents.contains(&entry.name))
        .filter_map(|entry| {
            let item = doc.items.iter().find(|item| item.id == entry.item_id)?;
            let count = socket_count(doc, game_data, reader.as_ref(), item);
            Some((entry.name.as_str(), count))
        })
        .flat_map(|(parent, count)| {
            (1..=count).map(move |number| format!("{parent} {kind} Socket {number}"))
        })
        .collect()
}

fn socket_count(
    doc: &BuildDocument,
    game_data: Option<&GameData>,
    reader: Option<&ItemReader<'_>>,
    item: &RawItem,
) -> u32 {
    match doc.game {
        Game::Poe1 => game_data
            .zip(reader)
            .and_then(|(game_data, reader)| reader.card(item, game_data, CardCharacter::of(doc)))
            .map_or(0, |card| card.jewel_sockets),
        Game::Poe2 => {
            let fallback = pob_poe2::mod_parser::ModParser::empty();
            let parser = game_data
                .and_then(|gd| gd.poe2_parser().ok())
                .unwrap_or(&fallback);
            pob_poe2::calc::jewel_socket_count(item, parser)
        }
    }
}

fn socket_exists(
    doc: &BuildDocument,
    game_data: Option<&GameData>,
    parent: &str,
    number: u32,
) -> bool {
    let item = active_item_set_ref(doc)
        .and_then(|set| set.slots.iter().find(|entry| entry.name == parent))
        .and_then(|entry| doc.items.iter().find(|item| item.id == entry.item_id));
    let reader = (doc.game == Game::Poe1)
        .then(|| game_data.map(|game_data| ItemReader::new(doc.game, Some(game_data))))
        .flatten();
    item.is_some_and(|item| number <= socket_count(doc, game_data, reader.as_ref(), item))
}

fn available(game: Game, slot: &str, version: &str, unlocks: pob_poe2::calc::SlotUnlocks) -> bool {
    match game {
        Game::Poe1 => pob_poe1::calc::equipment_slot_available(slot, version, unlocks.third_ring),
        Game::Poe2 => pob_poe2::calc::equipment_slot_available(slot, unlocks),
    }
}

pub(in crate::build_state::items) fn check_slot_available(
    doc: &BuildDocument,
    slot: &str,
    game_data: Option<&GameData>,
) -> Result<(), BuildError> {
    let slot = checked_slot(doc.game, slot)?;
    let socket = equipment_socket(doc.game, slot);
    let parent = socket.map_or(slot, |(parent, _)| parent);
    let version = active_spec(doc)
        .and_then(|spec| spec.tree_version.as_deref())
        .or_else(|| game_data.map(|game_data| game_data.tree.tree_version.as_str()))
        .unwrap_or_default();
    let has_flag = |flag: &str| -> Result<bool, BuildError> {
        Ok(match game_data {
            Some(game_data) => evaluate_build(doc, game_data)?.flags.get(flag) == Some(&true),
            None => false,
        })
    };
    let weapon_sets = |additional_set: bool| {
        let constants = game_data.map(|game_data| &game_data.constants);
        weapon_set_count(doc, constants, additional_set)
    };
    // The calculation is only necessary for a weapon set that the build does not have without it.
    let needs_additional_set =
        pob_poe2::calc::weapon_slot_set(parent).is_some_and(|set| set > weapon_sets(false));
    let unlocks = pob_poe2::calc::SlotUnlocks {
        third_ring: parent == "Ring 3" && has_flag("AdditionalRingSlot")?,
        weapon_sets: weapon_sets(needs_additional_set && has_flag("AdditionalWeaponSet")?),
        prosperos_coins: parent.starts_with("Prospero's Coin") && has_flag("EnableProsperosCoins")?,
    };
    let hidden_charm = doc.game == Game::Poe2
        && !charms::visible(parent, 0.0)
        && match game_data {
            Some(game_data) => {
                !charms::visible(parent, charms::limit(&evaluate_build(doc, game_data)?))
            }
            None => true,
        };
    if hidden_charm
        || !available(doc.game, parent, version, unlocks)
        || socket.is_some_and(|(parent, number)| !socket_exists(doc, game_data, parent, number))
    {
        return Err(BuildError::InvalidInput(format!(
            "slot '{slot}' is unavailable"
        )));
    }
    Ok(())
}
