//! The slot rows of the Items view of the Compare tab, in the order of upstream
//! `CompareTab:DrawItems`, and the mark between the items of a row (`getSlotDiffLabel`).

mod details;
#[cfg(test)]
mod tests;

use std::collections::BTreeSet;

use pob_build::ComparedItemPlace;
use pob_core::Game;

use crate::BuildView;

pub use details::{ItemDetails, ModMark, item_details, mod_mark, mod_marks};

/// An item on one side of a row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemSide {
    /// Item ID in its build.
    pub id: u32,
    /// Name as the item list shows it, for example `Doom Bite — Steel Ring`.
    pub title: String,
    /// Raw item text.
    pub raw: String,
    /// Rarity in lower case, for example `rare`.
    pub rarity: String,
    /// Whether the item is in a tree socket that the build does not allocate.
    pub unallocated: bool,
}

/// A slot or a jewel socket with the item of each build.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemRow {
    /// Name of the slot, or `Socket #<n>` of a jewel socket.
    pub label: String,
    /// Where the copy of the compared item goes.
    pub place: ComparedItemPlace,
    /// The item of the active build.
    pub primary: Option<ItemSide>,
    /// The item of the compared build.
    pub compared: Option<ItemSide>,
    /// Whether the active build has no such slot, so the compared item cannot be equipped.
    pub slot_missing: bool,
}

/// How the item of the active build relates to the item of the compared build.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlotDiff {
    /// Both items have the same name.
    Match,
    /// The items have other names.
    Different,
    /// Only the compared build has an item.
    Missing,
    /// Only the active build has an item.
    Extra,
    /// Neither build has an item.
    Empty,
}

impl SlotDiff {
    /// The mark of `row`.
    #[must_use]
    pub fn of(row: &ItemRow) -> Self {
        match (&row.primary, &row.compared) {
            (None, None) => Self::Empty,
            (None, Some(_)) => Self::Missing,
            (Some(_), None) => Self::Extra,
            (Some(own), Some(other)) if own.title == other.title => Self::Match,
            (Some(_), Some(_)) => Self::Different,
        }
    }

    /// The text of the mark.
    #[must_use]
    pub const fn text(self) -> &'static str {
        match self {
            Self::Match => "(match)",
            Self::Different => "(different)",
            Self::Missing => "(missing)",
            Self::Extra => "(extra)",
            Self::Empty => "(both empty)",
        }
    }
}

/// The warning of upstream `DrawItems` after a jewel in a tree socket that the build lacks.
pub const MISSING_NODE_TEXT: &str = "  (tree missing allocated node)";

const BASE_SLOTS_POE1: [&str; 17] = [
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
    "Belt",
    "Flask 1",
    "Flask 2",
    "Flask 3",
    "Flask 4",
    "Flask 5",
];

const BASE_SLOTS_POE2: [&str; 20] = [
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
    "Belt",
    "Flask 1",
    "Flask 2",
    "Charm 1",
    "Charm 2",
    "Charm 3",
    "Charm 4",
    "Charm 5",
    "Charm 6",
];

/// Gear whose abyssal sockets upstream `AddAbyssSockets` lists, in order.
const ABYSS_PARENTS: [&str; 9] = [
    "Weapon 1",
    "Weapon 2",
    "Weapon 1 Swap",
    "Weapon 2 Swap",
    "Helmet",
    "Body Armour",
    "Gloves",
    "Boots",
    "Belt",
];
const MAX_GEAR_SOCKETS: u32 = 6;

/// The rarity of item text in lower case, from its `Rarity:` line.
fn rarity_of(raw: &str) -> String {
    raw.lines()
        .find_map(|line| line.trim().strip_prefix("Rarity:"))
        .and_then(|rest| rest.split_whitespace().next())
        .unwrap_or("normal")
        .to_lowercase()
}

fn side(id: u32, title: &str, raw: &str, unallocated: bool) -> ItemSide {
    ItemSide {
        id,
        title: title.to_owned(),
        raw: raw.to_owned(),
        rarity: rarity_of(raw),
        unallocated,
    }
}

fn slot_item(build: &BuildView, slot: &str) -> Option<ItemSide> {
    let item = build.items.iter().find(|item| item.slot == slot)?;
    Some(side(item.id, &item.title, &item.raw, false))
}

/// The jewel in the tree socket `node` of `build`, allocated or not.
fn socket_item(build: &BuildView, node: u32) -> Option<ItemSide> {
    let allocated = build.jewel_sockets.iter().find(|s| s.node_id == node);
    let socket = allocated.or_else(|| {
        build
            .unallocated_jewel_sockets
            .iter()
            .find(|s| s.node_id == node)
    })?;
    let item_id = socket.item_id?;
    let item = build.jewel_items.iter().find(|jewel| jewel.id == item_id)?;
    Some(side(item.id, &item.title, &item.raw, allocated.is_none()))
}

fn slot_row(primary: &BuildView, compared: &BuildView, slot: &str) -> ItemRow {
    ItemRow {
        label: slot.to_owned(),
        place: ComparedItemPlace::Slot(slot.to_owned()),
        primary: slot_item(primary, slot),
        compared: slot_item(compared, slot),
        slot_missing: !primary.equipment_slots.iter().any(|s| s == slot),
    }
}

fn has_slot(build: &BuildView, slot: &str) -> bool {
    build.equipment_slots.iter().any(|s| s == slot)
}

/// The gear sockets of `parents` that either build has.
fn gear_sockets(primary: &BuildView, compared: &BuildView, parents: &[&str]) -> Vec<String> {
    let kind = match primary.game {
        Game::Poe1 => "Abyssal",
        Game::Poe2 => "Jewel",
    };
    parents
        .iter()
        .flat_map(|parent| {
            (1..=MAX_GEAR_SOCKETS).map(move |number| format!("{parent} {kind} Socket {number}"))
        })
        .filter(|name| has_slot(primary, name) || has_slot(compared, name))
        .collect()
}

/// Ring 3 and the `PoE` 2 Prospero's Coins, when either build has them.
fn optional_slots(primary: &BuildView, compared: &BuildView) -> Vec<&'static str> {
    let has = |slot| has_slot(primary, slot) || has_slot(compared, slot);
    let mut extra = Vec::new();
    if has("Ring 3") {
        extra.push("Ring 3");
    }
    if primary.game == Game::Poe2 && has("Prospero's Coin 1") {
        extra.extend(["Prospero's Coin 1", "Prospero's Coin 2"]);
    }
    extra
}

/// Whether either `PoE` 2 build has a third weapon set.
fn has_weapon_set_three(primary: &BuildView, compared: &BuildView) -> bool {
    [primary, compared]
        .iter()
        .any(|build| build.sets.weapon_set_count == 3 || has_slot(build, "Weapon 1 Set 3"))
}

/// The equipment rows: base slots, Ring 3 and Prospero's Coins when either build has them, the
/// third weapon set of `PoE` 2, and gear sockets.
#[must_use]
pub fn equipment_rows(primary: &BuildView, compared: &BuildView) -> Vec<ItemRow> {
    let (mut slots, ring_three_at) = match primary.game {
        Game::Poe1 => (BASE_SLOTS_POE1.to_vec(), 9),
        Game::Poe2 => (BASE_SLOTS_POE2.to_vec(), 11),
    };
    slots.retain(|slot| {
        !matches!(*slot, "Charm 4" | "Charm 5" | "Charm 6")
            || has_slot(primary, slot)
            || has_slot(compared, slot)
    });
    let extra = optional_slots(primary, compared);
    slots.splice(ring_three_at..ring_three_at, extra);
    if primary.game == Game::Poe2 && has_weapon_set_three(primary, compared) {
        slots.splice(4..4, ["Weapon 1 Set 3", "Weapon 2 Set 3"]);
    }
    let row = |slot: &str| slot_row(primary, compared, slot);
    match primary.game {
        Game::Poe1 => {
            let sockets = gear_sockets(primary, compared, &ABYSS_PARENTS);
            slots
                .iter()
                .map(|slot| row(slot))
                .chain(sockets.iter().map(|slot| row(slot)))
                .collect()
        }
        // `PoE` 2 lists the sockets of an item under its slot.
        Game::Poe2 => slots
            .iter()
            .flat_map(|slot| {
                let mut names = vec![(*slot).to_owned()];
                names.extend(gear_sockets(primary, compared, &[slot]));
                names
            })
            .map(|name| row(&name))
            .collect(),
    }
}

/// `Socket #<n>` of an allocated socket of `build`, as upstream labels the jewel sockets.
fn socket_label(build: &BuildView, node: u32) -> Option<String> {
    let position = build.jewel_sockets.iter().position(|s| s.node_id == node)?;
    Some(format!("Socket #{}", position + 1))
}

/// The tree jewel rows of `GetJewelComparisonSlots`: sockets with a jewel in either build,
/// allocated or not, by node ID.
#[must_use]
pub fn jewel_rows(primary: &BuildView, compared: &BuildView) -> Vec<ItemRow> {
    let nodes: BTreeSet<u32> = [primary, compared]
        .iter()
        .flat_map(|build| {
            build
                .jewel_sockets
                .iter()
                .chain(&build.unallocated_jewel_sockets)
        })
        .filter(|socket| socket.item_id.is_some())
        .map(|socket| socket.node_id)
        .collect();
    nodes
        .into_iter()
        .filter_map(|node| {
            let own = socket_item(primary, node);
            let other = socket_item(compared, node);
            if own.is_none() && other.is_none() {
                return None;
            }
            let label = socket_label(primary, node)
                .or_else(|| socket_label(compared, node))
                .unwrap_or_else(|| format!("Jewel {node}"));
            Some(ItemRow {
                label,
                place: ComparedItemPlace::Socket(node),
                primary: own,
                compared: other,
                slot_missing: false,
            })
        })
        .collect()
}
