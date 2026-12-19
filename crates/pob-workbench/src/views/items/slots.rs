//! Equipment slots of the Items tab: their order, labels, and controls, as upstream `ItemsTab`
//! and `ItemSlotControl` show them.

use std::cmp::Ordering;

use pob_core::Game;

use crate::views::jewel_views::TreeJewelSocketView;

/// The first slot under upstream's `Wickerman:` header of `PoE` 1.
pub const WICKERMAN_FIRST_SLOT: &str = "Head";

/// Node IDs from this one up are synthetic cluster jewel sockets that have no base tree node.
const CLUSTER_NODE_ID_MIN: u32 = 65_536;

const POE1_SLOTS: &[&str] = &[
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
    "Graft 1",
    "Graft 2",
    "Flask 1",
    "Flask 2",
    "Flask 3",
    "Flask 4",
    "Flask 5",
    "Head",
    "Body",
    "Arm",
    "Leg",
];

/// The slots of the game inventory, which have a build planner note (`buildFileInventorySlotMap`).
const PLANNER_SLOTS: &[&str] = &[
    "Weapon 1",
    "Weapon 2",
    "Helmet",
    "Amulet",
    "Ring 1",
    "Ring 2",
    "Gloves",
    "Boots",
    "Belt",
    "Flask 1",
    "Flask 2",
    "Charm 1",
    "Charm 2",
    "Charm 3",
    "Weapon 1 Swap",
    "Weapon 2 Swap",
    "Trinket",
    "Ring 3",
    "Weapon 1 Set 3",
    "Weapon 2 Set 3",
    "Body Armour",
];

/// Upstream's labels of the `PoE` 2 character rune slots.
const RUNE_LABELS: &[(&str, &str)] = &[
    ("Body Armour Rune #1", "Body Rune 1"),
    ("Body Armour Rune #2", "Body Rune 2"),
    ("Boots Rune #1", "Boots Rune 1"),
    ("Gloves Rune #1", "Gloves Rune 1"),
    ("Helmet Rune #1", "Helmet Rune 1"),
];

/// Suffixes of the weapon slots of weapon sets II and III.
const WEAPON_SET_SUFFIXES: &[(u32, &str)] = &[(2, " Swap"), (3, " Set 3")];

/// All equipment slots of `game`, also those that only some builds can use, in upstream order.
#[must_use]
pub const fn slots_for_game(game: Game) -> &'static [&'static str] {
    match game {
        Game::Poe1 => POE1_SLOTS,
        Game::Poe2 => pob_app::equip_slots(Game::Poe2),
    }
}

/// A jewel or abyssal socket of an item, for example `Belt Abyssal Socket 2`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GearSocket<'a> {
    /// Slot of the item that has the socket.
    pub parent: &'a str,
    /// 1-based index of the socket.
    pub index: usize,
    /// Whether it is an abyssal socket (`PoE` 1), else a jewel socket.
    pub abyssal: bool,
}

/// The parent slot and the 1-based index of a gear socket slot name.
#[must_use]
pub fn parse_gear_socket_slot(slot: &str) -> Option<GearSocket<'_>> {
    [(" Abyssal Socket ", true), (" Jewel Socket ", false)]
        .into_iter()
        .find_map(|(marker, abyssal)| {
            let (parent, tail) = slot.rsplit_once(marker)?;
            let valid = !parent.is_empty()
                && !tail.starts_with('0')
                && tail.chars().all(|ch| ch.is_ascii_digit());
            let index = tail.parse().ok().filter(|_| valid)?;
            Some(GearSocket {
                parent,
                index,
                abyssal,
            })
        })
}

/// The slot without the weapon set suffix, and the weapon set (1 for other slots).
fn weapon_set_slot(slot: &str) -> (&str, u32) {
    WEAPON_SET_SUFFIXES
        .iter()
        .find_map(|&(set, suffix)| {
            slot.strip_suffix(suffix)
                .filter(|base| matches!(*base, "Weapon 1" | "Weapon 2"))
                .map(|base| (base, set))
        })
        .unwrap_or((slot, 1))
}

/// Label of a slot: `Weapon 1` for the first weapon of every weapon set, and
/// `Abyssal #N` or `Jewel #N` for gear sockets.
#[must_use]
pub fn slot_label(slot: &str) -> String {
    if slot == "Body Armour" {
        return "Body Armor".to_owned();
    }
    match parse_gear_socket_slot(slot) {
        Some(socket) if socket.abyssal => format!("Abyssal #{}", socket.index),
        Some(socket) => format!("Jewel #{}", socket.index),
        None => weapon_set_slot(slot).0.to_owned(),
    }
}

/// Sort key of a slot in upstream's `orderedSlots`: base slot, weapon set, then gear socket.
fn slot_rank(game: Game, slot: &str) -> (isize, u32, usize) {
    let socket = parse_gear_socket_slot(slot);
    let (base, set) = weapon_set_slot(socket.map_or(slot, |socket| socket.parent));
    let place = slots_for_game(game)
        .iter()
        .position(|known| *known == base)
        .and_then(|index| isize::try_from(index).ok())
        .unwrap_or(-1);
    (place, set, socket.map_or(0, |socket| socket.index))
}

/// Compares two equipment slots by their place in upstream's `orderedSlots`.
#[must_use]
pub fn compare_slots(game: Game, left: &str, right: &str) -> Ordering {
    slot_rank(game, left).cmp(&slot_rank(game, right))
}

/// A slot row of the `Equipped items:` list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EquipmentRow {
    /// Slot name, for example `Weapon 1 Swap`.
    pub slot: String,
    /// Label before the drop-down, without the colon, for example `Weapon 1`.
    pub label: String,
}

/// The slot rows of the active weapon set, each followed by the gear sockets of its item.
#[must_use]
pub fn equipment_rows(game: Game, slots: &[String], weapon_set: u32) -> Vec<EquipmentRow> {
    let known = slots_for_game(game);
    let mut shown: Vec<&String> = slots
        .iter()
        .filter(|slot| {
            let parent = parse_gear_socket_slot(slot).map_or(slot.as_str(), |s| s.parent);
            let (base, set) = weapon_set_slot(parent);
            known.contains(&base) && (!matches!(base, "Weapon 1" | "Weapon 2") || set == weapon_set)
        })
        .collect();
    shown.sort_by(|left, right| compare_slots(game, left, right));
    shown
        .into_iter()
        .map(|slot| EquipmentRow {
            slot: slot.clone(),
            label: slot_label(slot),
        })
        .collect()
}

/// Whether a slot has the activation check box of a flask or a charm.
#[must_use]
pub fn is_toggleable_consumable_slot(game: Game, slot: &str) -> bool {
    pob_app::is_toggleable_consumable_slot(game, slot)
}

/// Upstream's tooltip of the check box of a flask or charm slot.
#[must_use]
pub fn activation_tooltip(slot: &str) -> &'static str {
    if slot.starts_with("Charm ") {
        "Activate this charm."
    } else {
        "Activate this flask."
    }
}

/// Weapon set (`1..=3`) of a weapon slot, or `None` for other slots.
#[must_use]
pub fn weapon_slot_set(slot: &str) -> Option<u32> {
    match slot {
        "Weapon 1" | "Weapon 2" => Some(1),
        "Weapon 1 Swap" | "Weapon 2 Swap" => Some(2),
        "Weapon 1 Set 3" | "Weapon 2 Set 3" => Some(3),
        _ => None,
    }
}

/// Whether `slot` is a weapon slot of another weapon set than `weapon_set`.
#[must_use]
pub fn is_inactive_weapon_slot(slot: &str, weapon_set: u32) -> bool {
    weapon_slot_set(slot).is_some_and(|set| set != weapon_set)
}

/// Whether a `PoE` 2 slot has a build planner note button: the slots of the game inventory.
#[must_use]
pub fn has_planner_note(slot: &str) -> bool {
    PLANNER_SLOTS.contains(&slot)
}

/// Upstream's label of a `PoE` 2 character rune slot, for example `Body Rune 1`.
#[must_use]
pub fn rune_slot_label(slot: &str) -> &str {
    RUNE_LABELS
        .iter()
        .find(|(name, _)| *name == slot)
        .map_or(slot, |(_, label)| label)
}

/// The jewel sockets that get a `Socket #N:` row: upstream makes the rows only from the socket
/// nodes of the base tree, so the synthetic cluster jewel sockets have none.
#[must_use]
pub fn tree_socket_rows(sockets: &[TreeJewelSocketView]) -> Vec<&TreeJewelSocketView> {
    sockets
        .iter()
        .filter(|socket| socket.node_id < CLUSTER_NODE_ID_MIN)
        .collect()
}
