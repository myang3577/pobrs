//! Tests for the map and waystone filters.

use pob_build::trade::TradeData;
use pob_core::Game;
use pob_fixtures::workspace_data_dir;
use serde_json::{Value, json};

use super::super::super::matching::StatIndex;
use super::super::PriceCheck;
use super::{TestResult, check, check_text, check_with, fixtures, on, properties};

#[test]
fn the_shipped_data_has_each_map_pseudo_stat() -> TestResult {
    let trade = TradeData::load_from_dir(Game::Poe1, &workspace_data_dir())?;
    let index = StatIndex::new(&trade);
    for text in properties::map_stat_texts() {
        assert!(index.pseudo(&text).is_some(), "{text}");
    }
    Ok(())
}

#[test]
fn a_poe2_waystone_has_monster_rarity_and_effectiveness() -> TestResult {
    let mut waystone = check(Game::Poe2, "waystone_effectiveness")?;
    for name in ["Monster effectiveness", "Monster rarity"] {
        let filter = waystone
            .filters
            .iter_mut()
            .find(|filter| filter.text == name)
            .ok_or(name)?;
        assert!(!filter.on, "{name}");
        filter.on = true;
    }
    assert_eq!(
        waystone.query()["filters"]["map_filters"]["filters"],
        json!({
            "map_tier": { "min": 15, "max": 15 },
            "map_magic_monsters": { "min": 44 },
            "map_rare_monsters": { "min": 23 },
        })
    );
    Ok(())
}

#[test]
fn a_poe1_map_has_atlas_drops_and_more_drops() -> TestResult {
    let mut map = check(Game::Poe1, "map_originator")?;
    for name in ["Atlas drops", "More maps"] {
        let filter = map
            .filters
            .iter_mut()
            .find(|filter| filter.text == name)
            .ok_or(name)?;
        assert!(!filter.on, "{name}");
        filter.on = true;
    }
    let query = map.query();
    assert_eq!(
        query["filters"]["map_filters"]["filters"]["map_bonus"],
        json!({ "min": 52 })
    );
    assert_eq!(
        query["stats"][0]["filters"],
        json!([
            { "id": "pseudo.pseudo_map_more_map_drops", "value": { "min": 35 } },
            { "id": "pseudo.pseudo_map_more_scarab_drops", "value": { "min": 95 } },
            { "id": "implicit.stat_2696470877" },
        ])
    );

    let currency_and_cards = "Item Class: Maps\nRarity: Rare\nTest Map\nMap (Tier 16)\n--------\n\
                              More Currency: +40% (augmented)\n\
                              More Divination Cards: +25% (augmented)\n--------\nItem Level: 83";
    let check = check_text(Game::Poe1, currency_and_cards)?;
    assert_eq!(
        check.query()["stats"][0]["filters"],
        json!([
            { "id": "pseudo.pseudo_map_more_currency_drops", "value": { "min": 40 } },
            { "id": "pseudo.pseudo_map_more_card_drops", "value": { "min": 25 } },
        ])
    );
    Ok(())
}

fn tablet(rarity: &str, mods: &str) -> String {
    format!(
        "Item Class: Tablet\nRarity: {rarity}\nDelirium Tablet\n--------\n\
         Item Level: 80\n--------\n{{ Implicit Modifier }}\n\
         Adds a Mirror of Delirium to a Map\n10 uses remaining\n--------\n{mods}"
    )
}

/// The option of the search for mirrored items.
fn mirrored(check: &PriceCheck) -> Value {
    check.query()["filters"]["misc_filters"]["filters"]["mirrored"]["option"].clone()
}

const PACK_SIZE: &str = "{ Prefix Modifier \"Breeding\" }\n7(4-10)% increased Pack Size in Map";
const USES: &str = "Adds a Mirror of Delirium to a Map 10 uses remaining";

#[test]
fn a_tablet_is_searched_by_its_mods_and_its_uses() -> TestResult {
    let pack_size = "7% increased Pack Size in Map";
    let corrupted = format!("{PACK_SIZE}\n--------\nCorrupted");
    for (rarity, mods, expected) in [
        ("Normal", "", &[USES, "Not corrupted"][..]),
        ("Magic", "Unidentified", &[USES, "Not corrupted"]),
        ("Magic", PACK_SIZE, &[USES, pack_size, "Not corrupted"]),
        (
            "Rare\nPlanar Challenge",
            PACK_SIZE,
            &[USES, pack_size, "Not corrupted"],
        ),
        (
            "Rare\nPlanar Challenge",
            &corrupted,
            &[USES, pack_size, "Corrupted"],
        ),
    ] {
        let check = check_text(Game::Poe2, &tablet(rarity, mods))?;
        assert_eq!(on(&check), expected, "{rarity} {mods}");
    }
    Ok(())
}

#[test]
fn a_simple_format_tablet_keeps_its_two_line_implicit_and_mods() -> TestResult {
    let normal = "Item Class: Tablet\nRarity: Normal\nDelirium Tablet\n--------\n\
                  Item Level: 80\n--------\nAdds a Mirror of Delirium to a Map\n\
                  10 uses remaining (implicit)\n--------\n\
                  Can be used in a personal Map Device to add modifiers to a Map.";
    let check = check_text(Game::Poe2, normal)?;
    assert_eq!(on(&check), [USES, "Not corrupted"]);
    assert!(check.unknown.is_empty(), "{:?}", check.unknown);

    let magic = "Item Class: Tablet\nRarity: Magic\nBreeding Delirium Tablet of Phobia\n--------\n\
                 Item Level: 80\n--------\nAdds a Mirror of Delirium to a Map\n\
                 10 uses remaining (implicit)\n--------\n7% increased Pack Size in Map\n--------\n\
                 Can be used in a personal Map Device to add modifiers to a Map.";
    let check = check_text(Game::Poe2, magic)?;
    assert_eq!(check.base_type, "Delirium Tablet");
    assert_eq!(
        on(&check),
        [USES, "7% increased Pack Size in Map", "Not corrupted"]
    );
    assert!(check.unknown.is_empty(), "{:?}", check.unknown);
    Ok(())
}

#[test]
fn a_tablet_as_a_base_is_searched_by_its_type_and_its_uses() -> TestResult {
    for rarity in ["Magic", "Rare\nPlanar Challenge"] {
        let text = tablet(rarity, PACK_SIZE);
        let check = check_with(Game::Poe2, &text, PriceCheck::of_base)?.ok_or("no base")?;
        assert_eq!(on(&check), [USES, "Not corrupted"], "{rarity}");
        assert_eq!(mirrored(&check), "false");
        assert_eq!(check.query()["type"], "Delirium Tablet");
    }
    for (rarity, mods) in [
        ("Normal", ""),
        ("Magic", "Unidentified"),
        ("Magic", &format!("{PACK_SIZE}\n--------\nCorrupted")),
    ] {
        let check = check_with(Game::Poe2, &tablet(rarity, mods), PriceCheck::of_base)?;
        assert!(check.is_none(), "{rarity} {mods}");
    }
    Ok(())
}

#[test]
fn a_map_as_a_base_is_searched_by_its_type_and_its_tier() -> TestResult {
    for (game, name, tier) in [
        (Game::Poe1, "map_originator", "Map tier"),
        (Game::Poe2, "waystone", "Waystone tier"),
    ] {
        let folder = fixtures().join(if game == Game::Poe1 { "poe1" } else { "poe2" });
        let text = std::fs::read_to_string(folder.join(format!("{name}.txt")))?;
        let stats = check_text(game, &text)?;
        let base = check_with(game, &text, PriceCheck::of_base)?.ok_or("no base")?;
        assert_eq!(on(&base), [tier, "Not corrupted"], "{name}");
        assert_eq!(mirrored(&base), "false", "{name}");
        assert_eq!(base.query()["type"], stats.query()["type"], "{name}");
    }
    Ok(())
}

#[test]
fn map_and_waystone_implicits_enchants_veiled_tier_and_non_void_valdo() -> TestResult {
    let guardian = "Item Class: Maps\nRarity: Rare\nDire Bluff\nMap (Tier 16)\n--------\n\
                    Item Level: 83\n--------\nMap is occupied by The Purifier (implicit)\n\
                    --------\n60% less effect of Curses on Monsters";
    let check = check_text(Game::Poe1, guardian)?;
    assert_eq!(
        on(&check),
        [
            "Map tier",
            "Map is occupied by The Purifier",
            "Not corrupted"
        ]
    );

    let delirious_map = "Item Class: Maps\nRarity: Rare\nDire Bluff\nMap (Tier 16)\n--------\n\
                         Item Level: 83\n--------\n\
                         Players in Area are 100% Delirious (enchant)\n--------\n\
                         60% less effect of Curses on Monsters";
    let check = check_text(Game::Poe1, delirious_map)?;
    assert_eq!(
        on(&check),
        [
            "Map tier",
            "Players in Area are 100% Delirious",
            "Not corrupted"
        ]
    );
    let base = check_with(Game::Poe1, delirious_map, PriceCheck::of_base)?.ok_or("no base")?;
    assert_eq!(on(&base), ["Map tier", "Not corrupted"]);

    let delirious_waystone = "Item Class: Waystones\nRarity: Rare\nDire Way\nWaystone (Tier 15)\n\
                              --------\nItem Level: 82\n--------\n\
                              Players in Area are 60% Delirious (enchant)\n--------\n\
                              20% more Monster Life";
    let check = check_text(Game::Poe2, delirious_waystone)?;
    assert_eq!(
        on(&check),
        [
            "Waystone tier",
            "Players in Area are 60% Delirious",
            "Not corrupted"
        ]
    );

    let unrevealed_waystone = "Item Class: Waystones\nRarity: Rare\nDire Way\nWaystone (Tier 15)\n\
                               --------\nItem Level: 82\n--------\n\
                               { Prefix Modifier \"Chosen\" }\nDesecrated Prefix\n\
                               { Prefix Modifier \"Tough\" (Tier: 1) }\n20(20-25)% more Monster Life";
    let check = check_text(Game::Poe2, unrevealed_waystone)?;
    assert_eq!(
        on(&check),
        ["Waystone tier", "Unrevealed mods", "Not corrupted"]
    );

    let non_void_valdo = "Item Class: Maps\nRarity: Rare\nSpectre Nexus\nValdo Map\n--------\n\
                          Reward: Foil Headhunter\n--------\nItem Level: 100\n--------\n\
                          Area contains The Feared\n--------\nUnmodifiable";
    let found = check_text(Game::Poe1, non_void_valdo)?;
    assert_eq!(on(&found), ["Reward: Headhunter", "Not corrupted"]);
    assert_eq!(
        found.query()["stats"][1],
        json!({
            "type": "not",
            "filters": [{ "id": "explicit.stat_1095765106" }],
        })
    );

    // A Valdo map that already has the Void mod does not add a NOT Void filter.
    let void_valdo = super::check(Game::Poe1, "map_valdo")?;
    assert_eq!(
        void_valdo.query()["stats"].as_array().map(Vec::len),
        Some(1)
    );
    Ok(())
}
