//! Equipment condition lines: magic rings and socket colour quality.

use pob_core::mod_db::{ModTag, ModType};

use crate::support::single;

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
