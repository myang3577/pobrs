//! The item list of the Gear tab (upstream `ItemListControl`), and the Ctrl+click equip target of
//! the item lists.

use std::collections::BTreeSet;

use pob_build::{ItemChange, ItemComparison};
use pob_core::Game;

use super::BuildItemView;
use crate::views::jewel_views::TreeJewelSocketView;
use crate::views::set_views::SetViews;

/// The loadout filter choice of the items that the active item set and tree spec do not use.
pub const NOT_EQUIPPED: &str = "Not equipped";
/// The loadout filter choice that shows every item.
pub const ANY_LOADOUT: &str = "Any loadout";
/// The loadout filter choice of the active item set and tree spec.
pub const CURRENT_LOADOUT: &str = "Current loadout";
/// The loadout filter choice of the items that nothing uses.
pub const UNUSED_ITEMS: &str = "Unused items";

/// The text of an empty item list.
pub const EMPTY_POOL_TEXT: &str = "Items that you add to this build and do not wear show here.";
/// The text of an item list whose filter matches no item.
pub const NO_FILTER_MATCH_TEXT: &str = "No items match this filter.";
/// The text of an empty shared item list.
pub const EMPTY_SHARED_TEXT: &str = "All your builds of this game share these items. Drag an item \
here to add it.";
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

/// The use of an item that upstream `ItemListControl` shows: none while the active item set or
/// tree spec uses the item, `Used in '<name>'` while only another one does, else `Unused`.
#[must_use]
pub fn usage_text(
    item: &BuildItemView,
    sets: &SetViews,
    socketed: &BTreeSet<u32>,
) -> Option<String> {
    if item.equipped_slot.is_some()
        || socketed.contains(&item.id)
        || item.used_in_sets.contains(&sets.active_item_set)
        || item.used_in_specs.contains(&sets.active_spec)
    {
        return None;
    }
    let other_spec = item
        .used_in_specs
        .iter()
        .find(|&&id| id != sets.active_spec)
        .map(|&id| spec_title(sets, id));
    let other_set = || {
        item.used_in_sets
            .iter()
            .find(|&&id| id != sets.active_item_set)
            .map(|&id| item_set_title(sets, id))
    };
    Some(match other_spec.or_else(other_set) {
        Some(name) => format!("Used in '{name}'"),
        None => "Unused".to_owned(),
    })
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

/// The loadout filter choices: [`NOT_EQUIPPED`], [`ANY_LOADOUT`], [`CURRENT_LOADOUT`],
/// [`UNUSED_ITEMS`], then the loadouts and the item sets by name.
#[must_use]
pub fn loadout_options(sets: &SetViews) -> Vec<String> {
    let mut options: Vec<String> = Vec::new();
    let names = [NOT_EQUIPPED, ANY_LOADOUT, CURRENT_LOADOUT, UNUSED_ITEMS]
        .into_iter()
        .chain(sets.loadouts.iter().map(|loadout| loadout.name.as_str()))
        .chain(sets.item_sets.iter().map(|set| set.title.as_str()));
    for name in names {
        if !options.iter().any(|known| known == name) {
            options.push(name.to_owned());
        }
    }
    options
}

/// `choice`, or [`NOT_EQUIPPED`] when the build has no loadout or set of that name.
#[must_use]
pub fn shown_loadout(sets: &SetViews, choice: &str) -> String {
    if loadout_options(sets).iter().any(|option| option == choice) {
        choice.to_owned()
    } else {
        NOT_EQUIPPED.to_owned()
    }
}

/// The only ID of `ids`, as upstream takes it for a name that no set has.
fn only_id(mut ids: impl ExactSizeIterator<Item = u32>) -> Option<u32> {
    if ids.len() == 1 { ids.next() } else { None }
}

/// The item set and the tree spec of the loadout `choice`.
fn loadout_sets(sets: &SetViews, choice: &str) -> (Option<u32>, Option<u32>) {
    if choice == CURRENT_LOADOUT {
        return (Some(sets.active_item_set), Some(sets.active_spec));
    }
    let loadout = sets.loadouts.iter().find(|loadout| loadout.name == choice);
    let item_set = sets
        .item_sets
        .iter()
        .find(|set| set.title == choice)
        .map(|set| set.id)
        .or_else(|| only_id(sets.item_sets.iter().map(|set| set.id)))
        .or_else(|| loadout.map(|loadout| loadout.item_set));
    let spec = sets
        .tree_specs
        .iter()
        .find(|spec| spec.title == choice)
        .map(|spec| spec.id)
        .or_else(|| only_id(sets.tree_specs.iter().map(|spec| spec.id)))
        .or_else(|| loadout.map(|loadout| loadout.tree_spec));
    (item_set, spec)
}

/// Whether the loadout filter `choice` shows the item (upstream `ItemListControl:UpdateList`).
#[must_use]
pub fn in_loadout(
    item: &BuildItemView,
    sets: &SetViews,
    choice: &str,
    socketed: &BTreeSet<u32>,
) -> bool {
    match choice {
        ANY_LOADOUT => true,
        NOT_EQUIPPED => usage_text(item, sets, socketed).is_some(),
        UNUSED_ITEMS => !is_item_in_use(item, socketed),
        _ => {
            let (item_set, spec) = loadout_sets(sets, choice);
            item_set.is_some_and(|set| item.used_in_sets.contains(&set))
                || spec.is_some_and(|spec| {
                    item.used_in_specs.contains(&spec)
                        || (spec == sets.active_spec && socketed.contains(&item.id))
                })
        }
    }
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
