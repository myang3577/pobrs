//! The flavour text of item cards: unique items, the Grand Spectrum bases, and Transcendent Limbs.

use pob_core::build_xml::RawItem;
use pob_data_gen::game_data::GameDataBundle;
use pob_poe2::calc::item_card;
use serde_json::json;

use crate::common::standard_constants;
use crate::items::augments::charms_and_runes::plain_base;

/// Game data with the jewel bases, a limb base, and their flavour text.
fn bundle() -> Result<GameDataBundle, String> {
    let flavour =
        |id: &str, name: &str, text: &str| json!({"id": id, "name": name, "text": [text]});
    let tables = json!({
        "game": "poe2", "upstream_commit": "t",
        "bases": [
            plain_base("Ruby", "Jewel", &["jewel"]),
            plain_base("Sapphire", "Jewel", &["jewel"]),
            plain_base("Combat Arm", "Transcendent Limb", &[]),
        ],
        "flavour_text": [
            flavour("FourUniqueJewel1", "Grand Spectrum", "Ruby text"),
            flavour("FourUniqueJewel3", "Grand Spectrum", "Sapphire text"),
            flavour("FourUniqueJewel9", "From Nothing", "Nothing text"),
            flavour("VaalLimbReplacements", "Transcendent Limb", "Limb text"),
        ],
    });
    serde_json::from_value(pob_fixtures::complete_game_data(tables)).map_err(|err| err.to_string())
}

fn flavour_of(text: &str) -> Result<Vec<String>, String> {
    let raw = RawItem {
        text: text.to_owned(),
        ..RawItem::default()
    };
    Ok(item_card(&raw, &bundle()?, &standard_constants()?, 1).flavour)
}

#[test]
fn a_unique_card_shows_the_flavour_text_of_its_name() -> Result<(), String> {
    let unique = "Rarity: UNIQUE\nFrom Nothing\nSapphire\n+10 to Intelligence";
    assert_eq!(flavour_of(unique)?, ["Nothing text"]);
    let rare = unique.replace("Rarity: UNIQUE", "Rarity: RARE");
    assert_eq!(flavour_of(&rare)?, Vec::<String>::new());
    Ok(())
}

#[test]
fn a_grand_spectrum_card_shows_the_flavour_text_of_its_base() -> Result<(), String> {
    let jewel = |base: &str| format!("Rarity: UNIQUE\nGrand Spectrum\n{base}\nLimited to: 3");
    assert_eq!(flavour_of(&jewel("Ruby"))?, ["Ruby text"]);
    assert_eq!(flavour_of(&jewel("Sapphire"))?, ["Sapphire text"]);
    Ok(())
}

#[test]
fn a_transcendent_limb_of_any_rarity_shows_the_limb_flavour_text() -> Result<(), String> {
    assert_eq!(flavour_of("Rarity: NORMAL\nCombat Arm")?, ["Limb text"]);
    Ok(())
}
