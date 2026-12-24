//! Bench options, and the crafted modifiers that protect or exclude others.

use super::fixtures::{Small, TestResult, currency, gloves, has, with_implicits};
use crate::item::{ModKind, Rarity};
use crate::method::NotUsable;
use crate::poe1::Method;

fn bench(id: &str) -> Method {
    Method::Bench(id.to_owned())
}

#[test]
fn bench_options_add_a_crafted_modifier() -> TestResult {
    let small = Small::with_count(1)?;
    let item = gloves(Rarity::Rare, &["Life"]);
    small.assert_chance(&item, &bench("master_1"), 1.0, |result| {
        result.mods.len() == 2 && result.mods[1].is(ModKind::Crafted)
    })?;
    let crafted = gloves(Rarity::Rare, &["Life", "master_2"]);
    small.assert_chance(&crafted, &Method::RemoveCrafted, 1.0, |result| {
        result.mods.len() == 1 && has(result, "Life")
    })
}

#[test]
fn bench_options_name_the_reason() -> TestResult {
    let small = Small::with_count(4)?;
    let one = gloves(Rarity::Rare, &["master_2"]);
    let many = gloves(Rarity::Rare, &["master_2", "master_6"]);
    let three = gloves(Rarity::Rare, &["master_1", "master_2", "master_6"]);
    let magic = gloves(Rarity::Magic, &["Life"]);
    let normal = gloves(Rarity::Normal, &[]);
    let flask = crate::item::CraftItem::new(2, 100);
    for (item, id, reason) in [
        (&one, "master_1", Some(NotUsable::TooManyCrafted)),
        (&many, "master_1", None),
        (&many, "master_2", Some(NotUsable::TakenFamily)),
        (&three, "master_5", Some(NotUsable::TooManyCrafted)),
        (&magic, "master_1", Some(NotUsable::NoOpenSlot)),
        (&normal, "master_1", Some(NotUsable::Rarity)),
        (&flask, "master_1", Some(NotUsable::ItemClass)),
        (&one, "no_such_option", Some(NotUsable::Unknown)),
    ] {
        assert_eq!(small.blocked(item, &bench(id)), reason, "{id}");
    }
    assert_eq!(
        small.blocked(&magic, &Method::RemoveCrafted),
        Some(NotUsable::NothingToChange)
    );
    Ok(())
}

#[test]
fn protected_sides_do_not_change() -> TestResult {
    let small = Small::with_count(3)?;
    let item = gloves(Rarity::Rare, &["Life", "Mana", "Speed", "master_3"]);
    small.assert_chance(&item, &currency("remove_random_mod"), 0.5, |result| {
        assert!(has(result, "Life") && has(result, "Mana"));
        has(result, "Speed")
    })?;
    // One modifier is new: Phys 200 of 800.
    small.assert_chance(&item, &currency("reroll"), 0.25, |result| {
        assert!(has(result, "Life") && has(result, "Mana") && !has(result, "master_3"));
        assert_eq!(result.mods.len(), 3);
        has(result, "Phys")
    })?;
    small.assert_chance(&item, &currency("convert_to_normal"), 1.0, |result| {
        result.mods.len() == 2 && result.rarity == Rarity::Rare
    })?;
    let both = gloves(Rarity::Rare, &["Life", "master_3", "master_5"]);
    for action in ["remove_random_mod", "convert_to_normal"] {
        let reason = small.blocked(&both, &currency(action));
        assert_eq!(reason, Some(NotUsable::NothingToChange), "{action}");
    }
    Ok(())
}

#[test]
fn partial_protection_has_no_known_chances() -> TestResult {
    let small = Small::with_count(3)?;
    let annulment = currency("remove_random_mod");
    let one = gloves(Rarity::Rare, &["Life", "Speed", "master_4"]);
    small.assert_chance(&one, &annulment, 1.0, |result| has(result, "Life"))?;
    let two = gloves(Rarity::Rare, &["Life", "Mana", "master_4"]);
    assert_eq!(
        small.blocked(&two, &annulment),
        Some(NotUsable::UnknownChances)
    );
    Ok(())
}

#[test]
fn partial_protection_does_not_block_a_method_that_removes_nothing() -> TestResult {
    let small = Small::with_count(3)?;
    let two = gloves(Rarity::Rare, &["Life", "Mana", "master_4"]);
    // Phys 200, Fire 200, Cold 200, Speed 150, and Cast 50.
    let exalted = currency("add_mod_to_rare");
    small.assert_chance(&two, &exalted, 200.0 / 800.0, |result| {
        assert_eq!(result.mods.len(), 4);
        has(result, "Phys")
    })?;
    // The Eater of Worlds selects the suffixes, which are not protected.
    let annulment = currency("remove_random_mod_eldritch");
    let mods = ["Life", "Mana", "Speed", "master_4"];
    let suffixes = with_implicits(gloves(Rarity::Rare, &mods), &["EaterA6"]);
    small.assert_chance(&suffixes, &annulment, 0.5, |result| !has(result, "Speed"))?;
    let prefixes = with_implicits(gloves(Rarity::Rare, &mods), &["ExarchA6"]);
    assert_eq!(
        small.blocked(&prefixes, &annulment),
        Some(NotUsable::UnknownChances)
    );
    // The conversion changes a suffix.
    let fire = gloves(Rarity::Rare, &["Life", "Mana", "Fire2", "master_4"]);
    let convert = Method::Harvest("FireToCold".to_owned());
    small.assert_chance(&fire, &convert, 1.0, |result| has(result, "Cold2"))
}

#[test]
fn excluded_modifiers_do_not_roll() -> TestResult {
    let small = Small::with_count(1)?;
    let item = gloves(Rarity::Rare, &["Life", "master_7"]);
    // Mana 100, Fire 200, Cold 200, and Cast 50.
    let exalted = currency("add_mod_to_rare");
    small.assert_chance(&item, &exalted, 100.0 / 550.0, |result| {
        assert!(!has(result, "Phys") && !has(result, "Speed"));
        has(result, "Mana")
    })
}
