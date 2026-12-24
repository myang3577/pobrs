//! Influence modifiers.

use super::fixtures::{
    Small, TestResult, currency, fractured, gloves, has, influenced, with_implicits,
};
use crate::item::{CraftItem, Influence, Rarity};
use crate::method::NotUsable;
use crate::poe1::Method;

#[test]
fn influence_orbs_add_one_influence_modifier() -> TestResult {
    let small = Small::with_count(1)?;
    let item = gloves(Rarity::Rare, &["Life"]);
    let orb = currency("add_influence_mod_to_rare");
    // Echo 100 and 300, Chain 100 and 100. No roll adds the elevated modifier.
    small.assert_chance(&item, &orb, 0.5, |result| {
        assert_eq!(result.influences, [Influence::Shaper]);
        assert!(result.mods.len() == 2 && !has(result, "EchoMaven"));
        has(result, "Echo2")
    })
}

#[test]
fn awakener_orbs_add_a_modifier_of_each_influence() -> TestResult {
    let small = Small::with_count(2)?;
    let item = influenced(gloves(Rarity::Rare, &["Life"]), Influence::Shaper);
    small.assert_chance(&item, &Method::Awakener(Influence::Elder), 0.5, |result| {
        assert_eq!(result.influences, [Influence::Shaper, Influence::Elder]);
        assert!(result.mods.len() == 2 && has(result, "Curse1"));
        has(result, "Echo2")
    })
}

#[test]
fn dominance_removes_one_modifier_and_upgrades_the_other() -> TestResult {
    let small = Small::with_count(1)?;
    let item = influenced(
        gloves(Rarity::Rare, &["Life", "Echo2", "Chain1"]),
        Influence::Shaper,
    );
    let orb = currency("upgrade_influence_mod");
    small.assert_chance(&item, &orb, 0.5, |result| {
        let elevated = has(result, "EchoMaven") && !has(result, "Chain1");
        let raised = has(result, "Chain2") && !has(result, "Echo2");
        assert!(has(result, "Life") && result.mods.len() == 2 && (elevated != raised));
        elevated
    })
}

#[test]
fn influence_methods_name_the_reason() -> TestResult {
    let small = Small::with_count(4)?;
    let item = gloves(Rarity::Rare, &["Life"]);
    let shaper = influenced(item.clone(), Influence::Shaper);
    let both = influenced(shaper.clone(), Influence::Elder);
    let eldritch = with_implicits(item.clone(), &["ExarchA6"]);
    let low = CraftItem {
        item_level: 67,
        ..item.clone()
    };
    let exalted = currency("add_influence_mod_to_rare");
    let dominance = currency("upgrade_influence_mod");
    let elder = Method::Awakener(Influence::Elder);
    for (item, method, reason) in [
        (&shaper, &exalted, NotUsable::Influenced),
        (&eldritch, &exalted, NotUsable::EldritchImplicit),
        (&low, &exalted, NotUsable::ItemLevel),
        (
            &fractured(item.clone(), "Life"),
            &exalted,
            NotUsable::Fractured,
        ),
        (
            &influenced(gloves(Rarity::Normal, &[]), Influence::Shaper),
            &elder,
            NotUsable::Rarity,
        ),
        (&CraftItem::new(1, 100), &exalted, NotUsable::ItemClass),
        (&item, &elder, NotUsable::NotInfluenced),
        (&both, &elder, NotUsable::Influenced),
        (
            &influenced(item.clone(), Influence::Elder),
            &elder,
            NotUsable::Contradiction,
        ),
        (&item, &dominance, NotUsable::NotInfluenced),
        (&shaper, &dominance, NotUsable::NothingToChange),
    ] {
        assert_eq!(small.blocked(item, method), Some(reason), "{method:?}");
    }
    Ok(())
}
