//! Items that cannot take a method, and the costs of the methods.

use super::fixtures::{Small, TestResult, currency, fractured, gloves, influenced, with_implicits};
use crate::item::{CraftItem, Influence, ItemMod, Rarity};
use crate::method::{Cost, NotUsable, Rules};
use crate::poe1::Method;
use crate::pool::Slot;

#[test]
fn currency_items_name_the_reason() -> TestResult {
    let small = Small::with_count(4)?;
    let normal = gloves(Rarity::Normal, &[]);
    let magic = gloves(Rarity::Magic, &["Life", "Speed"]);
    let rare = gloves(Rarity::Rare, &["Life", "Mana", "Speed", "Cast"]);
    let empty = gloves(Rarity::Rare, &[]);
    let full = gloves(
        Rarity::Rare,
        &["Life", "Mana", "Phys", "Fire1", "Speed", "Cast"],
    );
    let corrupted = CraftItem {
        corrupted: true,
        ..rare.clone()
    };
    let mut veiled = empty.clone();
    veiled.mods.push(ItemMod::Unrevealed { slot: Slot::Prefix });
    let flask = CraftItem::new(2, 100);
    for (item, action, reason) in [
        (&magic, "transmute_to_magic", NotUsable::Rarity),
        (&normal, "reroll_magic", NotUsable::Rarity),
        (&magic, "add_mod_to_magic", NotUsable::NoOpenSlot),
        (&rare, "upgrade_magic_to_rare", NotUsable::Rarity),
        (&rare, "transmute_to_rare", NotUsable::Rarity),
        (&flask, "transmute_to_rare", NotUsable::ItemClass),
        (&flask, "reroll", NotUsable::ItemClass),
        (&corrupted, "reroll", NotUsable::Corrupted),
        (&full, "add_mod_to_rare", NotUsable::NoOpenSlot),
        (&empty, "remove_random_mod", NotUsable::NothingToChange),
        (&normal, "convert_to_normal", NotUsable::Rarity),
        (&magic, "fracture_random_mod", NotUsable::Rarity),
        (&empty, "fracture_random_mod", NotUsable::NothingToChange),
        (&corrupted, "corrupt_item", NotUsable::Corrupted),
        (&flask, "corrupt_item", NotUsable::ItemClass),
        (&veiled, "reroll_rare_veiled", NotUsable::Unrevealed),
        (
            &empty,
            "replace_rare_mod_veiled",
            NotUsable::NothingToChange,
        ),
        (&flask, "reroll_rare_veiled", NotUsable::ItemClass),
        (
            &rare,
            "add_mod_and_corrupt_rare_abyss_jewel",
            NotUsable::ItemClass,
        ),
        (&rare, "no_such_action", NotUsable::Unknown),
    ] {
        assert_eq!(
            small.blocked(item, &currency(action)),
            Some(reason),
            "{action}"
        );
    }
    assert_eq!(
        small.blocked(&rare, &Method::Unveil),
        Some(NotUsable::NothingToReveal)
    );
    Ok(())
}

#[test]
fn special_items_cannot_be_fractured() -> TestResult {
    let small = Small::with_count(4)?;
    let rare = gloves(Rarity::Rare, &["Life", "Mana", "Speed", "Cast"]);
    let orb = currency("fracture_random_mod");
    assert_eq!(small.blocked(&rare, &orb), None);
    let again = fractured(rare.clone(), "Life");
    assert_eq!(small.blocked(&again, &orb), Some(NotUsable::Fractured));
    let shaper = influenced(rare, Influence::Shaper);
    assert_eq!(small.blocked(&shaper, &orb), Some(NotUsable::Influenced));
    Ok(())
}

#[test]
fn methods_cost_what_the_client_says() -> TestResult {
    let small = Small::with_count(4)?;
    let cost = |base_id: &str, count| Cost {
        base_id: base_id.to_owned(),
        count,
    };
    let rare = gloves(Rarity::Rare, &[]);
    let fossils = vec!["Scorched".to_owned(), "Jagged".to_owned()];
    let fossils =
        Method::fossils(&small.crafting, &rare, fossils).ok_or("no resonator has two sockets")?;
    for (method, costs) in [
        (currency("reroll"), vec![cost("reroll", 1)]),
        (
            Method::Harvest("ReforgeFire".to_owned()),
            vec![cost("Lifeforce", 50)],
        ),
        (Method::Bench("master_1".to_owned()), vec![cost("Chaos", 2)]),
        (Method::RemoveCrafted, vec![cost("convert_to_normal", 1)]),
        (
            fossils,
            vec![cost("Two", 1), cost("Scorched", 1), cost("Jagged", 1)],
        ),
        (
            Method::Awakener(Influence::Elder),
            vec![cost("transfer_item_influence", 1)],
        ),
        (Method::Unveil, Vec::new()),
    ] {
        assert_eq!(method.cost(&small.crafting), costs, "{method:?}");
    }
    Ok(())
}

#[test]
fn lists_leave_out_methods_of_other_classes() -> TestResult {
    let small = Small::with_count(4)?;
    let names = |item: &CraftItem| -> Vec<String> {
        small
            .crafting
            .methods(item)
            .into_iter()
            .map(|info| info.name)
            .collect()
    };
    let gloves = names(&with_implicits(
        gloves(Rarity::Rare, &["Life"]),
        &["ExarchA6"],
    ));
    let flask = names(&CraftItem::new(2, 100));
    for name in ["Scorched", "Deafening", "corrupt_item: implicit outcome"] {
        assert!(gloves.iter().any(|own| own == name), "{name}");
        assert!(!flask.iter().any(|own| own == name), "{name}");
    }
    assert!(flask.iter().any(|own| own == "transmute_to_magic"));
    Ok(())
}
