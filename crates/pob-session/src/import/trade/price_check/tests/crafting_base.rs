//! Tests for the search of an item as a crafting base.

use pob_core::Game;
use serde_json::{Value, json};

use super::super::PriceCheck;
use super::{TestResult, check_text, check_with, on, summary};

const MAGIC_ARMOUR: &str = "Item Class: Body Armours\nRarity: Magic\n\
    Impenetrable Full Plate of the Fox\n--------\nArmour: 800 (augmented)\n--------\n\
    Item Level: 84\n--------\n\
    { Prefix Modifier \"Impenetrable\" (Tier: 1) — Defences, Armour }\n\
    105(101-110)% increased Armour\n\
    { Suffix Modifier \"of the Fox\" (Tier: 7) — Attribute }\n+21(18-22) to Dexterity";

fn base(game: Game, text: &str) -> Result<Option<PriceCheck>, Box<dyn std::error::Error>> {
    check_with(game, text, PriceCheck::of_base)
}

fn ring(rarity: &str, mods: &str) -> String {
    format!(
        "Item Class: Rings\nRarity: {rarity}\nRuby Ring\n--------\nItem Level: 84\n--------\n\
         {{ Implicit Modifier — Elemental, Fire, Resistance }}\n+25(20-30)% to Fire Resistance\n\
         --------\n{mods}"
    )
}

#[test]
fn a_magic_base_is_searched_by_its_good_mod_and_not_by_its_armour() -> TestResult {
    let check = base(Game::Poe1, MAGIC_ARMOUR)?.ok_or("no base")?;
    let found = summary(&check);
    assert_eq!(
        found["filters"],
        json!([
            "[x] Item level | min 84 | fact",
            "[x] 105% increased Armour | min 105 | slider 53 to 105",
            "[ ] +21 to Dexterity | min 21 | slider 11 to 21",
            "[x] Magic | fact",
            "[x] Not corrupted | fact | Unused(\"Vaal Orb\")",
        ])
    );
    let query = &found["query"];
    assert_eq!(query["type"], "Full Plate");
    let filters = &query["filters"];
    assert_eq!(filters["armour_filters"], Value::Null);
    for left_out in ["fractured_item", "mirrored"] {
        let filter = &filters["misc_filters"]["filters"][left_out];
        assert_eq!(filter["option"], "false", "{left_out}");
    }
    let stats = query["stats"].to_string();
    assert!(stats.contains("\"min\":105"), "{stats}");
    Ok(())
}

#[test]
fn a_magic_base_is_compared_with_magic_items_unless_a_player_can_reset_it() -> TestResult {
    for (game, tier, rarity) in [
        (Game::Poe1, 2, "magic"),
        (Game::Poe1, 3, "nonunique"),
        (Game::Poe2, 2, "magic"),
        (Game::Poe2, 3, "magic"),
    ] {
        let mods = format!(
            "{{ Prefix Modifier \"Virile\" (Tier: {tier}) — Life }}\n\
             +110(100-119) to maximum Life"
        );
        let check = base(game, &ring("Magic", &mods))?.ok_or("no base")?;
        assert_eq!(
            on(&check).contains(&"+110 to maximum Life"),
            tier == 2,
            "{game}"
        );
        let query = check.query();
        assert_eq!(
            query["filters"]["type_filters"]["filters"]["rarity"]["option"], rarity,
            "{game} {tier}"
        );
    }
    Ok(())
}

#[test]
fn a_fractured_base_is_searched_by_its_fractured_mod() -> TestResult {
    let mods = "{ Fractured Prefix Modifier \"Virile\" (Tier: 3) — Life }\n\
        +75(70-79) to maximum Life\n\
        { Suffix Modifier \"of Ease\" (Tier: 1) — Attribute }\n+55(51-55) to Dexterity\n\
        --------\nFractured Item";
    for game in [Game::Poe1, Game::Poe2] {
        let text = ring("Rare\nGale Loop", mods);
        let check = base(game, &text)?.ok_or("no base")?;
        assert_eq!(
            on(&check),
            [
                "Item level",
                "+75 to maximum Life",
                "Not corrupted",
                "Fractured"
            ],
            "{game}"
        );
        let id = &check.query()["stats"][0]["filters"][0]["id"];
        assert_eq!(id, "fractured.stat_3299347043", "{game}");
    }
    Ok(())
}

#[test]
fn a_synthesised_base_is_searched_by_its_implicits() -> TestResult {
    let mods = "{ Prefix Modifier \"Virile\" (Tier: 1) — Life }\n+110(100-119) to maximum Life\n\
        --------\nSynthesised Item";
    let expected = [
        "Item level",
        "+25% to Fire Resistance",
        "Not corrupted",
        "Synthesised",
    ];
    for rarity in ["Rare\nGale Loop", "Magic"] {
        let check = base(Game::Poe1, &ring(rarity, mods))?.ok_or("no base")?;
        assert_eq!(on(&check), expected, "{rarity}");
    }
    let normal = check_text(Game::Poe1, &ring("Normal", "Synthesised Item"))?;
    assert_eq!(on(&normal), expected);
    Ok(())
}

#[test]
fn a_rare_base_keeps_its_good_mods_only_in_poe2() -> TestResult {
    let mods = "{ Prefix Modifier \"Virile\" (Tier: 1) — Life }\n+110(100-119) to maximum Life";
    for (game, keeps) in [(Game::Poe1, false), (Game::Poe2, true)] {
        let check = base(game, &ring("Rare\nGale Loop", mods))?.ok_or("no base")?;
        let has_life = on(&check).contains(&"+110 to maximum Life");
        assert_eq!(has_life, keeps, "{game}");
    }
    Ok(())
}

#[test]
fn a_cluster_jewel_is_searched_by_its_enchantments() -> TestResult {
    let text = "Item Class: Jewels\nRarity: Magic\nLarge Cluster Jewel\n--------\n\
        Item Level: 84\n--------\nAdds 8 Passive Skills (enchant)\n--------\n\
        { Prefix Modifier \"Notable\" (Tier: 1) }\n\
        1 Added Passive Skill is Feed the Fury";
    let check = base(Game::Poe1, text)?.ok_or("no base")?;
    let on = on(&check);
    assert!(on.contains(&"Adds 8 Passive Skills"), "{on:?}");
    assert!(
        !on.iter().any(|text| text.contains("Feed the Fury")),
        "{on:?}"
    );
    Ok(())
}

#[test]
fn only_an_item_with_mods_that_can_change_has_a_base_search() -> TestResult {
    let life = "{ Prefix Modifier \"Virile\" (Tier: 1) — Life }\n+110(100-119) to maximum Life";
    let with = |state: &str| ring("Magic", &format!("{life}\n--------\n{state}"));
    let unique = "Item Class: Belts\nRarity: Unique\nHeadhunter\nLeather Belt\n--------\n\
        Item Level: 84\n--------\n+58 to maximum Life";
    for (text, expected) in [
        (ring("Magic", life), true),
        (ring("Normal", ""), false),
        (with("Corrupted"), false),
        (with("Mirrored"), false),
        (with("Unidentified"), false),
        (unique.to_owned(), false),
    ] {
        assert_eq!(base(Game::Poe1, &text)?.is_some(), expected, "{text}");
    }
    let sanctified = base(Game::Poe2, &with("Sanctified"))?;
    assert!(sanctified.is_none());
    Ok(())
}

#[test]
fn a_flask_or_a_charm_as_a_base_leaves_out_its_mods() -> TestResult {
    let flask = "Item Class: Life Flasks\nRarity: Magic\nDivine Life Flask of Staunching\n\
        --------\nItem Level: 84\n--------\n{ Suffix Modifier \"of Staunching\" (Tier: 1) }\n\
        Grants Immunity to Bleeding for 17(15-17) seconds if used while Bleeding";
    let charm = "Item Class: Charms\nRarity: Magic\nSilver Charm of the Doctor\n--------\n\
        Item Level: 80\n--------\n{ Suffix Modifier \"of the Doctor\" (Tier: 1) }\n\
        Recover 106(100-120) Life when Used";
    for (game, text, name, expected) in [
        (
            Game::Poe1,
            flask,
            "Divine Life Flask",
            &["Not corrupted"][..],
        ),
        (
            Game::Poe2,
            charm,
            "Silver Charm",
            &["Magic", "Not corrupted"],
        ),
    ] {
        let check = base(game, text)?.ok_or("no base")?;
        assert_eq!(on(&check), expected, "{game}");
        assert_eq!(check.query()["type"], name);
    }
    Ok(())
}

#[test]
fn a_relic_as_a_base_is_searched_by_its_size() -> TestResult {
    let text = "Item Class: Relics\nRarity: Magic\nUrn Relic of Honour\n--------\n\
        Item Level: 80\n--------\n{ Suffix Modifier \"of Honour\" (Tier: 4) }\n\
        5(4-6)% increased maximum Honour";
    let check = base(Game::Poe2, text)?.ok_or("no base")?;
    assert_eq!(check.query()["type"], "Urn Relic");
    Ok(())
}
