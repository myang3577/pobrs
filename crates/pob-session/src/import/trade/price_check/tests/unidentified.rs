//! Tests for the items that are not identified.

use pob_core::Game;
use pob_fixtures::DesktopFixture;
use serde_json::json;

use super::known::sessions;
use super::{TestResult, check, check_text, summary};
use crate::views::items::clipboard::game_item::GameItem;

/// An unidentified item with `names` below its rarity.
fn hidden(class: &str, rarity: &str, names: &str, state: &str) -> String {
    format!(
        "Item Class: {class}\nRarity: {rarity}\n{names}\n--------\nItem Level: 87\n--------\n{state}"
    )
}

#[test]
fn the_name_of_a_unique_item_comes_from_its_base() -> TestResult {
    let folder = DesktopFixture::new("possible_uniques")?;
    let sessions = sessions(&folder);
    let possible = |game, rarity: &str, names: &str, state: &str| {
        let item = GameItem::read(&hidden("Rings", rarity, names, state), None);
        item.map(|item| sessions.possible_uniques(game, &item))
            .ok_or("not an item")
    };
    let belts = possible(Game::Poe1, "Unique", "Leather Belt", "Unidentified")?;
    assert!(belts.contains(&"Headhunter".to_owned()), "{belts:?}");
    assert!(belts.is_sorted(), "{belts:?}");
    let superior = possible(
        Game::Poe1,
        "Unique",
        "Superior Leather Belt",
        "Unidentified",
    )?;
    assert_eq!(superior, belts);
    // These items have more than one base.
    let rings = possible(Game::Poe1, "Unique", "Topaz Ring", "Unidentified")?;
    assert!(
        rings.contains(&"Precursor's Emblem".to_owned()),
        "{rings:?}"
    );
    let boots = possible(Game::Poe1, "Unique", "Two-Toned Boots", "Unidentified")?;
    assert_eq!(boots, ["Beacon of Madness"]);
    // The data has one item for each variant of this name.
    let jewels = possible(Game::Poe1, "Unique", "Cobalt Jewel", "Unidentified")?;
    let spectrums = jewels.iter().filter(|name| *name == "Grand Spectrum");
    assert_eq!(spectrums.count(), 1);
    let poe2 = possible(
        Game::Poe2,
        "Unique",
        "Sapphire Ring",
        "Unidentified (Tier 5)",
    )?;
    assert!(poe2.contains(&"Dream Fragments".to_owned()), "{poe2:?}");

    for (rarity, names, state) in [
        ("Rare", "Leather Belt", "Unidentified"),
        ("Unique", "Headhunter\nLeather Belt", "Corrupted"),
        ("Unique", "Belt of Tomorrow", "Unidentified"),
    ] {
        let none = possible(Game::Poe1, rarity, names, state)?;
        assert_eq!(none, [] as [String; 0], "{rarity} {names}");
    }
    Ok(())
}

#[test]
fn a_unique_item_with_a_chosen_name_searches_for_unidentified_items() -> TestResult {
    let text = hidden("Belts", "Unique", "Leather Belt", "Unidentified");
    let belt = GameItem::read(&text, None).ok_or("not an item")?;
    let belt = belt.with_unique_name("Headhunter".to_owned());
    let same = hidden(
        "Belts",
        "Unique",
        "Headhunter\nLeather Belt",
        "Unidentified",
    );
    assert_eq!(Some(&belt), GameItem::read(&same, None).as_ref());
    let check = check_text(Game::Poe1, &belt.text)?;
    let query = check.query();
    assert_eq!(
        (&query["name"], &query["type"]),
        (&json!("Headhunter"), &json!("Leather Belt"))
    );
    assert_eq!(
        query["filters"]["misc_filters"]["filters"]["identified"],
        json!({ "option": "false" })
    );
    Ok(())
}

#[test]
fn a_unique_item_without_a_known_name_searches_all_uniques_of_its_base() -> TestResult {
    let text = hidden("Belts", "Unique", "Belt of Tomorrow", "Unidentified");
    let query = check_text(Game::Poe1, &text)?.query();
    assert_eq!(query["name"], json!(null));
    assert_eq!(query["type"], "Belt of Tomorrow");
    assert_eq!(
        query["filters"]["type_filters"]["filters"]["rarity"],
        json!({ "option": "unique" })
    );
    Ok(())
}

#[test]
fn a_filter_needs_a_reason_to_be_on() -> TestResult {
    for (game, class, rarity, names, state, expected) in [
        (
            Game::Poe1,
            "Jewels",
            "Unique",
            "Watcher's Eye\nPrismatic Jewel",
            "Unidentified",
            json!(["[x] Item level | min 87 | fact", "[x] Unidentified | fact"]),
        ),
        (
            Game::Poe2,
            "Jewels",
            "Unique",
            "Prism of Belief\nDiamond",
            "Unidentified",
            json!(["[x] Item level | min 87 | fact", "[x] Unidentified | fact"]),
        ),
        (
            Game::Poe2,
            "Jewels",
            "Unique",
            "From Nothing\nDiamond",
            "Unidentified",
            json!(["[x] Item level | min 87 | fact", "[x] Unidentified | fact"]),
        ),
        (
            Game::Poe2,
            "Jewels",
            "Unique",
            "Pale Sovereign's Demand\nDiamond",
            "Unidentified",
            json!(["[x] Item level | min 87 | fact", "[x] Unidentified | fact"]),
        ),
        (
            Game::Poe1,
            "Jewels",
            "Rare",
            "Cobalt Jewel",
            "Unidentified",
            json!(["[ ] Item level | min 86 | fact", "[ ] Unidentified | fact"]),
        ),
        (
            Game::Poe2,
            "Rings",
            "Rare",
            "Sapphire Ring",
            "Unidentified (Tier 5)",
            json!([
                "[x] Item level | min 82 | fact",
                "[x] Unidentified tier | min 5 | fact"
            ]),
        ),
        (
            Game::Poe2,
            "Rings",
            "Unique",
            "Dream Fragments\nSapphire Ring",
            "Unidentified (Tier 2)",
            json!([
                "[ ] Unidentified tier | min 2 | fact",
                "[x] Unidentified | fact"
            ]),
        ),
    ] {
        let found = summary(&check_text(game, &hidden(class, rarity, names, state))?);
        let filters = found["filters"].as_array().ok_or("no filters")?;
        // The last filter is the corruption, which each item has.
        assert_eq!(json!(filters[..filters.len() - 1]), expected, "{names}");
    }
    Ok(())
}

#[test]
fn an_unidentified_item_that_is_not_unique_searches_each_rarity() -> TestResult {
    for game in [Game::Poe1, Game::Poe2] {
        let query = check(game, "unidentified")?.query();
        let rarity = &query["filters"]["type_filters"]["filters"]["rarity"];
        assert_eq!(*rarity, json!({ "option": "nonunique" }), "{game}");
    }
    Ok(())
}
