//! Items and jewels that a build equips.

use std::collections::{BTreeMap, HashMap};

use pob_core::build_xml::{BuildDocument, RawItem, SlotAssignment, TreeSpec};
use pob_data_gen::game_data::GameDataBundle;

use super::replaced_jewel::ReplacedJewel;
use super::weapon_slots::{without_invalid_off_hand, without_misplaced};
use super::{SlotItem, item_bases, process_parsed};
use crate::calc::buffs::gems::{slot_in_active_set, use_second_weapon_set};
use crate::item::{ItemBases, ParsedItem};
use crate::mod_parser::ModParser;

/// Slot assignments of the active item set.
pub(in crate::calc) fn active_slots(doc: &BuildDocument) -> &[SlotAssignment] {
    let set = doc
        .item_sets
        .iter()
        .find(|set| set.id == doc.active_item_set)
        .or_else(|| doc.item_sets.first());
    set.map_or(&[][..], |set| set.slots.as_slice())
}

/// Items that count towards the calculation, parsed once: the active item set, plus jewels in
/// allocated tree sockets. Weapons of the inactive weapon set are skipped, and the swap weapons
/// take the main slot names when the second set is active (`CalcSetup.lua:854-859`). An off-hand
/// item that the main hand does not allow is skipped. Returns the slot name, raw item id, and
/// parsed item of each item, and the limit key of each jewel that is over its limit.
pub(in crate::calc) fn equipped_parsed(
    doc: &BuildDocument,
    spec: &TreeSpec,
    options: &ItemBases,
    parser: &ModParser,
    (ignore_jewel_limits, replaced): (bool, Option<ReplacedJewel<'_>>),
) -> (Vec<(String, u32, ParsedItem)>, Vec<String>) {
    let worn = parse_worn(worn_slots(doc), options, parser);
    let (jewels, over_limit) =
        tree_jewels(doc, spec, options, parser, (ignore_jewel_limits, replaced));
    let jewels = jewels
        .into_iter()
        .map(|(socket, id, parsed)| (format!("Jewel {socket}"), id, parsed));
    (worn.into_iter().chain(jewels).collect(), over_limit)
}

/// Items of the weapon set that is not in use, parsed once, with the slot names of the active set,
/// such as `Weapon 1`.
pub(in crate::calc) fn other_weapon_set(
    doc: &BuildDocument,
    options: &ItemBases,
    parser: &ModParser,
) -> Vec<(String, u32, ParsedItem)> {
    let use_second = use_second_weapon_set(doc);
    let slots = active_slots(doc).iter().filter(|slot| {
        counts_slot(&slot.name) && !slot_in_active_set(Some(&slot.name), use_second)
    });
    let items = slots.filter_map(|slot| {
        let item = find_item(doc, slot.item_id)?;
        Some((slot.name.replace(" Swap", ""), item))
    });
    parse_worn(items, options, parser)
}

/// Name in the item set of the slot `slot` of the active slot names: a weapon slot of the second
/// weapon set has ` Swap`, as `Weapon 1 Swap Abyssal Socket 1`.
pub(in crate::calc) fn set_slot(slot: &str, second_weapon_set: bool) -> String {
    match slot.get(.."Weapon 1".len()) {
        Some(weapon @ ("Weapon 1" | "Weapon 2")) if second_weapon_set => {
            format!("{weapon} Swap{}", &slot[weapon.len()..])
        }
        _ => slot.to_owned(),
    }
}

/// Items of the active weapon set.
pub(in crate::calc) fn wielded(
    doc: &BuildDocument,
    data: &GameDataBundle,
    parser: &ModParser,
) -> Vec<SlotItem> {
    let weapons: Vec<_> = worn_slots(doc)
        .filter(|(slot, _)| slot.starts_with("Weapon "))
        .collect();
    if weapons.is_empty() {
        return Vec::new();
    }
    let options = item_bases(data);
    parse_worn(weapons, &options, parser)
        .into_iter()
        .map(|(slot, id, parsed)| process_parsed(&slot, id, parsed, data, parser).0)
        .collect()
}

/// Parses worn items, without an off-hand item that the main hand does not allow.
fn parse_worn<'a>(
    worn: impl IntoIterator<Item = (String, &'a RawItem)>,
    options: &ItemBases,
    parser: &ModParser,
) -> Vec<(String, u32, ParsedItem)> {
    let parsed = worn
        .into_iter()
        .map(|(slot, raw)| {
            (
                slot,
                raw.id,
                ParsedItem::from_raw_item(raw, options, parser),
            )
        })
        .collect();
    without_invalid_off_hand(without_misplaced(parsed, options), options)
}

/// Slot names and items of the active item set and weapon set.
fn worn_slots(doc: &BuildDocument) -> impl Iterator<Item = (String, &RawItem)> {
    let use_second = use_second_weapon_set(doc);
    active_slots(doc)
        .iter()
        .filter(move |slot| {
            counts_slot(&slot.name) && slot_in_active_set(Some(&slot.name), use_second)
        })
        .filter_map(move |slot| {
            let name = if use_second {
                slot.name.replace(" Swap", "")
            } else {
                slot.name.clone()
            };
            Some((name, find_item(doc, slot.item_id)?))
        })
}

pub(in crate::calc) fn find_item(doc: &BuildDocument, id: u32) -> Option<&RawItem> {
    doc.items.iter().find(|item| item.id == id)
}

/// Jewels in allocated tree sockets in socket order, as `(socket, raw item id, parsed item)`,
/// with the `replaced` jewel in its socket. Jewels over their `Limited to` count are skipped
/// (`CalcSetup.lua:873-889`) unless `ignore_jewel_limits`. Also returns the limit key of each
/// skipped jewel.
fn tree_jewels(
    doc: &BuildDocument,
    spec: &TreeSpec,
    options: &ItemBases,
    parser: &ModParser,
    (ignore_jewel_limits, replaced): (bool, Option<ReplacedJewel<'_>>),
) -> (Vec<(u32, u32, ParsedItem)>, Vec<String>) {
    let mut limits: HashMap<String, u32> = HashMap::new();
    let mut over_limit = Vec::new();
    let mut sockets: BTreeMap<u32, Option<&RawItem>> = spec
        .sockets
        .iter()
        .map(|(node, id)| (*node, find_item(doc, *id)))
        .collect();
    if let Some(replaced) = replaced {
        sockets.insert(replaced.socket, Some(replaced.item));
    }
    let jewels = sockets
        .into_iter()
        .filter(|(node, _)| spec.nodes.contains(node))
        .filter_map(|(node, raw)| {
            let raw = raw?;
            Some((
                node,
                raw.id,
                ParsedItem::from_raw_item(raw, options, parser),
            ))
        })
        .filter(|(_, _, parsed)| {
            if ignore_jewel_limits {
                return true;
            }
            let over = over_jewel_limit(parsed, options, &mut limits);
            over_limit.extend(over.clone());
            over.is_none()
        })
        .collect();
    (jewels, over_limit)
}

/// Counts a jewel towards its `Limited to` key. Returns the key when the limit is already used.
fn over_jewel_limit(
    parsed: &ParsedItem,
    options: &ItemBases,
    limits: &mut HashMap<String, u32>,
) -> Option<String> {
    let limit = parsed.limit?;
    let timeless = parsed
        .base_name
        .as_deref()
        .and_then(|base| options.get(base))
        .is_some_and(|base| base.sub_type.as_deref() == Some("Timeless"));
    let key = if timeless {
        "Historic".to_owned()
    } else {
        parsed.title.clone().unwrap_or_else(|| parsed.name.clone())
    };
    let used = limits.entry(key.clone()).or_insert(0);
    if *used >= limit {
        return Some(key);
    }
    *used += 1;
    None
}

/// Flasks and tinctures in the active item set, with their slot assignments.
pub(in crate::calc) fn flasks(doc: &BuildDocument) -> Vec<(&RawItem, &SlotAssignment)> {
    active_slots(doc)
        .iter()
        .filter(|slot| slot.name.starts_with("Flask"))
        .filter_map(|slot| {
            let item = doc.items.iter().find(|item| item.id == slot.item_id)?;
            Some((item, slot))
        })
        .collect()
}

/// Item type of the flask or tincture in `slot`.
pub(in crate::calc) fn flask_type(
    doc: &BuildDocument,
    slot: &str,
    options: &ItemBases,
    parser: &ModParser,
) -> Option<String> {
    let (raw, _) = flasks(doc)
        .into_iter()
        .find(|(_, in_slot)| in_slot.name == slot)?;
    let base = ParsedItem::from_raw_item(raw, options, parser).base_name?;
    Some(options.get(&base)?.item_type.clone())
}

/// Flasks, tree jewel slots, and `PoE` 2 Set 3 slots are not `PoE` 1 worn slots.
fn counts_slot(name: &str) -> bool {
    !(name.starts_with("Flask")
        || name.starts_with("Jewel ")
        || name.starts_with("Weapon 1 Set 3")
        || name.starts_with("Weapon 2 Set 3"))
}

/// Jewels in allocated tree sockets, with the node id of the socket.
pub(in crate::calc) fn socketed_jewels(
    doc: &BuildDocument,
    spec: &TreeSpec,
    options: &ItemBases,
    parser: &ModParser,
    ignore_jewel_limits: bool,
) -> Vec<(u32, ParsedItem)> {
    tree_jewels(doc, spec, options, parser, (ignore_jewel_limits, None))
        .0
        .into_iter()
        .map(|(socket, _, parsed)| (socket, parsed))
        .collect()
}
