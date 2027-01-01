//! Tests for the prices of the unique items of the game data.

use pob_trade::PriceCurrency;

use super::items::{amount, price};
use super::*;

/// The types of the unique items in the game data.
#[test]
fn each_type_of_unique_item_of_the_game_data_has_a_file() {
    let shared = "Amulet Belt Boots Bow Dagger Flask Gloves Helmet Jewel Quiver Ring Sceptre Staff \
                  Wand";
    let shared: Vec<&str> = shared.split(' ').collect();
    let poe1 = [
        "Body Armour",
        "Claw",
        "Fishing Rod",
        "One Handed Axe",
        "One Handed Mace",
        "One Handed Sword",
        "Shield",
        "Tincture",
        "Two Handed Axe",
        "Two Handed Mace",
        "Two Handed Sword",
    ];
    let poe2 = [
        "Body Armour",
        "Buckler",
        "Charm",
        "Crest Shield",
        "Crossbow",
        "Focus",
        "One Hand Mace",
        "One Hand Sword",
        "Quarterstaff",
        "Spear",
        "Talisman",
        "Targe",
        "Tower Shield",
        "Two Hand Mace",
        "Two Hand Sword",
    ];
    for (game, own) in [(Game::Poe1, &poe1[..]), (Game::Poe2, &poe2[..])] {
        for item_type in shared.iter().chain(own) {
            let item = DataUnique::new(game, item_type, ("Name", "Base"), "");
            assert!(item.is_some(), "{game}: {item_type}");
        }
    }
    let by_mod = ("Forbidden Flame", "Crimson Jewel");
    assert_eq!(DataUnique::new(Game::Poe1, "Jewel", by_mod, ""), None);
}

#[test]
fn a_base_of_the_game_data_has_the_name_of_the_game() -> TestResult {
    let names = (
        "Beacon of Madness",
        "Two-Toned Boots (Evasion/Energy Shield)",
    );
    let item = DataUnique::new(Game::Poe1, "Boots", names, "").ok_or("the type has a file")?;
    let NinjaItem::Unique { base_type, .. } = item.item() else {
        return Err("not a unique item".into());
    };
    assert_eq!(base_type, "Two-Toned Boots");
    Ok(())
}

/// The names of the game data have no accents, and poe.ninja has the names of the game.
#[test]
fn a_unique_item_of_the_game_data_has_its_price() -> TestResult {
    let lines = r#"{"lines": [{"name": "Mjölner", "baseType": "Gavel", "chaosValue": 20,
        "divineValue": 0.1, "detailsId": "mjolner-gavel"}]}"#;
    let item = DataUnique::new(Game::Poe1, "One Handed Mace", ("Mjolner", "Gavel"), "")
        .ok_or("the type has a file")?;
    let found = price(Game::Poe1, "UniqueWeapon", lines, &item.item())?;
    assert_eq!(amount(found), Some((20.0, PriceCurrency::Chaos)));
    Ok(())
}
