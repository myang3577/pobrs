//! Unit tests for the kinds and the order of the reference entries.

use pob_core::Game;

use super::bench::{drop_same_items, without_numbers};
use super::items::{Form, Placed, in_order};
use super::kinds::{SCARABS, untraded_kind};
use super::maps::is_level_of_tier;
use super::{join_names, lines};
use crate::reference::{ReferenceCategory, ReferenceEntry, ReferenceTable};

fn placed(name: &str, kind: &str, order: Option<usize>) -> Placed {
    Placed {
        entry: ReferenceEntry {
            id: format!("{name}-{order:?}"),
            name: name.to_owned(),
            kind: kind.to_owned(),
            text: Vec::new(),
            facts: Vec::new(),
            tables: Vec::new(),
            art: None,
        },
        category: ReferenceCategory::Fragments,
        order,
        form: Form {
            is_on_exchange: order.is_some(),
            ..Form::default()
        },
    }
}

#[test]
fn the_exchange_gives_the_order_and_scarabs_come_last() {
    let entries = in_order(vec![
        placed("Breach Scarab", SCARABS, None),
        placed("Maven's Writ", "Maven", Some(7)),
        placed("Farric Lure", "Lures", None),
        placed("Maven's Writ", "Lures", None),
        placed("Karui Emblem", "Legion", Some(2)),
        placed("Crescent Splinter", "Maven", Some(9)),
    ]);
    let names: Vec<_> = entries[&ReferenceCategory::Fragments]
        .iter()
        .map(|entry| entry.id.as_str())
        .collect();
    assert_eq!(
        names,
        [
            "Karui Emblem-Some(2)",
            "Maven's Writ-Some(7)",
            "Crescent Splinter-Some(9)",
            "Farric Lure-None",
            "Breach Scarab-None",
        ]
    );
}

#[test]
fn the_form_that_stacks_replaces_an_old_form_with_the_same_name() {
    let form = |id: &str, stack_size| {
        let mut item = placed("Fine Incubator", "Incubators", None);
        id.clone_into(&mut item.entry.id);
        item.form.stack_size = stack_size;
        item
    };
    let entries = in_order(vec![form("old", 0), form("current", 10), form("copy", 10)]);
    let ids = entries.values().flatten().map(|entry| entry.id.as_str());
    assert_eq!(ids.collect::<Vec<_>>(), ["current"]);
}

#[test]
fn an_item_without_trade_has_a_kind_only_when_players_can_get_it() {
    let kind = |game, id, class| untraded_kind(game, id, class).map(|(_, kind)| kind);
    let scarab = "Metadata/Items/Scarabs/ScarabBeasts4";
    assert_eq!(kind(Game::Poe1, scarab, "MapFragment"), Some(SCARABS));
    assert_eq!(kind(Game::Poe2, scarab, "MapFragment"), None);
    let lure = "Metadata/Items/Scarabs/ScarabBeasts4a";
    assert_eq!(kind(Game::Poe1, lure, "MapFragment"), Some("Lures"));
}

#[test]
fn a_description_loses_its_marks_and_the_number_that_the_game_fills_in() {
    assert_eq!(
        lines("Adds an [Incubator|incubated] item\r\nItem drops after killing {0} monsters\r\n"),
        [
            "Adds an incubated item",
            "Item drops after killing monsters"
        ]
    );
}

#[test]
fn the_ranks_of_a_modifier_share_a_name_without_numbers() {
    for (text, name) in [
        ("+(15-25) to maximum Life", "+# to maximum Life"),
        ("(1.5-2)% of Life", "#% of Life"),
        (
            "Adds 3 to 5 Damage\nSecond line",
            "Adds # to # Damage, Second line",
        ),
        ("Level (high)", "Level (high)"),
    ] {
        assert_eq!(without_numbers(text), name);
    }
}

#[test]
fn a_bench_table_names_the_items_only_when_they_differ() {
    let table = |items: [&str; 2]| ReferenceTable {
        title: "Ranks".to_owned(),
        columns: ["Modifier", "Item", "Cost"].map(str::to_owned).to_vec(),
        rows: items
            .iter()
            .map(|item| ["Speed", *item, "1x Orb"].map(str::to_owned).to_vec())
            .collect(),
    };
    let mut same = table(["Boots", "Boots"]);
    drop_same_items(&mut same);
    assert_eq!(same.columns, ["Modifier", "Cost"]);
    assert_eq!(same.rows[1], ["Speed", "1x Orb"]);
    let mut differ = table(["Boots", "Ring"]);
    drop_same_items(&mut differ);
    assert_eq!(differ.columns.len(), 3);
}

#[test]
fn a_map_has_only_an_area_level_that_fits_its_tier() {
    for (level, tier, is_known) in [
        (68, 1, true),
        (67, 1, true),
        (82, 1, false),
        (72, 16, false),
        (70, 0, true),
    ] {
        assert_eq!(is_level_of_tier(level, tier), is_known, "{level} {tier}");
    }
}

#[test]
fn names_with_a_comma_have_another_separator() {
    assert_eq!(
        join_names(&["Rama, The Kinslayer", "Kalria"]),
        "Rama, The Kinslayer; Kalria"
    );
    assert_eq!(join_names(&["Steelchaw", "Kalria"]), "Steelchaw, Kalria");
}
