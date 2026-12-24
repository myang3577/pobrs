//! The items of the build (upstream `ItemListControl`): their use, the questions before a delete,
//! and the Ctrl+click equip target of the item lists.

use std::collections::BTreeSet;

use pob_build::{ItemChange, ItemComparison};
use pob_core::Game;

use super::BuildItemView;
use crate::views::jewel_views::TreeJewelSocketView;
use crate::views::set_views::SetViews;

/// The question of `Del All`.
pub const DELETE_ALL_MESSAGE: &str = "Are you sure you want to delete all items in this build?";

/// IDs of the items in the jewel sockets of the passive tree.
#[must_use]
pub fn socketed_ids(sockets: &[TreeJewelSocketView]) -> BTreeSet<u32> {
    sockets.iter().filter_map(|socket| socket.item_id).collect()
}

/// Whether an item set or a tree spec uses the item.
#[must_use]
pub fn is_item_in_use(item: &BuildItemView, socketed: &BTreeSet<u32>) -> bool {
    item.equipped_slot.is_some()
        || !item.used_in_sets.is_empty()
        || !item.used_in_specs.is_empty()
        || socketed.contains(&item.id)
}

/// IDs of the items that no item set and no tree jewel socket uses, like upstream `Del Unused`.
#[must_use]
pub fn unused_item_ids(items: &[BuildItemView], socketed: &BTreeSet<u32>) -> Vec<u32> {
    items
        .iter()
        .filter(|item| !is_item_in_use(item, socketed))
        .map(|item| item.id)
        .collect()
}

fn spec_title(sets: &SetViews, id: u32) -> &str {
    sets.tree_specs
        .iter()
        .find(|spec| spec.id == id)
        .map_or("Default", |spec| spec.title.as_str())
}

fn item_set_title(sets: &SetViews, id: u32) -> &str {
    sets.item_sets
        .iter()
        .find(|set| set.id == id)
        .map_or("Default", |set| set.title.as_str())
}

/// Where the build uses the item: its slot, a jewel socket, or the name of the other item set or
/// tree spec that has it.
#[must_use]
pub fn usage_text(item: &BuildItemView, sets: &SetViews, socketed: &BTreeSet<u32>) -> String {
    if let Some(slot) = &item.equipped_slot {
        return format!("in {slot}");
    }
    if socketed.contains(&item.id) {
        return "in a jewel socket".to_owned();
    }
    if item.used_in_sets.contains(&sets.active_item_set)
        || item.used_in_specs.contains(&sets.active_spec)
    {
        // Only an inactive socket of the active sets holds it.
        return "in this build".to_owned();
    }
    let other_spec = item.used_in_specs.first().map(|&id| spec_title(sets, id));
    let other_set = || {
        item.used_in_sets
            .first()
            .map(|&id| item_set_title(sets, id))
    };
    match other_spec.or_else(other_set) {
        Some(name) => format!("used in '{name}'"),
        None => "in this build, not used".to_owned(),
    }
}

fn in_set_suffix(set: Option<u32>, sets: &SetViews) -> String {
    set.map_or_else(String::new, |id| {
        format!(" in set '{}'", item_set_title(sets, id))
    })
}

/// Where the item is equipped, for the delete question (upstream `FindEquippedAbyssJewel`).
fn equipped_location(item: &BuildItemView, game: Game, sets: &SetViews) -> Option<String> {
    if let Some(equipped) = &item.first_equipped {
        return Some(format!(
            "{}{}",
            equipped.label,
            in_set_suffix(equipped.item_set, sets)
        ));
    }
    // A jewel that only an inactive gear socket of another item set holds.
    if let Some(&set) = item.used_in_sets.first()
        && item.is_jewel
        && !item.used_in_sets.contains(&sets.active_item_set)
    {
        let socket = match game {
            Game::Poe1 => "an Abyssal Socket",
            Game::Poe2 => "a Socket",
        };
        return Some(format!("{socket}{}", in_set_suffix(Some(set), sets)));
    }
    // A jewel that only the passive tree of another tree spec holds.
    let &spec = item.used_in_specs.first()?;
    (!item.used_in_specs.contains(&sets.active_spec))
        .then(|| format!("passive tree '{}'", spec_title(sets, spec)))
}

/// Upstream's question before an equipped or socketed item is deleted, or `None` when the item
/// is unused and deletes at once.
#[must_use]
pub fn delete_confirm_message(item: &BuildItemView, game: Game, sets: &SetViews) -> Option<String> {
    let location = equipped_location(item, game, sets)?;
    Some(format!(
        "{} is currently equipped in {location}.\nAre you sure you want to delete it?",
        item.name
    ))
}

/// Upstream's question before an item leaves the shared item list.
#[must_use]
pub fn shared_delete_message(name: &str) -> String {
    format!("Are you sure you want to remove '{name}' from the shared item list?")
}

/// The slot that Ctrl+click (Ctrl+Shift+click for the second slot) equips an item in, whose
/// first slot is `primary` (`ItemListControl.lua`, `ItemDBControl.lua`). Weapons go to the active
/// weapon set. `None` when no valid slot takes the item.
#[must_use]
pub fn resolve_ctrl_click_slot(
    primary: Option<&str>,
    weapon_set: u32,
    shift: bool,
    is_valid: impl Fn(&str) -> bool,
) -> Option<String> {
    let primary = primary.filter(|slot| !slot.is_empty())?;
    let mut slot = match (primary, weapon_set) {
        ("Weapon 1" | "Weapon 2", 2) => format!("{primary} Swap"),
        ("Weapon 1" | "Weapon 2", 3) => format!("{primary} Set 3"),
        _ => primary.to_owned(),
    };
    if shift {
        let alternate = slot.replacen('1', "2", 1);
        if alternate != slot && is_valid(&alternate) {
            slot = alternate;
        }
    }
    is_valid(&slot).then_some(slot)
}

/// The heading of the stat changes of one change of an item, for example
/// `Equip in Ring 2 (replacing Doom Bite)`.
#[must_use]
pub fn comparison_heading(comparison: &ItemComparison) -> String {
    let verb = match comparison.change {
        ItemChange::Equip => "Equip in",
        ItemChange::Remove => "Remove from",
        ItemChange::Activate => "Activate",
        ItemChange::Deactivate => "Deactivate",
    };
    let heading = format!("{verb} {}", comparison.slot);
    let heading = heading.trim();
    match &comparison.replaced {
        Some(replaced) => format!("{heading} (replacing {replaced})"),
        None => heading.to_owned(),
    }
}
