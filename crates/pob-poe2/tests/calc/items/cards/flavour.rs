//! The flavour text of item cards: unique items, the Grand Spectrum bases, and Transcendent Limbs.
//! The origin of the flavour text prefixes the item type line.

use pob_core::build_xml::RawItem;
use pob_core::item::card::ItemCard;
use pob_data_gen::game_data::GameDataBundle;
use pob_poe2::calc::item_card;
use serde_json::json;

use crate::common::builders::weapon_base;
use crate::common::standard_constants;
use crate::items::augments::charms_and_runes::plain_base;

/// Game data with jewel, limb, body armour, and weapon bases, and their flavour text.
fn bundle() -> Result<GameDataBundle, String> {
    let flavour =
        |id: &str, name: &str, text: &str| json!({"id": id, "name": name, "text": [text]});
    let origin = |id: &str, name: &str, origin: &str| json!({"id": id, "name": name, "origin": origin, "text": [name]});
    let tables = json!({
        "game": "poe2", "upstream_commit": "t",
        "bases": [
            plain_base("Ruby", "Jewel", &["jewel"]),
            plain_base("Sapphire", "Jewel", &["jewel"]),
            plain_base("Combat Arm", "Transcendent Limb", &[]),
            plain_base("Rusted Cuirass", "Body Armour", &[]),
            weapon_base("Ashen Staff", "Staff", 10.0, 10.0, 1.4, None),
            weapon_base("Rusted Spear", "Spear", 10.0, 5.0, 1.5, None),
        ],
        "flavour_text": [
            flavour("FourUniqueJewel1", "Grand Spectrum", "Ruby text"),
            flavour("FourUniqueJewel3", "Grand Spectrum", "Sapphire text"),
            flavour("FourUniqueJewel9", "From Nothing", "Nothing text"),
            flavour("VaalLimbReplacements", "Transcendent Limb", "Limb text"),
            origin("FourUniqueBodyStr2", "Blackbraid", "Ezomyte"),
            origin("FourUniqueBodyStr8", "Greed's Embrace", "Vaal"),
        ],
    });
    serde_json::from_value(pob_fixtures::complete_game_data(tables)).map_err(|err| err.to_string())
}

fn card_of(text: &str) -> Result<ItemCard, String> {
    let raw = RawItem {
        text: text.to_owned(),
        ..RawItem::default()
    };
    Ok(item_card(&raw, &bundle()?, &standard_constants()?, 1))
}

fn flavour_of(text: &str) -> Result<Vec<String>, String> {
    Ok(card_of(text)?.flavour)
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

#[test]
fn the_origin_of_the_flavour_text_prefixes_the_type_line() -> Result<(), String> {
    let armour = card_of("Rarity: UNIQUE\nBlackbraid\nRusted Cuirass")?;
    assert_eq!(armour.type_line.as_deref(), Some("Ezomyte Body Armour"));
    assert_eq!(armour.badge_markers, Vec::<String>::new());
    let rare = card_of("Rarity: RARE\nDoom Shell\nRusted Cuirass")?;
    assert_eq!(rare.type_line.as_deref(), Some("Body Armour"));
    Ok(())
}

#[test]
fn a_weapon_type_line_has_the_weapon_type_label() -> Result<(), String> {
    let spear = card_of("Rarity: NORMAL\nRusted Spear")?;
    assert_eq!(spear.type_line.as_deref(), Some("Spear"));
    let staff = card_of("Rarity: NORMAL\nAshen Staff")?;
    assert_eq!(staff.type_line.as_deref(), Some("Quarterstaff"));
    Ok(())
}

#[test]
fn a_vaal_origin_makes_the_item_mutated() -> Result<(), String> {
    let staff = card_of("Rarity: UNIQUE\nGreed's Embrace\nAshen Staff")?;
    assert_eq!(staff.type_line.as_deref(), Some("Vaal Quarterstaff"));
    assert_eq!(staff.badge_markers, ["Mutated"]);
    Ok(())
}
