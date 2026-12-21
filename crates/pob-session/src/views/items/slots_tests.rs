use std::cmp::Ordering;

use pob_core::Game;

use super::slots::{
    GearSocket, activation_tooltip, compare_slots, equipment_rows, has_planner_note,
    is_toggleable_consumable_slot, parse_gear_socket_slot, rune_slot_label, slot_label,
    slots_for_game, tree_socket_rows, weapon_slot_set,
};
use crate::views::jewel_views::TreeJewelSocketView;

const OPTIONAL_POE1_SLOTS: &[&str] =
    &["Ring 3", "Graft 1", "Graft 2", "Head", "Body", "Arm", "Leg"];

fn owned(slots: &[&str]) -> Vec<String> {
    slots.iter().map(|slot| (*slot).to_owned()).collect()
}

fn basic_poe1_slots() -> Vec<String> {
    owned(
        &slots_for_game(Game::Poe1)
            .iter()
            .copied()
            .filter(|slot| !OPTIONAL_POE1_SLOTS.contains(slot))
            .collect::<Vec<_>>(),
    )
}

fn row_slots(game: Game, slots: &[String], weapon_set: u32) -> Vec<String> {
    equipment_rows(game, slots, weapon_set)
        .into_iter()
        .map(|row| row.slot)
        .collect()
}

#[test]
fn lists_the_poe1_slots_of_weapon_set_one_in_upstream_order() {
    assert_eq!(
        row_slots(Game::Poe1, &basic_poe1_slots(), 1),
        [
            "Weapon 1",
            "Weapon 2",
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
        ]
    );
}

#[test]
fn puts_grafts_before_the_flasks_and_wickerman_slots_last() {
    let slots = owned(
        &slots_for_game(Game::Poe1)
            .iter()
            .copied()
            .filter(|slot| *slot != "Ring 3")
            .collect::<Vec<_>>(),
    );
    let order = row_slots(Game::Poe1, &slots, 1);
    let belt = order
        .iter()
        .position(|slot| slot == "Belt")
        .unwrap_or_default();
    assert_eq!(
        order[belt..belt + 4],
        ["Belt", "Graft 1", "Graft 2", "Flask 1"]
    );
    assert_eq!(order[order.len() - 4..], ["Head", "Body", "Arm", "Leg"]);
}

#[test]
fn shows_only_the_active_weapon_set_labeled_like_the_first_set() {
    let rows = equipment_rows(Game::Poe1, &basic_poe1_slots(), 2);
    assert_eq!(rows[0].slot, "Weapon 1 Swap");
    assert_eq!(rows[1].slot, "Weapon 2 Swap");
    assert_eq!(rows[0].label, "Weapon 1");
}

#[test]
fn lists_the_gear_sockets_of_an_item_under_its_slot() {
    let mut slots = basic_poe1_slots();
    slots.extend(owned(&["Belt Abyssal Socket 1", "Belt Abyssal Socket 2"]));
    let rows = equipment_rows(Game::Poe1, &slots, 1);
    let belt = rows
        .iter()
        .position(|row| row.slot == "Belt")
        .unwrap_or_default();
    let names: Vec<&str> = rows[belt..belt + 4]
        .iter()
        .map(|row| row.slot.as_str())
        .collect();
    assert_eq!(
        names,
        [
            "Belt",
            "Belt Abyssal Socket 1",
            "Belt Abyssal Socket 2",
            "Flask 1"
        ]
    );
    assert_eq!(rows[belt + 2].label, "Abyssal #2");
}

#[test]
fn lists_poe2_charms_before_flasks_and_jewel_sockets_under_their_ring() {
    let mut slots = owned(slots_for_game(Game::Poe2));
    slots.push("Ring 1 Jewel Socket 1".to_owned());
    let rows = equipment_rows(Game::Poe2, &slots, 1);
    let order: Vec<&str> = rows.iter().map(|row| row.slot.as_str()).collect();
    let belt = order
        .iter()
        .position(|slot| *slot == "Belt")
        .unwrap_or_default();
    assert_eq!(
        order[belt..],
        [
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
        ]
    );
    let ring = order
        .iter()
        .position(|slot| *slot == "Ring 1")
        .unwrap_or_default();
    assert_eq!(order[ring + 1], "Ring 1 Jewel Socket 1");
    assert_eq!(rows[ring + 1].label, "Jewel #1");
}

#[test]
fn labels_and_orders_slots_like_upstream() {
    assert_eq!(slot_label("Weapon 1 Swap"), "Weapon 1");
    assert_eq!(slot_label("Weapon 2 Set 3"), "Weapon 2");
    assert_eq!(slot_label("Belt"), "Belt");
    assert_eq!(slot_label("Body Armour"), "Body Armour");
    assert_eq!(slot_label("Belt Abyssal Socket 1"), "Abyssal #1");
    assert_eq!(slot_label("Ring 1 Jewel Socket 2"), "Jewel #2");
    let mut poe1 = vec!["Belt", "Ring 1", "Weapon 1 Swap", "Belt Abyssal Socket 1"];
    poe1.sort_by(|left, right| compare_slots(Game::Poe1, left, right));
    assert_eq!(
        poe1,
        ["Weapon 1 Swap", "Ring 1", "Belt", "Belt Abyssal Socket 1"]
    );
    assert_eq!(
        compare_slots(Game::Poe2, "Ring 1", "Ring 1 Jewel Socket 1"),
        Ordering::Less
    );
    assert_eq!(
        compare_slots(Game::Poe2, "Weapon 1", "Weapon 1 Swap"),
        Ordering::Less
    );
    assert_eq!(
        parse_gear_socket_slot("Ring 1 Jewel Socket 2"),
        Some(GearSocket {
            parent: "Ring 1",
            index: 2,
            abyssal: false
        })
    );
    assert_eq!(parse_gear_socket_slot("Belt Abyssal Socket 0"), None);
    assert_eq!(parse_gear_socket_slot("Belt"), None);
}

#[test]
fn marks_flask_and_charm_slots_and_their_tooltips() {
    assert!(is_toggleable_consumable_slot(Game::Poe1, "Flask 5"));
    assert!(!is_toggleable_consumable_slot(Game::Poe1, "Charm 1"));
    assert!(is_toggleable_consumable_slot(Game::Poe2, "Charm 3"));
    assert!(!is_toggleable_consumable_slot(Game::Poe2, "Flask 3"));
    assert_eq!(activation_tooltip("Flask 1"), "Activate this flask.");
    assert_eq!(activation_tooltip("Charm 1"), "Activate this charm.");
    assert_eq!(weapon_slot_set("Weapon 2 Set 3"), Some(3));
    assert_eq!(weapon_slot_set("Belt"), None);
}

#[test]
fn gives_note_buttons_to_inventory_slots_and_labels_rune_slots() {
    assert!(has_planner_note("Weapon 1"));
    assert!(!has_planner_note("Arm 1"));
    assert_eq!(rune_slot_label("Body Armour Rune #2"), "Body Rune 2");
    assert_eq!(rune_slot_label("Helmet Rune #1"), "Helmet Rune 1");
    assert_eq!(rune_slot_label("Other"), "Other");
}

fn socket(node_id: u32) -> TreeJewelSocketView {
    TreeJewelSocketView {
        node_id,
        node_name: "Jewel Socket".to_owned(),
        item_id: None,
        item_title: None,
    }
}

#[test]
fn keeps_the_sockets_of_the_base_tree_and_drops_synthetic_cluster_sockets() {
    let sockets = [
        socket(2491),
        socket(26_725),
        socket(29_712),
        socket(65_536 + 7),
    ];
    let ids: Vec<u32> = tree_socket_rows(&sockets)
        .into_iter()
        .map(|socket| socket.node_id)
        .collect();
    assert_eq!(ids, [2491, 26_725, 29_712]);
}
