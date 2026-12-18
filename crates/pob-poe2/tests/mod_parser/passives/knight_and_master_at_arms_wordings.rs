//! Parser tests for the wordings of Knight and Master at Arms, and "Also grants N Guard" of
//! charms.

use pob_core::mod_db::{ModFlags, ModTag, ModType, ModValue, MultiplierThresholdTag};
use pob_core::mod_parser::tags::{TagFields, percent_stat};

use crate::{assert_names, parse_ok, single};

fn single_rare_or_unique_tags() -> [ModTag; 2] {
    [
        ModTag::MultiplierThreshold(MultiplierThresholdTag {
            var: "NearbyRareOrUniqueEnemies".to_owned(),
            threshold: Some(1.0),
            ..Default::default()
        }),
        ModTag::condition("AtMostOneNearbyRareOrUniqueEnemy"),
    ]
}

#[test]
fn a_single_rare_or_unique_enemy_in_your_presence_needs_exactly_one() {
    for (line, name, value) in [
        (
            "15% more Damage while a single Rare or Unique enemy is in your Presence",
            "Damage",
            15.0,
        ),
        (
            "15% less Damage taken while a single Rare or Unique enemy is in your Presence",
            "DamageTaken",
            -15.0,
        ),
    ] {
        let m = single(line);
        assert_eq!(
            (m.name.as_str(), m.mod_type, m.value),
            (name, ModType::More, ModValue::Number(value)),
            "{line}"
        );
        assert_eq!(m.tags, single_rare_or_unique_tags(), "{line}");
    }
}

#[test]
fn martial_weapons_scale_their_attribute_requirements() {
    for (line, value) in [
        (
            "Martial Weapons have 20% reduced Attribute Requirements",
            -20.0,
        ),
        (
            "Martial Weapons have 20% increased Attribute Requirements",
            20.0,
        ),
    ] {
        let m = single(line);
        assert_eq!(
            (m.name.as_str(), m.mod_type, m.value),
            (
                "GlobalWeaponAttributeRequirements",
                ModType::Inc,
                ModValue::Number(value)
            ),
            "{line}"
        );
    }
}

#[test]
fn attacks_gain_physical_damage_from_their_life_cost() {
    let line = "Attacks gain added Physical damage equal to 15% of their Life Cost";
    assert_names(line, &["PhysicalMin", "PhysicalMax"]);
    let life_cost = percent_stat("LifeCost", 15.0).floor();
    for m in parse_ok(line) {
        assert_eq!(m.mod_type, ModType::Base, "{line}");
        assert_eq!(m.value, ModValue::Number(1.0), "{line}");
        assert_eq!(m.flags, ModFlags::ATTACK, "{line}");
        assert_eq!(m.tags, std::slice::from_ref(&life_cost), "{line}");
    }
}

#[test]
fn also_grants_guard_sets_the_rate_and_the_limit() {
    let mods = parse_ok("Also grants 107 Guard");
    let found: Vec<_> = mods
        .iter()
        .map(|m| (m.name.as_str(), m.mod_type, m.value.clone()))
        .collect();
    assert_eq!(
        found,
        [
            ("GuardAbsorbRate", ModType::Base, ModValue::Number(100.0)),
            ("GuardAbsorbLimit", ModType::Max, ModValue::Number(107.0)),
        ]
    );
}
