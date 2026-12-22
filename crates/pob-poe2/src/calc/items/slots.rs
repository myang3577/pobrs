//! Slots of the active item set that the calculation uses.

use std::collections::{BTreeMap, BTreeSet};

use pob_core::build_xml::{BuildDocument, ItemSet, RawItem, SlotAssignment};
use pob_data_gen::game_data::{BaseItemDef, GameDataBundle};

use super::{enabled_lines, find_base};
use crate::calc::Poe2GameData;
use crate::calc::output::CalcOutput;
use crate::calc::setup::{Env, active_item_set, weapon_sets::passives_have_flag_in_set};
use crate::item::{Item, LineFlag, Rarity};
use crate::mod_parser::ModParser;

/// Records which of the slots that a modifier gives the build has.
pub(in crate::calc) fn record_slot_flags(env: &Env, out: &mut CalcOutput) {
    for name in [
        "AdditionalRingSlot",
        "AdditionalWeaponSet",
        "EnableProsperosCoins",
        "SocketRunesOnCharacter",
    ] {
        if env.has_flag(name) {
            out.set_flag(name, true);
        }
    }
}

/// Returns the weapon set number (`1`, `2`, or `3`) of a weapon slot (or its jewel socket), or
/// `None` for non-weapon slots.
#[must_use]
pub fn weapon_slot_set(name: &str) -> Option<u32> {
    let parent = name.split(" Jewel Socket ").next().unwrap_or_default();
    match parent {
        "Weapon 1" | "Weapon 2" => Some(1),
        "Weapon 1 Swap" | "Weapon 2 Swap" => Some(2),
        "Weapon 1 Set 3" | "Weapon 2 Set 3" => Some(3),
        _ => None,
    }
}

/// Strips the `" Swap"` or `" Set 3"` weapon set suffix from a slot name
/// (`Common.lua:baseWeaponSlotName` for a gear slot).
#[must_use]
pub fn base_weapon_slot_name(slot: &str) -> &str {
    slot.strip_suffix(" Swap")
        .or_else(|| slot.strip_suffix(" Set 3"))
        .unwrap_or(slot)
}

/// Formats a weapon slot for `weapon_set` (`1`, `2`, or `3`), matching
/// `Common.lua:weaponSetSlotName`.
#[must_use]
pub fn weapon_set_slot_name(slot: &str, weapon_set: u32) -> String {
    let base = base_weapon_slot_name(slot);
    match weapon_set {
        2 => format!("{base} Swap"),
        3 => format!("{base} Set 3"),
        _ => base.to_owned(),
    }
}

/// Returns whether a slot counts for the active weapon set.
pub(in crate::calc) fn slot_in_use(name: &str, weapon_set: u32) -> bool {
    if name.contains("Jewel Socket") || name.starts_with("Flask") || name.starts_with("Charm") {
        return false;
    }
    weapon_slot_in_use(name, weapon_set)
}

/// Whether a gear slot belongs to the selected weapon set (`1`, `2`, or `3`).
#[must_use]
pub fn weapon_slot_in_use(name: &str, weapon_set: u32) -> bool {
    weapon_slot_set(name).is_none_or(|set| set == weapon_set)
}

/// Returns the id of the jewel in a `<slot> Jewel Socket <n>` slot if the item in the parent slot
/// has at least `n` jewel sockets (`CalcSetup.lua:1445-1453`). Jewels in the sockets of an item of
/// an inactive weapon set do not apply (`ItemsTab.lua:219-223`, `CalcSetup.lua:1255`).
pub(in crate::calc) fn item_socketed_jewel(
    doc: &BuildDocument,
    set: &ItemSet,
    slot: &SlotAssignment,
    weapon_set: u32,
    parser: &ModParser,
) -> Option<u32> {
    let (parent, number) = slot.name.split_once(" Jewel Socket ")?;
    let number = number.parse::<u32>().ok().filter(|&number| number > 0)?;
    if slot.item_id == 0 || !slot_in_use(parent, weapon_set) {
        return None;
    }
    let item = item_in_slot(doc, Some(set), parent)?;
    (number <= jewel_socket_count(item, parser)).then_some(slot.item_id)
}

/// Number of sockets of an equipment item that can hold jewels.
#[must_use]
pub fn jewel_socket_count(item: &RawItem, parser: &ModParser) -> u32 {
    Item::from_raw_item(item, None, parser).jewel_sockets
}

/// Whether a jewel with base `jewel_base` fits the jewel sockets of `item`.
///
/// `You can only Socket <base> Jewels in this item` allows only the named bases (upstream
/// `canSocketJewelBase` and `IsItemValidForSlot`). An item without such a line takes any base.
#[must_use]
pub fn jewel_socket_accepts(item: &RawItem, jewel_base: &str, parser: &ModParser) -> bool {
    let item = Item::from_raw_item(item, None, parser);
    let allowed: Vec<String> = item
        .active_lines()
        .into_iter()
        .filter(|line| !line.has(LineFlag::Disabled))
        .filter_map(|line| {
            let text = line.text().trim().to_lowercase();
            let base = text
                .strip_prefix("you can only socket ")?
                .strip_suffix(" jewels in this item")?;
            Some(base.to_owned())
        })
        .collect();
    allowed.is_empty()
        || allowed
            .iter()
            .any(|base| base.eq_ignore_ascii_case(jewel_base))
}

/// The slot that a line of an item in `slot` turns off.
fn disabled_by_line(line: &str, slot: &str) -> Option<&'static str> {
    let line = line.trim().to_lowercase();
    // The number of the slot decides, also for an item that is not a ring or a weapon.
    let other = |first, second| if slot.ends_with('2') { first } else { second };
    Some(match line.as_str() {
        "can't use body armour" | "can't use chest armour" => "Body Armour",
        "can't use helmet" => "Helmet",
        "can't use other rings" => other("Ring 1", "Ring 2"),
        "uses both hand slots" => other("Weapon 1", "Weapon 2"),
        _ => return None,
    })
}

/// The slot of an item, without the weapon set. A jewel in an item has the slot of that item.
pub(super) fn item_slot(name: &str) -> &str {
    let slot = name.split(" Jewel Socket ").next().unwrap_or_default();
    base_weapon_slot_name(slot)
}

/// The slots of the items that turn off another slot, each with that slot.
fn disabling_items(
    doc: &BuildDocument,
    set: &ItemSet,
    weapon_set: u32,
    data: &GameDataBundle,
    parser: &ModParser,
) -> BTreeMap<String, &'static str> {
    let mut targets = BTreeMap::new();
    for slot in &set.slots {
        let raw = doc.items.iter().find(|item| item.id == slot.item_id);
        let Some(raw) = raw.filter(|_| slot_in_use(&slot.name, weapon_set)) else {
            continue;
        };
        let text = raw.text.to_lowercase();
        if !text.contains("can't use ") && !text.contains("uses both hand slots") {
            continue;
        }
        let name = item_slot(&slot.name);
        let lines = enabled_lines(raw, data, parser);
        if let Some(target) = lines.iter().find_map(|line| disabled_by_line(line, name)) {
            targets.insert(name.to_owned(), target);
        }
    }
    targets
}

/// Slots whose items have no effect because of a line of another item, such as `Can't use Body
/// Armour`. A disabled item disables no item (`CalcSetup.lua:1399-1458`).
pub(super) fn disabled_slots(
    env: &Env,
    doc: &BuildDocument,
    set: &ItemSet,
    data: &GameDataBundle,
) -> BTreeSet<&'static str> {
    if env.config.flag("ignoreItemDisablers") == Some(true) {
        return BTreeSet::new();
    }
    let targets = disabling_items(doc, set, env.weapon_set, data, &env.parser);
    // The items that no item disables come first. Then every second item of a chain is disabled.
    let is_start = |slot: &&String| !targets.values().any(|target| target == slot);
    let mut off = BTreeSet::new();
    for start in targets.keys().filter(is_start).chain(targets.keys()) {
        let mut next = Some(start.as_str());
        while let Some(slot) = next.filter(|slot| !off.contains(slot)) {
            let Some(target) = targets.get(slot).filter(|target| off.insert(**target)) else {
                break;
            };
            next = targets.get(*target).copied();
        }
    }
    off
}

/// Equipment slots unlocked by passive tree modifiers or the active item set.
#[derive(Debug, Clone, Copy, Default)]
pub struct SlotUnlocks {
    /// `AdditionalRingSlot` unlocks `Ring 3`.
    pub third_ring: bool,
    /// `AdditionalWeaponSet` (or an active `weapon_set == 3`) unlocks `Weapon 1/2 Set 3`.
    pub third_weapon_set: bool,
    /// `EnableProsperosCoins` unlocks `Prospero's Coin 1/2`.
    pub prosperos_coins: bool,
}

/// Whether the passives make an equipment slot available.
#[must_use]
pub fn equipment_slot_available(slot: &str, unlocks: SlotUnlocks) -> bool {
    if slot == "Ring 3" {
        unlocks.third_ring
    } else if slot.starts_with("Prospero's Coin") {
        unlocks.prosperos_coins
    } else if weapon_slot_set(slot) == Some(3) {
        unlocks.third_weapon_set
    } else {
        true
    }
}

/// Whether the item in `slot` counts. `has_flag` tells whether the passives set a flag.
pub(in crate::calc) fn valid_slot(
    doc: &BuildDocument,
    set: &ItemSet,
    slot: &SlotAssignment,
    (data, parser): (&GameDataBundle, &ModParser),
    has_flag: impl Fn(&str) -> bool,
) -> bool {
    if slot.name == "Ring 3" {
        return has_flag("AdditionalRingSlot");
    }
    if slot.name.starts_with("Prospero's Coin") {
        return has_flag("EnableProsperosCoins");
    }
    if weapon_slot_set(&slot.name) == Some(3)
        && set.weapon_set != 3
        && !has_flag("AdditionalWeaponSet")
    {
        return false;
    }
    valid_off_hand(doc, set, slot, (data, parser), has_flag)
}

/// Returns whether the item in an off-hand slot goes with the weapon in the main hand
/// (`ItemsTabClass:IsItemValidForSlot`). Upstream unequips other items when it loads a build.
///
/// The keystones that allow more pairs, such as Giant's Blood, count as allocated. Upstream also
/// assumes that on load, but a bow with a wand always needs its flag (`CalcSetup.lua:1248`). An
/// item with an unknown base is valid.
fn valid_off_hand(
    doc: &BuildDocument,
    set: &ItemSet,
    slot: &SlotAssignment,
    (data, parser): (&GameDataBundle, &ModParser),
    has_flag: impl FnOnce(&str) -> bool,
) -> bool {
    let Some(main_slot) = main_hand_slot(&slot.name) else {
        return true;
    };
    let Some(off) = doc.items.iter().find(|raw| raw.id == slot.item_id) else {
        return true;
    };
    let main = item_in_slot(doc, Some(set), main_slot);
    off_hand_compatible(main, off, (data, parser), has_flag).unwrap_or(true)
}

fn main_hand_slot(off_slot: &str) -> Option<&'static str> {
    match off_slot {
        "Weapon 2" => Some("Weapon 1"),
        "Weapon 2 Swap" => Some("Weapon 1 Swap"),
        "Weapon 2 Set 3" => Some("Weapon 1 Set 3"),
        _ => None,
    }
}

fn item_in_slot<'a>(
    doc: &'a BuildDocument,
    set: Option<&ItemSet>,
    slot: &str,
) -> Option<&'a RawItem> {
    let id = set?.slots.iter().find(|entry| entry.name == slot)?.item_id;
    doc.items.iter().find(|raw| raw.id == id)
}

/// Whether the item fits the off hand of the destination weapon set. Returns `None` when the
/// off-hand base is unknown or the slot is not an off-hand slot.
#[must_use]
pub fn equipment_off_hand_compatible(
    doc: &BuildDocument,
    slot: &str,
    off: &RawItem,
    game: Poe2GameData<'_>,
) -> Option<bool> {
    let main = item_in_slot(doc, active_item_set(doc), main_hand_slot(slot)?);
    let set = weapon_slot_set(slot).unwrap_or(1);
    off_hand_compatible(main, off, (game.data, game.parser), |name| {
        passives_have_flag_in_set(doc, game, set, name)
    })
}

fn off_hand_compatible(
    main: Option<&RawItem>,
    off: &RawItem,
    (data, parser): (&GameDataBundle, &ModParser),
    has_flag: impl FnOnce(&str) -> bool,
) -> Option<bool> {
    let off = Item::from_raw_item(off, Some(data), parser);
    let off_base = find_base(data, &off)?;
    let Some(main) = main.map(|main| Item::from_raw_item(main, Some(data), parser)) else {
        return Some(fits_main_hand(None, off_base, off.rarity));
    };
    Some(find_base(data, &main).is_none_or(|main| {
        fits_main_hand(Some(main), off_base, off.rarity)
            || (main.item_type == "Bow"
                && off_base.item_type == "Wand"
                && has_flag("ArcaneArchery"))
    }))
}

/// Returns whether no item is in the hands of the active weapon set.
pub(in crate::calc) fn hands_empty(env: &Env, doc: &BuildDocument, data: &GameDataBundle) -> bool {
    active_item_set(doc).is_none_or(|set| {
        !set.slots.iter().any(|slot| {
            slot.item_id != 0
                && slot_in_use(&slot.name, env.weapon_set)
                && weapon_slot_set(&slot.name).is_some()
                && doc.items.iter().any(|item| item.id == slot.item_id)
                && valid_slot(doc, set, slot, (data, &env.parser), |name| {
                    env.has_flag(name)
                })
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
            main.is_none_or(|main| {
                is_one_hand_weapon(main)
                    || is_giants(&main.item_type)
                    || matches!(main.item_type.as_str(), "Wand" | "Sceptre")
            }) && (matches!(off_type, "Shield" | "Focus" | "Sceptre")
                || (is_one_hand_weapon(off)
                    && !matches!(main_type, Some("Wand" | "Sceptre"))
                    && off_type != "Spear")
                || is_giants(off_type))
        }
    }
}

/// Martial weapons for one hand (the `one_hand_weapon` tag).
fn is_one_hand_weapon(base: &BaseItemDef) -> bool {
    base.tags.iter().any(|tag| tag == "one_hand_weapon")
}

/// Weapons that Giant's Blood allows in one hand.
fn is_giants(item_type: &str) -> bool {
    ["Axe", "Mace", "Sword"]
        .iter()
        .any(|kind| item_type.ends_with(kind))
}
