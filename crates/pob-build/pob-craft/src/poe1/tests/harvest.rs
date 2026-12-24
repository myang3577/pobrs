//! Harvest crafts.

use super::fixtures::{Small, TestResult, fractured, gloves, has, influenced};
use crate::item::{CraftItem, Influence, Rarity};
use crate::method::NotUsable;
use crate::poe1::Method;

fn craft(id: &str) -> Method {
    Method::Harvest(id.to_owned())
}

fn has_fire(item: &CraftItem) -> bool {
    has(item, "Fire1") || has(item, "Fire2")
}

#[test]
fn reforges_guarantee_a_modifier() -> TestResult {
    let small = Small::with_count(2)?;
    let item = gloves(Rarity::Rare, &["Life"]);
    // After a fire modifier: prefixes 400, Cold 200, Speed 150, Cast 50.
    small.assert_chance(&item, &craft("ReforgeFire"), 0.25, |result| {
        assert!(has_fire(result) && result.mods.len() == 2);
        has(result, "Phys")
    })?;
    let small = Small::with_count(1)?;
    let shaper = influenced(item, Influence::Shaper);
    small.assert_chance(&shaper, &craft("Influence"), 0.5, |result| {
        has(result, "Echo2")
    })
}

#[test]
fn affinity_changes_the_weights_of_shared_tags() -> TestResult {
    let small = Small::with_count(1)?;
    let item = gloves(Rarity::Rare, &["Fire2"]);
    small.assert_chance(&item, &craft("MoreLikely"), 2000.0 / 2800.0, has_fire)?;
    small.assert_chance(&item, &craft("LessLikely"), 20.0 / 820.0, has_fire)
}

#[test]
fn replacing_removes_one_modifier_first() -> TestResult {
    let small = Small::with_count(1)?;
    let item = gloves(Rarity::Rare, &["Life", "Speed"]);
    small.assert_chance(&item, &craft("AugmentFire"), 0.5, |result| {
        assert!(has_fire(result) && result.mods.len() == 2);
        has(result, "Life")
    })
}

#[test]
fn conversion_keeps_a_similar_tier() -> TestResult {
    let small = Small::with_count(1)?;
    let becomes = |item: &CraftItem, id| {
        small.assert_chance(item, &craft("FireToCold"), 1.0, |result| {
            result.mods.len() == 2 && has(result, id)
        })
    };
    // Fire2 has level 40, and Cold2 has level 50.
    let fire = gloves(Rarity::Rare, &["Life", "Fire2"]);
    becomes(&fire, "Cold2")?;
    let low = CraftItem {
        item_level: 45,
        ..fire.clone()
    };
    becomes(&low, "Cold1")?;
    // Hunter gives cold a third tier, so the level decides.
    becomes(&influenced(fire, Influence::Hunter), "Cold1")?;
    let cold = gloves(Rarity::Rare, &["Cold2"]);
    small.assert_chance(&cold, &craft("ColdToFire"), 1.0, |result| {
        has(result, "Fire2")
    })
}

#[test]
fn crafts_name_the_reason() -> TestResult {
    let small = Small::with_count(4)?;
    let item = gloves(Rarity::Rare, &["Life"]);
    let normal = gloves(Rarity::Normal, &[]);
    let empty = gloves(Rarity::Rare, &[]);
    let shaper = influenced(item.clone(), Influence::Shaper);
    let both = gloves(Rarity::Rare, &["Fire2", "Cold2"]);
    let locked = fractured(gloves(Rarity::Rare, &["Fire2"]), "Fire2");
    for (item, id, reason) in [
        (&normal, "ReforgeFire", NotUsable::Rarity),
        (&locked, "ReforgeFire", NotUsable::EmptyPool),
        (&empty, "MoreLikely", NotUsable::NothingToChange),
        (&item, "Influence", NotUsable::NotInfluenced),
        (&shaper, "Reroll", NotUsable::UnknownChances),
        (&shaper, "AugmentFire", NotUsable::Influenced),
        (&empty, "AugmentFire", NotUsable::NothingToChange),
        (&item, "FireToCold", NotUsable::NothingToChange),
        (&locked, "FireToCold", NotUsable::NothingToChange),
        (&both, "FireToCold", NotUsable::TakenFamily),
    ] {
        assert_eq!(small.blocked(item, &craft(id)), Some(reason), "{id}");
    }
    Ok(())
}
