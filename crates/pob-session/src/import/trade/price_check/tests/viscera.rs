//! Tests for the Viscera items of `PoE` 1.

use pob_core::Game;
use pob_fixtures::DesktopFixture;
use serde_json::{Value, json};

use super::super::{PriceCheck, PriceItemKind};
use super::known::sessions;
use super::{TestResult, check, check_text, check_with, summary};

#[test]
fn each_body_part_searches_its_own_category_without_a_base_type() -> TestResult {
    for (part, base, expected) in [
        ("Head", "Severed Rhoa Head", "viscera.head"),
        ("Torso", "Golemic Stone", "viscera.body"),
        ("Upper Limb", "Scorched Arm", "viscera.arm"),
        ("Lower Limb", "Armoured Leg", "viscera.leg"),
        ("Unknown Part", "Scorched Arm", "viscera"),
    ] {
        let text = format!(
            "Item Class: Viscera\nGreater {base}\n--------\n{part}\n--------\n\
             Item Level: 83\n--------\n12% chance to Ignite (implicit)\n--------\n\
             Take this to the Wickerman in a town or hideout to attach it."
        );
        let found = check_text(Game::Poe1, &text)?;
        assert_eq!(found.kind, PriceItemKind::Viscera);
        assert_eq!(found.base_type, base);
        let query = found.query();
        assert_eq!(query["type"], Value::Null, "{part}");
        assert_eq!(
            query["filters"],
            json!({ "type_filters": { "filters": { "category": { "option": expected } } } }),
            "{part}"
        );
    }
    Ok(())
}

#[test]
fn coven_queens_crown_selects_all_implicits_and_ignores_flavour_text() -> TestResult {
    let text = "Item Class: Viscera\nCoven Queen's Crown\n--------\nHead\n--------\n\
                Item Level: 85\n--------\n\
                21% increased Stun and Block Recovery (implicit)\n\
                Ignites you inflict deal Damage 10% Faster (implicit)\n\
                Enemies you Blind while in Sand Stance take 6% increased Damage (implicit)\n\
                --------\n\
                Sinew cleft from bone, the crown was placed atop her head,\n\
                eyes alight with shadow. In the gloom, the gathered witches\n\
                whispered reverence to the first and last Queen of Umbra.\n\
                --------\n\
                Take this to the Wickerman in a town or hideout to attach it.";
    let found = check_text(Game::Poe1, text)?;
    assert_eq!(found.kind, PriceItemKind::Viscera);
    assert_eq!(found.base_type, "Coven Queen's Crown");
    assert_eq!(found.unknown, Vec::<String>::new());
    assert_eq!(
        summary(&found)["filters"],
        json!([
            "[x] 21% increased Stun and Block Recovery | min 21 | slider 11 to 21",
            "[x] Ignites you inflict deal Damage 10% Faster | min 10 | slider 5 to 10",
            "[x] Enemies you Blind while in Sand Stance take 6% increased Damage | min 6 | slider 3 to 6",
        ])
    );
    assert_eq!(
        found.query()["filters"]["type_filters"]["filters"]["category"]["option"],
        "viscera.head"
    );
    Ok(())
}

#[test]
fn a_mod_where_lower_is_better_uses_a_maximum() -> TestResult {
    let text = "Item Class: Viscera\nHollowed Skull\n--------\nHead\n--------\n\
                Item Level: 75\n--------\n\
                -25 Physical Damage taken from Attack Hits (implicit)\n--------\n\
                Take this to the Wickerman in a town or hideout to attach it.";
    let found = check_text(Game::Poe1, text)?;
    assert_eq!(
        summary(&found)["filters"],
        json!(["[x] -25 Physical Damage taken from Attack Hits | max -25 | slider -25 to -13"])
    );
    assert_eq!(
        found.query()["stats"][0]["filters"][0]["value"],
        json!({ "max": -25 })
    );
    Ok(())
}

#[test]
fn a_viscera_mod_without_a_trade_stat_is_unknown() -> TestResult {
    let text = "Item Class: Viscera\nGreater Scorched Arm\n--------\nUpper Limb\n--------\n\
                Item Level: 83\n--------\n\
                Has a Strange Viscera Glow (implicit)\n--------\n\
                Take this to the Wickerman in a town or hideout to attach it.";
    let found = check_text(Game::Poe1, text)?;
    assert_eq!(found.filters, []);
    assert_eq!(found.unknown, ["Has a Strange Viscera Glow"]);
    assert_eq!(
        found.query()["stats"],
        json!([{ "type": "and", "filters": [] }])
    );
    Ok(())
}

#[test]
fn reads_advanced_format_and_explicit_rarity_and_has_no_crafting_base() -> TestResult {
    let advanced = "Item Class: Viscera\nRarity: Normal\nGreater Scorched Arm\n--------\n\
                    Upper Limb\n--------\nItem Level: 83\n--------\n\
                    { Implicit Modifier — Damage, Elemental, Fire, Ailment }\n\
                    Ignites you inflict deal Damage 10(10-15)% Faster (implicit)\n--------\n\
                    Take this to the Wickerman in a town or hideout to attach it.";
    let found = check_text(Game::Poe1, advanced)?;
    assert_eq!(found, check(Game::Poe1, "viscera_greater")?);
    assert_eq!(check_with(Game::Poe1, advanced, PriceCheck::of_base)?, None);
    Ok(())
}

#[test]
fn a_known_viscera_base_is_recognized_and_an_unknown_one_is_new() -> TestResult {
    let folder = DesktopFixture::new("viscera_known")?;
    let sessions = sessions(&folder);
    for (name, is_new) in [
        ("Greater Scorched Arm", false),
        ("Lesser Scorched Arm", false),
        ("Coven Queen's Crown", false),
        ("Greater Future Limb", true),
    ] {
        let text = format!("Item Class: Viscera\n{name}\n--------\nUpper Limb\n--------\n");
        let item = sessions
            .read_game_item(Game::Poe1, &text)
            .ok_or("not an item")?;
        assert_eq!(
            sessions.lacks_game_item(Game::Poe1, &item),
            is_new,
            "{name}"
        );
    }
    let greater = sessions
        .read_game_item(
            Game::Poe1,
            "Item Class: Viscera\nGreater Scorched Arm\n--------\nUpper Limb\n--------\n",
        )
        .ok_or("not an item")?;
    assert!(sessions.game_item_art(Game::Poe1, &greater).is_some());
    assert!(sessions.item_entry(Game::Poe1, &greater)?.is_some());
    Ok(())
}
