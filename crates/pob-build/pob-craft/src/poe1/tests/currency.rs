//! Chances of the currency items.

use super::fixtures::{Small, TestResult, currency, fractured, gloves, has};
use crate::item::{CraftItem, ItemMod, Rarity};
use crate::method::Rules;
use crate::poe1::Method;
use crate::pool::Slot;

#[test]
fn new_items_roll_by_weight() -> TestResult {
    let small = Small::with_count(1)?;
    let normal = gloves(Rarity::Normal, &[]);
    let magic = gloves(Rarity::Magic, &["Life"]);
    let rare = gloves(Rarity::Rare, &["Life", "Speed"]);
    for (item, action, rarity) in [
        (&normal, "transmute_to_magic", Rarity::Magic),
        (&magic, "reroll_magic", Rarity::Magic),
        (&normal, "transmute_to_rare", Rarity::Rare),
        (&normal, "transmute_to_rare_with_sockets", Rarity::Rare),
        (&rare, "reroll", Rarity::Rare),
    ] {
        small.assert_chance(item, &currency(action), 0.2, |result| {
            result.rarity == rarity && has(result, "Phys")
        })?;
    }
    Ok(())
}

#[test]
fn added_modifiers_roll_by_weight() -> TestResult {
    let small = Small::with_count(1)?;
    let magic = gloves(Rarity::Magic, &["Life"]);
    let speed = |item: &CraftItem| has(item, "Speed");
    small.assert_chance(&magic, &currency("add_mod_to_magic"), 0.25, speed)?;
    let chance = 200.0 / 900.0;
    let phys = |item: &CraftItem| item.rarity == Rarity::Rare && has(item, "Phys");
    small.assert_chance(&magic, &currency("upgrade_magic_to_rare"), chance, phys)?;
    let rare = gloves(Rarity::Rare, &["Life"]);
    small.assert_chance(&rare, &currency("add_mod_to_rare"), chance, phys)
}

#[test]
fn fractured_modifiers_stay_and_count() -> TestResult {
    let small = Small::with_count(2)?;
    let item = fractured(gloves(Rarity::Rare, &["Life", "Speed", "Cast"]), "Life");
    small.assert_chance(&item, &currency("reroll"), 200.0 / 900.0, |result| {
        assert!(has(result, "Life") && result.mods.len() == 2);
        has(result, "Phys")
    })?;
    small.assert_chance(&item, &currency("remove_random_mod"), 0.5, |result| {
        assert!(has(result, "Life"));
        has(result, "Speed")
    })?;
    small.assert_chance(&item, &currency("convert_to_normal"), 1.0, |result| {
        result.rarity == Rarity::Magic && result.mods.len() == 1
    })
}

#[test]
fn scouring_makes_a_normal_item() -> TestResult {
    let small = Small::with_count(1)?;
    let item = gloves(Rarity::Rare, &["Life", "Speed"]);
    small.assert_chance(&item, &currency("convert_to_normal"), 1.0, |result| {
        result.rarity == Rarity::Normal && result.mods.is_empty()
    })
}

#[test]
fn fracturing_picks_one_of_the_modifiers() -> TestResult {
    let small = Small::with_count(1)?;
    let item = gloves(Rarity::Rare, &["Life", "Mana", "Speed", "Cast"]);
    small.assert_chance(&item, &currency("fracture_random_mod"), 0.25, |result| {
        let count = result.mods.iter().filter(|own| own.is_fractured());
        assert_eq!(count.count(), 1);
        result.mods[0].is_fractured()
    })
}

#[test]
fn corruption_rolls_an_implicit_by_weight() -> TestResult {
    let small = Small::with_count(1)?;
    let item = gloves(Rarity::Rare, &["Life"]);
    small.assert_chance(&item, &currency("corrupt_item"), 0.75, |result| {
        assert!(result.corrupted && has(result, "Life") && result.implicits.len() == 1);
        has(result, "VaalB")
    })
}

#[test]
fn full_abyss_jewels_get_one_more_modifier() -> TestResult {
    let small = Small::with_count(4)?;
    let mut jewel = CraftItem::new(1, 100);
    let mut sampler = crate::sampler::Sampler::new(&small.crafting, 3);
    let alchemy = currency("transmute_to_rare");
    let steps = alchemy
        .steps(&small.crafting, &jewel, &small.assumptions)
        .map_err(|reason| reason.to_string())?;
    sampler.apply(&mut jewel, &steps, &|_, _| 0);
    assert_eq!(jewel.mods.len(), 4);
    let corrupt = currency("add_mod_and_corrupt_rare_abyss_jewel");
    small.assert_chance(&jewel, &corrupt, 0.5, |result| {
        assert!(result.corrupted && result.mods.len() == 5);
        result.count(Slot::Prefix) == 3
    })
}

#[test]
fn veiled_orbs_add_a_veiled_modifier() -> TestResult {
    let small = Small::with_count(3)?;
    let item = gloves(Rarity::Rare, &["Life", "Speed"]);
    let veiled = |result: &CraftItem| {
        let hidden = |own: &&ItemMod| matches!(own, ItemMod::Unrevealed { .. });
        assert_eq!(result.mods.iter().filter(hidden).count(), 1);
        result
            .mods
            .contains(&ItemMod::Unrevealed { slot: Slot::Prefix })
    };
    small.assert_chance(&item, &currency("reroll_rare_veiled"), 0.5, |result| {
        assert_eq!(result.mods.len(), 3);
        veiled(result)
    })?;
    small.assert_chance(&item, &currency("replace_rare_mod_veiled"), 0.5, |result| {
        assert_eq!(result.mods.len(), 2);
        veiled(result)
    })
}

#[test]
fn unveiling_shows_modifiers_by_weight() -> TestResult {
    let small = Small::with_count(1)?;
    let mut item = gloves(Rarity::Rare, &["Life"]);
    item.mods.push(ItemMod::Unrevealed { slot: Slot::Prefix });
    small.assert_chance(&item, &Method::Unveil, 0.75, |result| {
        assert!(!has(result, "Veil3"));
        has(result, "Veil2")
    })
}
