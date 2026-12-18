//! The Gear section of the Preview tab: the equipped items of the active item set, then the jewels
//! in the passive tree.

use std::cmp::Ordering;

use crate::BuildView;
use crate::views::items::BuildItemView;
use crate::views::items::slots::{
    compare_slots, is_toggleable_consumable_slot, parse_gear_socket_slot, weapon_slot_set,
};

/// A row of the Gear section.
#[derive(Debug, Clone, PartialEq)]
pub struct PreviewGearEntry<'a> {
    /// Unique key of the row: `slot:<slot>` or `jewel:<node ID>`.
    pub key: String,
    /// Slot name, such as `Weapon 1 Swap`, or `Jewel <n>` for the n-th tree jewel.
    pub slot: String,
    /// The item, whose name, text, and base the row shows.
    pub item: &'a BuildItemView,
    /// Whether the item is a jewel in the passive tree, whose card shows no base lines.
    pub tree_jewel: bool,
    /// Whether the slot is a flask or charm that is not active.
    pub inactive: bool,
}

/// The slot of the item that has `slot`, for a gear socket, else `slot`.
fn parent_slot(slot: &str) -> &str {
    parse_gear_socket_slot(slot).map_or(slot, |socket| socket.parent)
}

/// Weapons by weapon set (weapons, offhands, swap, then set III), then the other slots in the
/// order of the Items tab, each followed by the gear sockets of its item.
fn compare_gear_slots(build: &BuildView, left: &str, right: &str) -> Ordering {
    let set = |slot| weapon_slot_set(parent_slot(slot)).unwrap_or(u32::MAX);
    set(left)
        .cmp(&set(right))
        .then_with(|| compare_slots(build.game, left, right))
}

fn pool_item(build: &BuildView, id: u32) -> Option<&BuildItemView> {
    build.all_items.iter().find(|item| item.id == id)
}

/// The equipped items in the available slots of the build. A gear socket shows only while the
/// slot of its parent item is filled.
fn equipped(build: &BuildView) -> Vec<PreviewGearEntry<'_>> {
    let available: Vec<_> = build
        .items
        .iter()
        .filter(|item| build.equipment_slots.contains(&item.slot))
        .collect();
    let mut shown: Vec<_> = available
        .iter()
        .filter(|item| {
            let parent = parent_slot(&item.slot);
            parent == item.slot || available.iter().any(|other| other.slot == parent)
        })
        .collect();
    shown.sort_by(|left, right| compare_gear_slots(build, &left.slot, &right.slot));
    shown
        .into_iter()
        .filter_map(|item| {
            Some(PreviewGearEntry {
                key: format!("slot:{}", item.slot),
                slot: item.slot.clone(),
                item: pool_item(build, item.id)?,
                tree_jewel: false,
                inactive: is_toggleable_consumable_slot(build.game, &item.slot) && !item.active,
            })
        })
        .collect()
}

/// The jewels in the allocated sockets of the active tree spec, as `Jewel 1`, `Jewel 2`, ...
fn tree_jewels(build: &BuildView) -> impl Iterator<Item = PreviewGearEntry<'_>> {
    build
        .jewel_sockets
        .iter()
        .filter_map(|socket| Some((socket.node_id, pool_item(build, socket.item_id?)?)))
        .enumerate()
        .map(|(index, (node_id, item))| PreviewGearEntry {
            key: format!("jewel:{node_id}"),
            slot: format!("Jewel {}", index + 1),
            item,
            tree_jewel: true,
            inactive: false,
        })
}

/// The Gear rows of `build`: its equipped items in slot order, then its tree jewels.
#[must_use]
pub fn preview_gear(build: &BuildView) -> Vec<PreviewGearEntry<'_>> {
    let mut entries = equipped(build);
    entries.extend(tree_jewels(build));
    entries
}
