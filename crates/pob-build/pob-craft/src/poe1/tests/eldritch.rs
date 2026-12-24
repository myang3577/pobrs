//! Eldritch implicit modifiers and the currency that follows the dominant one.

use super::fixtures::{Small, TestResult, currency, gloves, has, influenced, with_implicits};
use crate::item::{CraftItem, Influence, Rarity};
use crate::method::NotUsable;
use crate::pool::Slot;

const EXARCH: &[&str] = &["ExarchA5", "EaterA6"];
const EATER: &[&str] = &["ExarchA6", "EaterA5"];

#[test]
fn embers_and_ichors_set_the_implicit_of_their_tier() -> TestResult {
    let small = Small::with_count(1)?;
    let item = with_implicits(gloves(Rarity::Normal, &[]), &["VaalA", "EaterA5"]);
    let ember = currency("add_cleansing_fire_implicit_1");
    small.assert_chance(&item, &ember, 0.75, |result| {
        assert!(has(result, "EaterA5") && !has(result, "VaalA"));
        assert_eq!(result.implicits.len(), 2);
        has(result, "ExarchB6")
    })?;
    let ichor = currency("add_great_tangle_implicit_1");
    small.assert_chance(&item, &ichor, 1.0, |result| {
        result.implicits.len() == 1 && has(result, "EaterA6")
    })?;
    let stronger = currency("add_cleansing_fire_implicit_2");
    small.assert_chance(&item, &stronger, 1.0, |result| has(result, "ExarchA5"))
}

#[test]
fn eldritch_currency_changes_only_the_dominant_side() -> TestResult {
    let small = Small::with_count(4)?;
    let rare =
        |implicits| with_implicits(gloves(Rarity::Rare, &["Life", "Fire1", "Speed"]), implicits);
    let exalted = currency("add_mod_to_rare_eldritch");
    let phys = |item: &CraftItem| has(item, "Phys");
    small.assert_chance(&rare(EXARCH), &exalted, 200.0 / 300.0, phys)?;
    small.assert_chance(&rare(EATER), &exalted, 0.8, |item| {
        has(item, "Cold1") || has(item, "Cold2")
    })?;
    let annulment = currency("remove_random_mod_eldritch");
    small.assert_chance(&rare(EXARCH), &annulment, 1.0, |item| !has(item, "Life"))?;
    small.assert_chance(&rare(EATER), &annulment, 0.5, |item| {
        assert!(has(item, "Life"));
        has(item, "Speed")
    })?;
    // Two of three prefixes: Life is missing with the chance to pick Mana and Phys.
    let without_life = 0.25_f64.mul_add(200.0 / 300.0, 0.5 * 0.5);
    let chaos = currency("reroll_rare_eldritch");
    small.assert_chance(&rare(EXARCH), &chaos, without_life, |item| {
        assert!(has(item, "Fire1") && has(item, "Speed"));
        assert_eq!(item.count(Slot::Prefix), 2);
        !has(item, "Life")
    })
}

#[test]
fn eldritch_currency_names_the_reason() -> TestResult {
    let small = Small::with_count(4)?;
    let item = gloves(Rarity::Rare, &["Life"]);
    let equal = with_implicits(item.clone(), &["ExarchA6", "EaterA6"]);
    for action in [
        "add_mod_to_rare_eldritch",
        "remove_random_mod_eldritch",
        "reroll_rare_eldritch",
    ] {
        for item in [&item, &equal] {
            let reason = small.blocked(item, &currency(action));
            assert_eq!(reason, Some(NotUsable::NoDominant), "{action}");
        }
        let flask = small.blocked(&CraftItem::new(2, 100), &currency(action));
        assert_eq!(flask, Some(NotUsable::ItemClass), "{action}");
    }
    let shaper = influenced(item, Influence::Shaper);
    let ember = currency("add_cleansing_fire_implicit_1");
    assert_eq!(small.blocked(&shaper, &ember), Some(NotUsable::Influenced));
    Ok(())
}
