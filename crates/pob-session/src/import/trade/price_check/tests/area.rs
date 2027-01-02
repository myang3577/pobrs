//! Tests for the items that open an area.

use pob_core::Game;
use serde_json::json;

use super::{TestResult, check_text, summary};

/// The first `count` filters of the item `text`.
fn filters(
    game: Game,
    text: &str,
    count: usize,
) -> Result<Vec<String>, Box<dyn std::error::Error>> {
    let filters = summary(&check_text(game, text)?)["filters"].clone();
    let mut filters: Vec<String> = serde_json::from_value(filters)?;
    filters.truncate(count);
    Ok(filters)
}

#[test]
fn a_contract_has_its_job_and_a_priceless_target() -> TestResult {
    let text = "Item Class: Contracts\nRarity: Normal\nContract: Bunker\n--------\n\
                Client: Nobody\nHeist Target: Urn of Farrul (Priceless)\nArea Level: 80\n\
                Requires Counter-Thaumaturgy (Level 4) (unmet)\n--------\nItem Level: 80";
    assert_eq!(
        filters(Game::Poe1, text, 9)?,
        [
            "[x] Area level | min 80 | fact",
            "[x] Counter-Thaumaturgy | min 4 | fact",
            "[x] Priceless target | fact",
            "[x] Not corrupted | fact | Unused(\"Vaal Orb\")",
        ]
    );
    let query = check_text(Game::Poe1, text)?.query();
    assert_eq!(query["type"], json!(null), "each contract with the job");
    assert_eq!(
        query["filters"]["heist_filters"]["filters"],
        json!({
            "heist_counter_thaumaturgy": { "min": 4 },
            "heist_objective_value": { "option": "priceless" },
        })
    );
    Ok(())
}

#[test]
fn a_chronicle_has_its_open_rooms() -> TestResult {
    let text = "Item Class: Misc Map Items\nRarity: Currency\nChronicle of Atzoatl\n--------\n\
                Area Level: 76\n--------\nOpen Rooms:\nPassageways\nTreasury (Tier 2)\n\
                Locus of Corruption (Tier 3)\nFactory (Tier 3)\nApex of Atzoatl\n\
                Obstructed Rooms:\nWealth of the Vaal (Tier 3)\n--------\nRight click this item";
    assert_eq!(
        filters(Game::Poe1, text, 9)?,
        [
            "[x] Area level | min 75 | fact",
            "[x] Locus of Corruption (Tier 3)",
            "[ ] Factory (Tier 3)",
            "[x] Apex of Atzoatl",
            "[x] Not corrupted | fact | Unused(\"Vaal Orb\")",
        ]
    );
    let query = check_text(Game::Poe1, text)?.query();
    let room = json!({ "id": "pseudo.pseudo_temple_corruption_room_3", "value": { "option": 1 } });
    assert_eq!(query["stats"][0]["filters"][0], room);
    Ok(())
}

#[test]
fn explosives_open_the_obstructed_rooms_of_a_chronicle() -> TestResult {
    let text = "Item Class: Misc Map Items\nRarity: Currency\nChronicle of Atzoatl\n--------\n\
                Area Level: 83\n--------\nOpen Rooms:\nDemolition Lab (Tier 2)\n\
                Obstructed Rooms:\nHalls\nLocus of Corruption (Tier 3)\n--------\nRight click";
    assert_eq!(
        filters(Game::Poe1, text, 9)?,
        [
            "[x] Area level | min 80 | fact",
            "[x] Locus of Corruption (Tier 3)",
            "[x] Not corrupted | fact | Unused(\"Vaal Orb\")",
        ]
    );
    let query = check_text(Game::Poe1, text)?.query();
    let room = json!({ "id": "pseudo.pseudo_temple_corruption_room_3" });
    assert_eq!(query["stats"][0]["filters"][0], room, "open or obstructed");
    Ok(())
}

#[test]
fn a_tome_below_the_highest_level_is_compared_with_its_own_level() -> TestResult {
    for (level, expected) in [
        (75, "[x] Area level | min 75 | max 75 | fact"),
        (83, "[x] Area level | min 83 | fact"),
    ] {
        let text = format!(
            "Item Class: Misc Map Items\nRarity: Currency\nForbidden Tome\n--------\n\
             Area Level: {level}\n--------\nItem Level: {level}"
        );
        assert_eq!(
            filters(Game::Poe1, &text, 9)?,
            [expected, "[x] Not corrupted | fact | Unused(\"Vaal Orb\")"]
        );
    }
    Ok(())
}

#[test]
fn a_logbook_with_two_factions_selects_none() -> TestResult {
    let text = "Item Class: Expedition Logbooks\nRarity: Rare\nExpedition Logbook\n--------\n\
                Area Level: 84\n--------\nItem Level: 84\n--------\nBluffs\n\
                Knights of the Sun\nArea contains 10% increased number of Remnants (implicit)\n\
                --------\nVolcanic Island\nBlack Scythe Mercenaries\n\
                34% increased Explosive Radius (implicit)";
    assert_eq!(
        filters(Game::Poe1, text, 3)?,
        [
            "[x] Area level | min 83 | fact",
            "[ ] Knights of the Sun",
            "[ ] Black Scythe Mercenaries",
        ]
    );
    assert_eq!(check_text(Game::Poe1, text)?.unknown, [] as [String; 0]);
    Ok(())
}

#[test]
fn a_logbook_of_poe2_gets_the_price_of_the_exchange() -> TestResult {
    let text = "Item Class: Expedition Logbooks\nRarity: Currency\nExpedition Logbook\n\
                --------\nArea Level: 80\n--------\nItem Level: 80";
    let check = check_text(Game::Poe2, text)?;
    assert_eq!(check.kind, super::super::PriceItemKind::Named);
    Ok(())
}
