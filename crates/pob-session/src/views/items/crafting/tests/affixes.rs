use pob_build::{AffixGroupOption, AffixType, ItemAffixSlot};

use super::fixtures::{armor, bench_life, fire, life, strength};
use crate::views::items::crafting::affixes::{
    group_label, has_roll, later_roll_positions, middle_tier_id, offered_groups, roll_patch,
    roll_position, selected_groups, slot_groups, slot_number, slot_patch, slot_position,
    tier_at_roll,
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
    let patch = roll_patch(0, &current, 2, 100.0);
    assert_eq!(patch.affix_id.as_deref(), Some("Life9"));
    assert_eq!(patch.ranges, [0.5, 0.25, 0.1]);
}

#[test]
fn the_roll_slider_fills_the_rolls_of_a_tier_as_upstream() {
    let mut two = slot(AffixType::Prefix, Some("Fire2"), 0.2);
    two.ranges.push(0.7);
    // The first slider sets the tier and the first roll, and keeps the other rolls.
    let patch = slot_patch(0, Some(&fire()), 900.0, &two.ranges);
    assert_eq!(patch.affix_id.as_deref(), Some("Fire2"));
    assert!((patch.ranges[0] - 0.8).abs() < 1e-9);
    assert_eq!(patch.ranges[1..], [0.7]);
    // A tier with one roll has one roll.
    let patch = slot_patch(0, Some(&fire()), 250.0, &two.ranges);
    assert_eq!(patch.affix_id.as_deref(), Some("Fire1"));
    assert_eq!(patch.ranges, [0.5]);
    // A tier with more rolls fills them from the single roll of the slot.
    let one = slot(AffixType::Prefix, Some("Fire1"), 0.2);
    let patch = slot_patch(0, Some(&fire()), 950.0, &one.ranges);
    assert_eq!(patch.affix_id.as_deref(), Some("Fire2"));
    assert_eq!(patch.ranges[1..], [0.2]);
    // A new affix has one roll for all of its values.
    assert_eq!(slot_patch(0, Some(&fire()), 950.0, &[]).ranges.len(), 1);
}

#[test]
fn keeps_a_group_to_one_slot_and_numbers_the_slots_of_each_type() {
    let slots = [
        slot(AffixType::Prefix, Some("Life8"), 0.5),
        slot(AffixType::Prefix, None, 0.5),
        slot(AffixType::Suffix, Some("Strength2"), 0.5),
    ];
    let groups = [life(), strength(), armor()];
    let selected = selected_groups(&slots, &groups);
    assert_eq!(selected, [Some(&groups[0]), None, Some(&groups[1])]);
    assert_eq!(offered_groups(&groups, &selected, 1), [&groups[2]]);
    assert_eq!(
        offered_groups(&groups, &selected, 0),
        [&groups[0], &groups[2]]
    );
    assert_eq!(
        (0..3).map(|at| slot_number(&slots, at)).collect::<Vec<_>>(),
        [1, 2, 1]
    );
}

#[test]
fn hides_the_family_of_another_slot_but_keeps_the_selected_affix() {
    let slots = [
        slot(AffixType::Prefix, Some("Life8"), 0.5),
        slot(AffixType::Prefix, None, 0.5),
        slot(AffixType::Prefix, Some("Armour1"), 0.5),
    ];
    let mut armor = armor();
    armor.families.extend(life().families);
    let groups = [life(), armor];
    let empty = selected_groups(&slots[..2], &groups);
    assert_eq!(
        offered_groups(&groups, &empty, 1),
        Vec::<&AffixGroupOption>::new()
    );
    let both = selected_groups(&slots, &groups);
    assert_eq!(offered_groups(&groups, &both, 2), [&groups[1]]);
}

#[test]
fn sorts_a_group_by_its_middle_tier() {
    assert_eq!(middle_tier_id(&life()), Some("Life9"));
    assert_eq!(middle_tier_id(&armor()), Some("Armour1"));
}
