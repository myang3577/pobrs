//! Tests for unique items, including variant mods, implicits, unique maps, and unique tablets.

use pob_core::Game;
use serde_json::{Value, json};

use super::super::{PriceCheck, PriceItemKind};
use super::{TestResult, check_text, check_with, on};

#[test]
fn poe1_unique_variant_and_option_mods_start_on() -> TestResult {
    let flame = "Item Class: Jewels\nRarity: Unique\nForbidden Flame\nCrimson Jewel\n--------\n\
                 Item Level: 85\n--------\nRequires Class Duelist\n\
                 Allocates Bane of Legends if you have the matching modifier on Forbidden Flesh\n\
                 --------\nCorrupted";
    let check = check_text(Game::Poe1, flame)?;
    assert_eq!(
        on(&check),
        [
            "Allocates Bane of Legends if you have the matching modifier on Forbidden Flesh",
            "Corrupted",
        ]
    );

    let megalo = "Item Class: Jewels\nRarity: Unique\nMegalomaniac\nMedium Cluster Jewel\n\
                  --------\nItem Level: 84\n--------\nAdds 4 Passive Skills (enchant)\n\
                  Added Small Passive Skills grant Nothing (enchant)\n--------\n\
                  1 Added Passive Skill is Endbringer\n\
                  1 Added Passive Skill is Empowered Envoy";
    let check = check_text(Game::Poe1, megalo)?;
    assert_eq!(
        on(&check),
        [
            "1 Added Passive Skill is Endbringer",
            "1 Added Passive Skill is Empowered Envoy",
            "Not corrupted",
        ]
    );

    let eye = "Item Class: Jewels\nRarity: Unique\nWatcher's Eye\nPrismatic Jewel\n--------\n\
               Item Level: 86\n--------\n\
               { Unique Modifier }\n5(4-6)% increased maximum Life\n\
               { Unique Modifier }\nUnaffected by Vulnerability while affected by Determination";
    let check = check_text(Game::Poe1, eye)?;
    assert_eq!(
        on(&check),
        [
            "5% increased maximum Life",
            "Unaffected by Vulnerability while affected by Determination",
            "Not corrupted",
        ]
    );

    let voices = "Item Class: Jewels\nRarity: Unique\nVoices\nLarge Cluster Jewel\n--------\n\
                  Item Level: 84\n--------\nAdds 3 Jewel Socket Passive Skills\n\
                  Adds 1 Small Passive Skill which grants nothing\n--------\nCorrupted";
    let check = check_text(Game::Poe1, voices)?;
    assert_eq!(
        on(&check),
        [
            "Adds 1 Small Passive Skill which grants nothing",
            "Corrupted"
        ]
    );
    Ok(())
}

#[test]
fn poe1_unique_non_base_and_rolling_implicits_start_on() -> TestResult {
    let tabula = "Item Class: Body Armours\nRarity: Unique\nTabula Rasa\nSimple Robe\n--------\n\
                  Item Level: 80\n--------\n+1 to Level of Socketed Gems (implicit)\n--------\n\
                  Corrupted";
    let check = check_text(Game::Poe1, tabula)?;
    assert_eq!(on(&check), ["+1 to Level of Socketed Gems", "Corrupted"]);

    let greatwolf = "Item Class: Amulets\nRarity: Unique\nEyes of the Greatwolf\n\
                     Greatwolf Talisman\n--------\nItem Level: 83\n--------\n\
                     30% increased Attributes (implicit)\n\
                     40% increased Spell Damage (implicit)\n--------\n\
                     Implicit Modifier magnitudes are doubled\n--------\nCorrupted";
    let check = check_text(Game::Poe1, greatwolf)?;
    assert_eq!(
        on(&check),
        [
            "30% increased Attributes",
            "40% increased Spell Damage",
            "Corrupted",
        ]
    );

    // Simple format: (-35-35)% reduced Duration rolling positive as increased Duration.
    let progenesis = "Item Class: Utility Flasks\nRarity: Unique\nProgenesis\nAmethyst Flask\n\
                      --------\nItem Level: 85\n--------\n\
                      15% reduced Charges per use\n\
                      20% increased Duration\n\
                      When Hit during effect, 25% of Life loss from Damage taken occurs over 4 seconds instead";
    let check = check_text(Game::Poe1, progenesis)?;
    assert_eq!(
        on(&check),
        [
            "15% reduced Charges per use",
            "20% increased Duration",
            "Not corrupted",
        ]
    );
    Ok(())
}

#[test]
fn poe2_unique_variants_and_charm_slot_implicits_start_on() -> TestResult {
    let from_nothing = "Item Class: Jewels\nRarity: Unique\nFrom Nothing\nDiamond\n--------\n\
                        Item Level: 82\n--------\n\
                        Passives in Radius of Chaos Inoculation can be Allocated without being connected to your tree";
    let check = check_text(Game::Poe2, from_nothing)?;
    assert_eq!(
        on(&check),
        [
            "Passives in Radius of Chaos Inoculation can be Allocated without being connected to your tree",
            "Not corrupted",
            "No quality",
        ]
    );

    let megalo = "Item Class: Jewels\nRarity: Unique\nMegalomaniac\nDiamond\n--------\n\
                  Item Level: 82\n--------\nAllocates A Debt to Darkness\n--------\nCorrupted";
    let check = check_text(Game::Poe2, megalo)?;
    assert_eq!(on(&check), ["Allocates A Debt to Darkness", "Corrupted"]);

    // Utility Belt: 20% instant recovery is fixed (off), Charm Slots rolls (on).
    let belt = "Item Class: Belts\nRarity: Unique\nMageblood\nUtility Belt\n--------\n\
                Item Level: 81\n--------\n20% of Flask Recovery applied Instantly (implicit)\n\
                Has 2 Charm Slots (implicit)\n--------\nLegacy of Gold";
    let check = check_text(Game::Poe2, belt)?;
    assert_eq!(
        on(&check),
        ["Has 2 Charm Slots", "Legacy of Gold", "Not corrupted"]
    );
    Ok(())
}

#[test]
fn a_unique_without_game_data_keeps_only_rolled_explicit_mods() -> TestResult {
    let text = "Item Class: Body Armours\nRarity: Unique\nUnknown Unique\nSimple Robe\n--------\n\
                Item Level: 80\n--------\n+1 to Level of Socketed Gems (implicit)\n--------\n\
                { Unique Modifier }\n+50(40-60) to maximum Life\n\
                { Unique Modifier }\n+20 to Strength";
    let check = check_text(Game::Poe1, text)?;
    assert_eq!(on(&check), ["+50 to maximum Life", "Not corrupted"]);
    // Also when game data is not passed at all.
    let without_data = check_with(Game::Poe1, text, |game, item, index, _| {
        PriceCheck::new(game, item, index, None)
    })?;
    assert_eq!(on(&without_data), ["+50 to maximum Life", "Not corrupted"]);
    Ok(())
}

#[test]
fn unique_maps_and_tablets_search_as_uniques() -> TestResult {
    let cortex = "Item Class: Maps\nRarity: Unique\nCortex\nSynthesised Map\n--------\n\
                  Item Level: 83\n--------\n\
                  { Unique Modifier }\nArea has 3(2-3) additional random Modifiers\n--------\n\
                  Corrupted";
    let check = check_text(Game::Poe1, cortex)?;
    assert_eq!(check.kind, PriceItemKind::Unique);
    assert_eq!(check.base_type, "Synthesised Map");
    assert_eq!(
        on(&check),
        ["Area has 3 additional random Modifiers", "Corrupted"]
    );
    let query = check.query();
    assert_eq!(query["name"], json!("Cortex"));
    assert_eq!(query["type"], json!("Synthesised Map"));
    assert_eq!(
        query["filters"]["map_filters"]["filters"]["map_tier"],
        Value::Null
    );

    let maelstrom = "Item Class: Maps\nRarity: Unique\nMaelstr\u{f6}m of Chaos\nMap (Tier 14)\n\
                     --------\nItem Level: 82\n--------\n\
                     { Unique Modifier }\n+2(1-3) to Monster Level of Area";
    let check = check_text(Game::Poe1, maelstrom)?;
    assert_eq!(check.kind, PriceItemKind::Unique);
    assert_eq!(
        on(&check),
        ["Map tier", "+2 to Monster Level of Area", "Not corrupted",]
    );
    let query = check.query();
    assert_eq!(
        query["name"],
        json!({ "option": "Maelstr\u{f6}m of Chaos", "discriminator": "map" })
    );
    assert_eq!(
        query["type"],
        json!({ "option": "Map", "discriminator": "map" })
    );
    assert_eq!(
        query["filters"]["map_filters"]["filters"]["map_tier"],
        json!({ "min": 14, "max": 14 })
    );

    let tablet = "Item Class: Tablet\nRarity: Unique\nThe Grand Project\nPrecursor Tablet\n\
                  --------\nItem Level: 80\n--------\n{ Implicit Modifier }\n\
                  Adds Irradiated to a Map\n10(8-12) uses remaining\n--------\n\
                  { Unique Modifier }\n10(5-15)% increased Quantity of Items found in Map\n\
                  --------\nCorrupted";
    let check = check_text(Game::Poe2, tablet)?;
    assert_eq!(check.kind, PriceItemKind::Unique);
    assert_eq!(
        on(&check),
        [
            "Adds Irradiated to a Map 10 uses remaining",
            "10% increased Quantity of Items found in Map",
            "Corrupted",
        ]
    );
    let query = check.query();
    assert_eq!(query["name"], json!("The Grand Project"));
    assert_eq!(query["type"], json!("Precursor Tablet"));
    Ok(())
}

/// In the simple format only the game data tells which mods roll. Old versions of a unique item do
/// not count.
#[test]
fn old_copies_do_not_change_which_mods_of_a_unique_start_on() -> TestResult {
    for (game, text, expected) in [
        (
            Game::Poe1,
            "Item Class: Belts\nRarity: Unique\nDarkness Enthroned\nStygian Vise\n--------\n\
             Item Level: 84\n--------\nHas 1 Abyssal Socket (implicit)\n--------\n\
             Has 1 Abyssal Socket\n78% increased Effect of Socketed Abyss Jewels",
            &["78% increased Effect of Socketed Abyss Jewels"][..],
        ),
        (
            Game::Poe1,
            "Item Class: Body Armours\nRarity: Unique\nShroud of the Lightless\nCarnal Armour\n\
             --------\nItem Level: 84\n--------\nHas 2 Abyssal Sockets\n\
             3% increased Maximum Life per Abyss Jewel affecting you\n\
             3% increased Maximum Mana per Abyss Jewel affecting you",
            &["Has 2 Abyssal Sockets"],
        ),
        // The list of its versions does not end with the current one.
        (
            Game::Poe2,
            "Item Class: Bows\nRarity: Unique\nDeath's Harp\nDualstring Bow\n--------\n\
             Item Level: 80\n--------\nGain 25 Life per enemy killed\n\
             Projectile Attacks with this weapon advance Death's Chords",
            &["Gain 25 Life per enemy killed"],
        ),
    ] {
        let check = check_text(game, text)?;
        let filters = check
            .filters
            .iter()
            .filter(|filter| filter.on && !filter.is_fact);
        let on: Vec<&str> = filters.map(|filter| filter.text.as_str()).collect();
        assert_eq!(on, expected, "{}", check.name);
    }
    Ok(())
}

#[test]
fn a_unique_is_found_when_the_game_writes_its_name_in_another_way() -> TestResult {
    let bound = "Item Class: Jewels\nRarity: Unique\nBound By Destiny\nPrismatic Jewel\n--------\n\
                 Item Level: 86\n--------\n{ Unique Modifier }\n\
                 Unaffected by Shock if 2 Crusader Items are Equipped";
    let check = check_text(Game::Poe1, bound)?;
    assert_eq!(
        on(&check),
        [
            "Unaffected by Shock if 2 Crusader Items are Equipped",
            "Not corrupted"
        ]
    );
    Ok(())
}
