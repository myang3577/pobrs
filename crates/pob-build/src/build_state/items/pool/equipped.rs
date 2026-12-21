//! The first slot that equips each item, in the order of the upstream slot list
//! (`ItemsTab.orderedSlots` and `ItemsTabClass:GetEquippedSlotForItem`).

use std::collections::BTreeMap;

use pob_core::Game;
use pob_core::build_xml::BuildDocument;

use super::slots::{equipment_socket, gear_socket_slots};
use crate::{GameData, active_spec};

const GEAR_SOCKETS_PER_SLOT: u32 = 6;

const POE1_BASE_SLOTS: [&str; 18] = [
    "Weapon 1",
    "Weapon 2",
    "Helmet",
    "Body Armour",
    "Gloves",
    "Boots",
    "Amulet",
    "Ring 1",
    "Ring 2",
    "Ring 3",
    "Belt",
    "Graft 1",
    "Graft 2",
    "Flask 1",
    "Flask 2",
    "Flask 3",
    "Flask 4",
    "Flask 5",
];

const POE1_WICKERMAN_SLOTS: [&str; 4] = ["Head", "Body", "Arm", "Leg"];

const POE1_ABYSSAL_PARENTS: [&str; 7] = [
    "Weapon 1",
    "Weapon 2",
    "Helmet",
    "Gloves",
    "Body Armour",
    "Boots",
    "Belt",
];

const POE2_BASE_SLOTS: [&str; 25] = [
    "Weapon 1",
    "Weapon 2",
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

const POE2_JEWEL_PARENTS: [&str; 10] = [
    "Weapon 1",
    "Weapon 2",
    "Helmet",
    "Gloves",
    "Body Armour",
    "Boots",
    "Belt",
    "Ring 1",
    "Ring 2",
    "Ring 3",
];

/// One entry of the slot list: the slot name and the label that the slot list shows for it.
pub(super) struct OrderedSlot {
    pub(super) name: String,
    label: String,
    /// Passive tree node of a tree jewel socket.
    tree_socket: Option<u32>,
}

impl OrderedSlot {
    fn gear(name: String, label: &str) -> Self {
        Self {
            name,
            label: label.to_owned(),
            tree_socket: None,
        }
    }
}

fn push_gear_sockets(slots: &mut Vec<OrderedSlot>, parent: &str, kind: &str) {
    for number in 1..=GEAR_SOCKETS_PER_SLOT {
        slots.push(OrderedSlot::gear(
            format!("{parent} {kind} Socket {number}"),
            &format!("{kind} #{number}"),
        ));
    }
}

fn poe1_gear_slots(slots: &mut Vec<OrderedSlot>) {
    for base in POE1_BASE_SLOTS {
        slots.push(OrderedSlot::gear(base.to_owned(), base));
        if base.starts_with("Weapon") {
            let swap = format!("{base} Swap");
            slots.push(OrderedSlot::gear(swap.clone(), base));
            push_gear_sockets(slots, &swap, "Abyssal");
        }
        if POE1_ABYSSAL_PARENTS.contains(&base) {
            push_gear_sockets(slots, base, "Abyssal");
        }
    }
    for slot in POE1_WICKERMAN_SLOTS {
        slots.push(OrderedSlot::gear(slot.to_owned(), slot));
    }
}

fn poe2_gear_slots(slots: &mut Vec<OrderedSlot>) {
    for base in POE2_BASE_SLOTS {
        let mut set_slots = vec![base.to_owned()];
        if base.starts_with("Weapon") {
            set_slots.extend([format!("{base} Swap"), format!("{base} Set 3")]);
        }
        for slot in &set_slots {
            slots.push(OrderedSlot::gear(slot.clone(), base));
        }
        if POE2_JEWEL_PARENTS.contains(&base) {
            for slot in &set_slots {
                push_gear_sockets(slots, slot, "Jewel");
            }
        }
    }
}

/// The active slots of the slot list in upstream order: gear slots with their weapon sets and
/// gear sockets, then the jewel sockets of the active tree by node ID. Like upstream, a gear socket
/// is active only when the item of its parent slot in the active item set has it, and a tree
/// socket only when its node is allocated.
pub(super) fn ordered_slots(doc: &BuildDocument, game_data: Option<&GameData>) -> Vec<OrderedSlot> {
    let mut slots = Vec::new();
    match doc.game {
        Game::Poe1 => poe1_gear_slots(&mut slots),
        Game::Poe2 => poe2_gear_slots(&mut slots),
    }
    let parents: Vec<String> = slots
        .iter()
        .filter(|slot| equipment_socket(doc.game, &slot.name).is_none())
        .map(|slot| slot.name.clone())
        .collect();
    let active_sockets = gear_socket_slots(doc, game_data, &parents);
    slots.retain(|slot| {
        equipment_socket(doc.game, &slot.name).is_none() || active_sockets.contains(&slot.name)
    });
    if let Some(spec) = active_spec(doc) {
        slots.extend(
            spec.sockets
                .keys()
                .filter(|node| spec.nodes.contains(node))
                .map(|&node| OrderedSlot {
                    name: format!("Jewel {node}"),
                    label: "Socket".to_owned(),
                    tree_socket: Some(node),
                }),
        );
    }
    slots
}

/// The first slot that equips an item, by index in [`ordered_slots`], and the index in
/// `doc.item_sets` of the item set that equips it there, or `None` for the active item set and
/// active tree.
pub(super) fn first_equipped(
    doc: &BuildDocument,
    slots: &[OrderedSlot],
    item_id: u32,
) -> Option<(usize, Option<usize>)> {
    let active_set = doc
        .item_sets
        .iter()
        .position(|set| set.id == doc.active_item_set);
    let spec = active_spec(doc);
    let set_holds = |set_index: usize, slot: &str| {
        doc.item_sets[set_index]
            .slots
            .iter()
            .any(|entry| entry.name == slot && entry.item_id == item_id)
    };
    slots.iter().enumerate().find_map(|(slot_index, slot)| {
        let active = match slot.tree_socket {
            Some(node) => spec.and_then(|spec| spec.sockets.get(&node)) == Some(&item_id),
            None => active_set.is_some_and(|set_index| set_holds(set_index, &slot.name)),
        };
        if active {
            return Some((slot_index, None));
        }
        (0..doc.item_sets.len())
            .filter(|&set_index| Some(set_index) != active_set)
            .find(|&set_index| set_holds(set_index, &slot.name))
            .map(|set_index| (slot_index, Some(set_index)))
    })
}

/// The first slot that equips an item, as the item list delete confirmation names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EquippedSlot {
    /// Label of the slot in the slot list, for example `Ring 1`, `Abyssal #1`, or `Socket`.
    pub label: String,
    /// ID of the item set that equips the item, or `None` for the active item set and tree.
    pub item_set: Option<u32>,
}

/// The first equipped slot of each equipped item of `doc`, by item ID.
#[must_use]
pub fn first_equipped_slots(
    doc: &BuildDocument,
    game_data: Option<&GameData>,
) -> BTreeMap<u32, EquippedSlot> {
    let slots = ordered_slots(doc, game_data);
    doc.items
        .iter()
        .filter_map(|item| {
            let (slot_index, set_index) = first_equipped(doc, &slots, item.id)?;
            let equipped = EquippedSlot {
                label: slots[slot_index].label.clone(),
                item_set: set_index.map(|index| doc.item_sets[index].id),
            };
            Some((item.id, equipped))
        })
        .collect()
}
