//! Tests for the filters that depend on the base, the levels, and the open affixes of an item.

use pob_core::Game;
use serde_json::{Value, json};

use super::super::PriceCheck;
use super::{TestResult, check, check_text, summary};

/// An item with `mods` below its item level.
fn item(head: &str, level: u32, mods: &str) -> String {
    format!("{head}\n--------\nItem Level: {level}\n--------\n{mods}")
}

/// The text of the filter of the item `text` that starts with `start` after its box.
fn filter(
    game: Game,
    text: &str,
    start: &str,
) -> Result<Option<String>, Box<dyn std::error::Error>> {
    let filters = summary(&check_text(game, text)?)["filters"].clone();
    let filters: Vec<String> = serde_json::from_value(filters)?;
    let mut filters = filters.into_iter();
    Ok(filters.find(|filter| filter[4..].starts_with(start)))
}

#[test]
fn the_base_is_a_filter_of_gear() -> TestResult {
    let mut gloves = check(Game::Poe1, "rare_gloves")?;
    assert_eq!(gloves.query()["type"], Value::Null);
    let base = gloves
        .filters
        .iter_mut()
        .find(|filter| filter.text == "Base: Slink Gloves")
        .ok_or("no base")?;
    assert!(base.has_effect() && !base.on);
    base.on = true;
    assert_eq!(gloves.query()["type"], "Slink Gloves");
    Ok(())
}

#[test]
fn a_cluster_jewel_has_the_item_levels_with_the_same_passives() -> TestResult {
    let head = "Item Class: Jewels\nRarity: Normal\nLarge Cluster Jewel";
    for (level, expected) in [
        (49, "[x] Item level | min 1 | max 49 | fact"),
        (50, "[x] Item level | min 50 | max 67 | fact"),
        (74, "[x] Item level | min 68 | max 74 | fact"),
        (83, "[x] Item level | min 75 | fact"),
        (84, "[x] Item level | min 84 | fact"),
    ] {
        let mods = "Adds 8 Passive Skills (enchant)";
        let found = filter(Game::Poe1, &item(head, level, mods), "Item level")?;
        assert_eq!(found.as_deref(), Some(expected), "{level}");
    }
    Ok(())
}

#[test]
fn a_magic_jewel_is_compared_with_magic_jewels() -> TestResult {
    for (game, rarity, expected) in [
        (Game::Poe1, "Magic", "magic"),
        (Game::Poe2, "Magic", "magic"),
        (Game::Poe1, "Rare\nGale Shard", "nonunique"),
    ] {
        let head = format!("Item Class: Jewels\nRarity: {rarity}\nCobalt Jewel");
        let text = item(&head, 80, "+12 to Intelligence");
        let query = check_text(game, &text)?.query();
        let rarity = &query["filters"]["type_filters"]["filters"]["rarity"]["option"];
        assert_eq!(rarity, expected);
    }
    Ok(())
}

#[test]
fn a_rare_item_with_five_mods_has_room_for_one_more() -> TestResult {
    let head = "Item Class: Rings\nRarity: Rare\nGale Loop\nRuby Ring";
    let mods = |prefixes: usize, suffixes: usize, last: &str| {
        let prefix = "{ Prefix Modifier \"Stout\" (Tier: 5) — Life }\n+63(60-69) to maximum Life\n";
        let suffix = "{ Suffix Modifier \"of the Fox\" (Tier: 5) }\n+31(28-32) to Dexterity\n";
        let mods = prefix.repeat(prefixes) + &suffix.repeat(suffixes) + last;
        item(head, 80, &mods)
    };
    let crafted = "{ Master Crafted Prefix Modifier \"Upgraded\" }\n+20(15-25) to maximum Mana";
    for (text, expected) in [
        (mods(2, 3, ""), Some("[ ] Room for a prefix | min 1")),
        (mods(3, 2, ""), Some("[ ] Room for a suffix | min 1")),
        (mods(2, 3, crafted), Some("[ ] Room for a prefix | min 1")),
        (mods(3, 3, ""), None),
        (mods(2, 2, crafted), None),
        (mods(2, 3, "--------\nCorrupted"), None),
    ] {
        let found = filter(Game::Poe1, &text, "Room for")?;
        assert_eq!(found.as_deref(), expected, "{text}");
    }
    let mut check = check_text(Game::Poe1, &mods(2, 3, ""))?;
    for filter in &mut check.filters {
        filter.on = filter.text == "Room for a prefix";
    }
    assert_eq!(
        check.query()["stats"][1],
        json!({
            "type": "count",
            "value": { "min": 1 },
            "filters": [
                { "id": "pseudo.pseudo_number_of_empty_prefix_mods", "value": { "min": 1 } },
                { "id": "pseudo.pseudo_number_of_crafted_prefix_mods", "value": { "min": 1 } },
            ],
        })
    );
    let sanctified = mods(2, 3, "--------\nSanctified");
    assert_eq!(filter(Game::Poe2, &sanctified, "Room for")?, None);
    // The crafted mods of `PoE` 2 do not come from a bench.
    let full = filter(Game::Poe2, &mods(2, 3, crafted), "Room for")?;
    assert_eq!(full, None);
    Ok(())
}

#[test]
fn a_mod_to_choose_is_a_filter_and_not_an_unknown_mod() -> TestResult {
    let head = "Item Class: Rings\nRarity: Rare\nGale Loop\nRuby Ring";
    for (game, text, expected, name) in [
        (Game::Poe1, "Veiled Prefix", "[x] Veiled | fact", "Veiled"),
        (
            Game::Poe2,
            "Desecrated Prefix",
            "[x] Unrevealed mods | min 1 | fact",
            "Unrevealed mods",
        ),
    ] {
        let mods = format!(
            "{{ Prefix Modifier \"Chosen\" }}\n{text}\n\
             {{ Suffix Modifier \"of the Fox\" (Tier: 5) }}\n+31(28-32) to Dexterity"
        );
        let text = item(head, 80, &mods);
        assert_eq!(filter(game, &text, name)?.as_deref(), Some(expected));
        let check = check_text(game, &text)?;
        assert_eq!(check.unknown, [] as [String; 0]);
        let on = check.filters.iter().filter(|filter| filter.on);
        let on: Vec<&str> = on.map(|filter| filter.text.as_str()).collect();
        assert_eq!(on, ["Item level", name, "Not corrupted"]);
    }
    Ok(())
}

#[test]
fn a_corrupted_gem_is_compared_with_gems_that_have_the_same_support() -> TestResult {
    let gem = |end: &str| {
        format!(
            "Item Class: Skill Gems\nRarity: Gem\nGrace\n--------\nAura, Spell\nLevel: 21 (Max)\n\
             --------\n{end}"
        )
    };
    for (end, expected) in [
        ("Corrupted", json!({ "option": "false" })),
        (
            "Supported by Level 1 Added Cold Damage\n--------\nCorrupted",
            json!({ "option": "true" }),
        ),
        ("A help text", Value::Null),
    ] {
        let query = check_text(Game::Poe1, &gem(end))?.query();
        let filters = &query["filters"]["misc_filters"]["filters"];
        assert_eq!(filters["gem_imbued"], expected, "{end}");
    }
    Ok(())
}

#[test]
fn the_item_level_of_agnerod_sets_its_value() -> TestResult {
    let head = "Item Class: Staves\nRarity: Unique\nAgnerod East\nImperial Staff";
    for (level, expected) in [
        (74, None),
        (79, Some("[x] Item level | min 78 | fact")),
        (90, Some("[x] Item level | min 82 | fact")),
    ] {
        let found = filter(
            Game::Poe1,
            &item(head, level, "+80 to Strength"),
            "Item level",
        )?;
        assert_eq!(found.as_deref(), expected, "{level}");
    }
    Ok(())
}

#[test]
fn memory_strands_matter_only_for_an_item_to_craft() -> TestResult {
    for (names, expected) in [
        ("Normal\nRuby Ring", "[x] Memory strands | min 80 | fact"),
        (
            "Rare\nGale Loop\nRuby Ring",
            "[ ] Memory strands | min 80 | fact",
        ),
        (
            "Unique\nKaom's Sign\nCoral Ring",
            "[ ] Memory strands | min 80 | fact",
        ),
    ] {
        let head = format!("Item Class: Rings\nRarity: {names}\n--------\nMemory Strands: 80");
        let found = filter(Game::Poe1, &item(&head, 80, "+31 to Dexterity"), "Memory")?;
        assert_eq!(found.as_deref(), Some(expected));
    }
    Ok(())
}

#[test]
fn a_normal_item_without_a_category_has_no_item_level() -> TestResult {
    let head = "Item Class: Misc Map Items\nRarity: Normal\nScreaming Invitation";
    assert_eq!(
        filter(Game::Poe1, &item(head, 85, "Open a portal"), "Item level")?,
        None
    );
    Ok(())
}

#[test]
fn the_slider_of_a_unique_item_has_the_sum_of_its_rolls() -> TestResult {
    let head = "Item Class: Belts\nRarity: Unique\nHeadhunter\nLeather Belt";
    let mods = "{ Unique Modifier }\n40(30-50)% increased Attribute Requirements\n\
        { Unique Modifier }\n10(20-5)% reduced Attribute Requirements\n\
        { Unique Modifier }\n+20(10-30) to maximum Life\n\
        { Unique Modifier }\n+5 to maximum Life\n\
        { Unique Modifier }\n-20(-30--10)% to Fire Resistance";
    let belt = summary(&check_text(Game::Poe1, &item(head, 80, mods))?);
    assert_eq!(
        belt["filters"],
        json!([
            "[x] 40% increased Attribute Requirements + 10% reduced Attribute Requirements \
             | max 30 | slider 10 to 45",
            "[x] +20 to maximum Life + +5 to maximum Life | min 25 | slider 15 to 35",
            "[x] -20% to Fire Resistance | min -20 | slider -30 to -10",
            "[x] Not corrupted | fact | Unused(\"Vaal Orb\")",
            "[x] No quality | max 0 | fact",
        ])
    );
    Ok(())
}

/// The price check of a Mageblood with `legacies`.
fn mageblood(legacies: [&str; 4]) -> Result<PriceCheck, Box<dyn std::error::Error>> {
    let legacies = legacies
        .map(|name| format!("{{ Unique Modifier }}\nLegacy of {name}(...) — Unscalable Value"));
    let head = "Item Class: Belts\nRarity: Unique\nMageblood\nUtility Belt";
    check_text(Game::Poe2, &item(head, 81, &legacies.join("\n")))
}

#[test]
fn a_mageblood_is_compared_by_the_duplicates_of_its_legacies() -> TestResult {
    let belt = summary(&mageblood(["Topaz", "Topaz", "Gold", "Ruby"])?);
    assert_eq!(
        belt["filters"],
        json!([
            "[x] Legacy of Topaz",
            "[x] Legacy of Gold",
            "[x] Legacy of Ruby",
            "[x] Duplicate Legacies | min 1",
            "[x] Not corrupted | fact | Unused(\"Vaal Orb\")",
        ])
    );
    let (topaz, gold, ruby) = (
        "explicit.stat_264262054|14",
        "explicit.stat_264262054|5",
        "explicit.stat_264262054|9",
    );
    assert_eq!(
        belt["query"]["stats"],
        json!([
            { "type": "and", "filters": [{ "id": topaz }, { "id": gold }, { "id": ruby }] },
            {
                "type": "count",
                "value": { "min": 1 },
                "filters": [
                    { "id": topaz, "value": { "min": 2 } },
                    { "id": gold, "value": { "min": 2 } },
                    { "id": ruby, "value": { "min": 2 } },
                ],
            },
        ])
    );
    // It makes no difference which Legacy has the duplicate.
    for legacies in [
        ["Topaz", "Gold", "Gold", "Ruby"],
        ["Topaz", "Gold", "Ruby", "Ruby"],
    ] {
        assert_eq!(summary(&mageblood(legacies)?)["query"], belt["query"]);
    }
    Ok(())
}

#[test]
fn a_third_copy_of_a_legacy_is_a_second_duplicate() -> TestResult {
    let three = summary(&mageblood(["Topaz", "Topaz", "Topaz", "Gold"])?);
    let filters = three["filters"].as_array().ok_or("no filters")?;
    assert!(filters.contains(&json!("[x] Duplicate Legacies | min 2 | slider 1 to 2")));
    let two_pairs = summary(&mageblood(["Topaz", "Topaz", "Gold", "Gold"])?);
    assert_eq!(three["query"], two_pairs["query"]);
    Ok(())
}

#[test]
fn the_number_of_duplicates_can_have_a_maximum() -> TestResult {
    let mut belt = mageblood(["Topaz", "Gold", "Topaz", "Ruby"])?;
    let mut conditions = |min, max| {
        let filters = belt.filters.iter_mut();
        for filter in filters.filter(|filter| filter.text == "Duplicate Legacies") {
            (filter.min, filter.max) = (min, max);
        }
        let group = &belt.query()["stats"][1];
        (
            group["filters"].as_array().map(Vec::len),
            group["value"].clone(),
        )
    };
    assert_eq!(conditions(Some(1.0), None), (Some(3), json!({ "min": 1 })));
    let exactly_one = json!({ "min": 1, "max": 1 });
    assert_eq!(conditions(Some(1.0), Some(1.0)), (Some(6), exactly_one));
    assert_eq!(conditions(None, Some(0.0)), (Some(3), json!({ "max": 0 })));
    assert_eq!(conditions(Some(0.0), None), (None, Value::Null));
    assert_eq!(conditions(None, None), (None, Value::Null));
    Ok(())
}

#[test]
fn a_mageblood_without_a_duplicate_has_no_filter_for_them() -> TestResult {
    let belt = mageblood(["Topaz", "Gold", "Jade", "Ruby"])?;
    assert!(
        belt.filters
            .iter()
            .all(|filter| filter.text != "Duplicate Legacies")
    );
    Ok(())
}
