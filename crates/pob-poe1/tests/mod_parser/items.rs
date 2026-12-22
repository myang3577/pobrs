//! Equipment lines: magic rings, socket color, grants per item quality, and jewel rings.

use pob_core::Game;
use pob_core::mod_db::{Mod, ModTag, ModType, ModValue};
use pob_data_gen::game_data::GameDataBundle;
use pob_data_gen::tree::TreeNames;
use pob_poe1::mod_parser::ModParser;

use crate::support::{assert_mod, parse_complete, single};

#[test]
fn magic_ring_crit_line_needs_a_magic_ring_in_the_left_slot() {
    let m =
        single("Take no extra damage from Critical Strikes if you have a Magic Ring in Left Slot");
    assert_eq!(m.name, "ReduceCritExtraDamage");
    assert!(m.tags.contains(&ModTag::condition("MagicItemInRing 1")));
}

#[test]
fn socket_color_quality_line_sets_the_always_matches_flag() {
    let m = single("Gems Socketed always have the Quality bonus from Socket Colour");
    assert_eq!(m.name, "SocketAlwaysMatches");
    assert_eq!(m.mod_type, ModType::Flag);
}

#[test]
fn ring_slot_prefix_limits_the_line_to_that_ring() {
    let left = single("Left ring slot: +300 to maximum Energy Shield");
    assert_eq!(left.name, "EnergyShield");
    assert!(left.tags.contains(&ModTag::SlotNumber { num: 1 }));
    let right = single("Right ring slot: +250 to maximum Mana");
    assert_eq!(right.name, "Mana");
    assert!(right.tags.contains(&ModTag::SlotNumber { num: 2 }));
}

#[test]
fn attribute_grants_per_quality_scale_with_item_quality() {
    for (stat, name) in [
        ("Strength", "Str"),
        ("Dexterity", "Dex"),
        ("Intelligence", "Int"),
        ("maximum Life", "Life"),
        ("maximum Mana", "Mana"),
    ] {
        let line = format!("Grants +1 to {stat} per 2% Quality");
        let m = assert_mod(&line, name, ModType::Base, 1.0);
        assert!(m.tags.iter().any(|t| matches!(
            t,
            ModTag::Multiplier(tag) if tag.var == "QualityOn{SlotName}" && tag.div == Some(2.0)
        )));
    }
}

#[test]
fn resistance_grants_per_quality_scale_with_item_quality() {
    assert_mod(
        "Grants +2% to Fire Resistance per 4% Quality",
        "FireResist",
        ModType::Base,
        2.0,
    );
}

/// The 1-based `radiusIndex` of the `JewelData` modifier of `mods`.
fn radius_index(mods: &[Mod]) -> Option<f64> {
    let [jewel] = mods else { return None };
    let ModValue::ListEntry(entry) = &jewel.value else {
        return None;
    };
    (entry.get("key") == Some(&ModValue::from("radiusIndex")))
        .then(|| entry.get("value").and_then(ModValue::as_number))
        .flatten()
}

#[test]
fn ring_lines_take_the_index_of_their_ring() {
    for (line, index) in [
        ("Only affects Passives in Small Ring", 6.0),
        ("Only affects Passives in Very Large Ring", 9.0),
        ("Affects Passives in Massive Ring", 10.0),
    ] {
        assert_eq!(
            radius_index(&parse_complete(line).mods),
            Some(index),
            "{line}"
        );
    }
}

#[test]
fn ring_lines_come_from_the_game_data() -> Result<(), serde_json::Error> {
    let tables = serde_json::json!({"game": Game::Poe1, "upstream_commit": "t"});
    let mut data: GameDataBundle =
        serde_json::from_value(pob_fixtures::complete_game_data(tables))?;
    let mut huge = data.jewel_radii[5].clone();
    huge.size = "Huge".to_owned();
    data.jewel_radii.push(huge);
    let parser = ModParser::new(&data, &TreeNames::default());
    let line = "Only affects Passives in Huge Ring";
    assert_eq!(radius_index(&parser.parse_mod(line).mods), Some(11.0));
    assert!(!ModParser::empty().parse_mod(line).is_complete());
    Ok(())
}
