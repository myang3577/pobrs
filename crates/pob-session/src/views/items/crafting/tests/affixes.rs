use pob_build::{AffixType, ItemAffixSlot};

use super::fixtures::{armor, bench_life, life, strength};
use crate::views::items::crafting::affixes::{
    group_label, has_roll, later_roll_positions, middle_tier_id, roll_patch, roll_position,
    slot_groups, slot_keys, slot_number, slot_patch, slot_position, taken_keys, tier_at_roll,
};

fn slot(affix_type: AffixType, affix_id: Option<&str>, range: f64) -> ItemAffixSlot {
    ItemAffixSlot {
        affix_type,
        affix_id: affix_id.map(str::to_owned),
        ranges: vec![range],
    }
}

#[test]
fn offers_the_affix_pools_of_the_slot_type_without_bench_crafts() {
    let groups = [life(), bench_life(), armor(), strength()];
    assert_eq!(slot_groups(&groups, AffixType::Prefix), [life(), armor()]);
}

#[test]
fn labels_a_group_with_tiers_with_hashes_and_a_single_tier_with_its_lines() {
    assert_eq!(group_label(&life()), "+# to maximum Life");
    assert_eq!(group_label(&armor()), "+(130-160) to Armour");
    assert!(has_roll(&life()));
    assert!(has_roll(&armor()));
}

#[test]
fn maps_the_roll_slider_to_the_tier_from_the_lowest_level_and_its_roll() {
    assert_eq!(tier_at_roll(&life(), 0.25), ("Life8".to_owned(), 0.5));
    assert_eq!(tier_at_roll(&life(), 0.75), ("Life9".to_owned(), 0.5));
    assert_eq!(tier_at_roll(&life(), 0.0), ("Life8".to_owned(), 0.0));
    assert!((roll_position(&life(), "Life9", 0.5) - 0.75).abs() < 1e-9);
    assert!((roll_position(&life(), "Life8", 1.0) - 0.5).abs() < 1e-9);
}

#[test]
fn sets_the_affix_at_the_slider_position() {
    let current = slot(AffixType::Prefix, Some("Life9"), 0.5);
    assert!((slot_position(&current, Some(&life())) - 750.0).abs() < 1e-9);
    assert!((slot_position(&current, None) - 500.0).abs() < 1e-9);
    let patch = slot_patch(1, Some(&life()), 250.0, &[]);
    assert_eq!(patch.slot, 1);
    assert_eq!(patch.affix_id.as_deref(), Some("Life8"));
    assert_eq!(patch.ranges, [0.5]);
    assert_eq!(slot_patch(0, None, 900.0, &[]).affix_id, None);
}

#[test]
fn a_value_that_rolls_separately_has_its_own_slider() {
    let mut current = slot(AffixType::Prefix, Some("Life9"), 0.5);
    current.ranges.extend([0.25, 1.0]);
    assert_eq!(later_roll_positions(&current), [250.0, 1000.0]);
    assert_eq!(
        later_roll_positions(&slot(AffixType::Prefix, None, 0.5)),
        Vec::<f64>::new()
    );
    // The first slider sets the tier and the first roll, and keeps the other rolls.
    let patch = slot_patch(0, Some(&life()), 250.0, &current.ranges[1..]);
    assert_eq!(patch.ranges, [0.5, 0.25, 1.0]);
    let patch = roll_patch(0, &current, 2, 100.0);
    assert_eq!(patch.affix_id.as_deref(), Some("Life9"));
    assert_eq!(patch.ranges, [0.5, 0.25, 0.1]);
}

#[test]
fn keeps_a_group_to_one_slot_and_numbers_the_slots_of_each_type() {
    let slots = [
        slot(AffixType::Prefix, Some("Life8"), 0.5),
        slot(AffixType::Prefix, None, 0.5),
        slot(AffixType::Suffix, Some("Strength2"), 0.5),
    ];
    let keys = slot_keys(&slots, &[life(), strength()]);
    assert!(keys[1].is_none());
    let taken = taken_keys(&keys, 1);
    assert_eq!(taken.len(), 2);
    assert!(!taken_keys(&keys, 0).contains(keys[0].as_deref().unwrap_or_default()));
    assert_eq!(
        (0..3).map(|at| slot_number(&slots, at)).collect::<Vec<_>>(),
        [1, 2, 1]
    );
}

#[test]
fn sorts_a_group_by_its_middle_tier() {
    assert_eq!(middle_tier_id(&life()), Some("Life9"));
    assert_eq!(middle_tier_id(&armor()), Some("Armour1"));
}
