//! Item set hover tooltip showing equipped items in upstream slot order.

use std::cmp::Ordering;

use gpui::{AnyElement, App, IntoElement, ParentElement, div};
use pob_core::Game;
use pob_workbench::BuildView;

use crate::widgets::tooltip_box;

const WEAPON_SUFFIXES: &[(usize, &str)] = &[(2, " Swap"), (3, " Set 3")];

fn base_slot_index(game: Game, slot: &str) -> isize {
    match (game, slot) {
        (_, "Weapon 1") => 0,
        (_, "Weapon 2") => 1,
        (_, "Weapon 1 Swap") => 2,
        (_, "Weapon 2 Swap") => 3,
        (Game::Poe2, "Weapon 1 Set 3") => 4,
        (Game::Poe2, "Weapon 2 Set 3") => 5,
        (_, "Helmet") => 6,
        (_, "Body Armour") => 7,
        (_, "Gloves") => 8,
        (_, "Boots") => 9,
        (_, "Amulet") => 10,
        (_, "Ring 1") => 11,
        (_, "Ring 2") => 12,
        (_, "Ring 3") => 13,
        (_, "Belt") => 14,
        (Game::Poe1, "Graft 1") | (Game::Poe2, "Charm 1") => 15,
        (Game::Poe1, "Graft 2") | (Game::Poe2, "Charm 2") => 16,
        (Game::Poe2, "Charm 3") => 17,
        (_, "Flask 1") => 18,
        (_, "Flask 2") => 19,
        (Game::Poe1, "Flask 3") => 20,
        (Game::Poe1, "Flask 4") => 21,
        (Game::Poe1, "Flask 5") => 22,
        (Game::Poe1, "Head") | (Game::Poe2, "Arm 1") => 23,
        (Game::Poe1, "Body") | (Game::Poe2, "Arm 2") => 24,
        (Game::Poe1, "Arm") | (Game::Poe2, "Leg 1") => 25,
        (Game::Poe1, "Leg") | (Game::Poe2, "Leg 2") => 26,
        (Game::Poe2, "Prospero's Coin 1") => 27,
        (Game::Poe2, "Prospero's Coin 2") => 28,
        _ => -1,
    }
}

fn parse_gear_socket_slot(slot: &str) -> Option<(&str, usize, bool)> {
    for (marker, abyssal) in [(" Abyssal Socket ", true), (" Jewel Socket ", false)] {
        if let Some((parent, tail)) = slot.rsplit_once(marker)
            && !parent.is_empty()
            && let Ok(index) = tail.parse::<usize>()
            && index >= 1
        {
            return Some((parent, index, abyssal));
        }
    }
    None
}

fn weapon_set_slot(slot: &str) -> (&str, usize) {
    for &(set, suffix) in WEAPON_SUFFIXES {
        if let Some(base) = slot.strip_suffix(suffix)
            && matches!(base, "Weapon 1" | "Weapon 2")
        {
            return (base, set);
        }
    }
    (slot, 1)
}

/// Upstream slot display label (`Weapon 1` for weapon swaps, `Abyssal #N` / `Jewel #N` for gear
/// sockets).
#[must_use]
pub fn slot_label(slot: &str) -> String {
    if let Some((_, index, abyssal)) = parse_gear_socket_slot(slot) {
        return if abyssal {
            format!("Abyssal #{index}")
        } else {
            format!("Jewel #{index}")
        };
    }
    weapon_set_slot(slot).0.to_owned()
}

fn slot_rank(game: Game, slot: &str) -> (isize, usize, usize) {
    let socket = parse_gear_socket_slot(slot);
    let parent = socket.map_or(slot, |(parent, _, _)| parent);
    let (base, set) = weapon_set_slot(parent);
    let socket_index = socket.map_or(0, |(_, index, _)| index);
    (base_slot_index(game, base), set, socket_index)
}

/// Compares two equipment slot names in upstream `orderedSlots` order.
#[must_use]
pub fn compare_slots(game: Game, left: &str, right: &str) -> Ordering {
    slot_rank(game, left).cmp(&slot_rank(game, right))
}

/// Formats the equipped item lines (`"<slot>: <title>"`) for `set_id` in upstream order.
#[must_use]
pub fn item_set_tooltip_lines(build: &BuildView, set_id: u32) -> Vec<String> {
    let Some(slots) = build.sets.item_set_slots.get(&set_id) else {
        return Vec::new();
    };
    let mut entries: Vec<(&str, u32)> = slots
        .iter()
        .map(|(slot, &item_id)| (slot.as_str(), item_id))
        .collect();
    entries.sort_by(|(left, _), (right, _)| compare_slots(build.game, left, right));

    entries
        .into_iter()
        .filter_map(|(slot, item_id)| {
            let item = build.all_items.iter().find(|item| item.id == item_id)?;
            let label = match build.game {
                Game::Poe1 => slot_label(slot),
                Game::Poe2 => slot.to_owned(),
            };
            Some(format!("{label}: {}", item.title))
        })
        .collect()
}

/// Renders the hover tooltip element for item set `set_id`, or `None` when the set has no items.
#[must_use]
pub fn render_item_set_tooltip(build: &BuildView, set_id: u32, cx: &App) -> Option<AnyElement> {
    let lines = item_set_tooltip_lines(build, set_id);
    if lines.is_empty() {
        return None;
    }
    Some(
        tooltip_box(cx)
            .children(lines.into_iter().map(|line| div().child(line)))
            .into_any_element(),
    )
}

#[cfg(test)]
mod tests {
    use std::cmp::Ordering;

    use pob_core::Game;

    use super::{compare_slots, slot_label};

    #[test]
    fn slot_labels_and_ordering_match_poe1_and_poe2_rules() {
        assert_eq!(slot_label("Weapon 1 Swap"), "Weapon 1");
        assert_eq!(slot_label("Weapon 2 Set 3"), "Weapon 2");
        assert_eq!(slot_label("Belt Abyssal Socket 1"), "Abyssal #1");
        assert_eq!(slot_label("Ring 1 Jewel Socket 2"), "Jewel #2");
        assert_eq!(slot_label("Belt"), "Belt");

        let mut poe1 = vec!["Belt", "Ring 1", "Weapon 1 Swap", "Belt Abyssal Socket 1"];
        poe1.sort_by(|l, r| compare_slots(Game::Poe1, l, r));
        assert_eq!(
            poe1,
            vec!["Weapon 1 Swap", "Ring 1", "Belt", "Belt Abyssal Socket 1"]
        );

        assert_eq!(
            compare_slots(Game::Poe2, "Weapon 1", "Weapon 1 Swap"),
            Ordering::Less
        );
        assert_eq!(
            compare_slots(Game::Poe2, "Ring 1", "Ring 1 Jewel Socket 1"),
            Ordering::Less
        );
    }
}
