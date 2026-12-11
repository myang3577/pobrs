//! Equipment lines: magic rings, socket colour, and grants per item quality.

use pob_core::mod_db::{ModTag, ModType};

use crate::support::{assert_mod, single};

#[test]
fn magic_ring_crit_line_needs_a_magic_ring_in_the_left_slot() {
    let m =
        single("Take no extra damage from Critical Strikes if you have a Magic Ring in Left Slot");
    assert_eq!(m.name, "ReduceCritExtraDamage");
    assert!(m.tags.contains(&ModTag::condition("MagicItemInRing 1")));
}

#[test]
fn socket_colour_quality_line_sets_the_always_matches_flag() {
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
