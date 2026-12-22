//! The flavour text of item cards: unique items, Foulborn uniques, the Grand Spectrum variants, and
//! bases with flavour text.

use pob_core::build_xml::RawItem;
use pob_data_gen::game_data::{FlavourTextDef, GameDataBundle};
use pob_poe1::calc::item_card;
use pob_poe1::item::ItemBases;

use crate::calc::fixtures::START_NODE;
use crate::{TestResult, base_json, constants, data, item, tree};

fn flavour(id: &str, name: &str, text: &str) -> FlavourTextDef {
    FlavourTextDef {
        id: id.to_owned(),
        name: name.to_owned(),
        origin: None,
        text: vec![text.to_owned()],
    }
}

/// Game data with the flavour text of a unique ring and of two Grand Spectrum variants.
fn bundle() -> Result<GameDataBundle, serde_json::Error> {
    let mut bundle = data()?;
    bundle.flavour_text = vec![
        flavour("UniqueRing2", "Kaom's Way", "A token from the sea"),
        flavour(
            "FatedUnique1",
            "Kaom's Way",
            "Kaom guided his Karui across the sea",
        ),
        flavour(
            "UniqueJewel75",
            "Grand Spectrum",
            "A mind that never quiets.",
        ),
        flavour(
            "UniqueJewel165",
            "Grand Spectrum",
            "A wellspring of vitality.",
        ),
    ];
    Ok(bundle)
}

fn flavour_of(
    text: &str,
    bundle: &GameDataBundle,
) -> Result<Vec<String>, Box<dyn std::error::Error>> {
    let raw = RawItem {
        id: 1,
        text: text.to_owned(),
        ..RawItem::default()
    };
    let tree = tree(&[START_NODE])?;
    let card = item_card(
        &raw,
        bundle,
        &ItemBases::from_bundle(bundle),
        (&tree, &constants()?),
        crate::parser(),
        false,
    );
    Ok(card.flavour)
}

fn unique(title: &str, base: &str, lines: &[&str]) -> String {
    format!("Rarity: UNIQUE\n{title}\n{base}\n{}", lines.join("\n"))
}

#[test]
fn a_unique_card_shows_the_first_flavour_text_of_its_name() -> TestResult {
    let bundle = bundle()?;
    let expected = ["A token from the sea".to_owned()];
    let ring = unique("Kaom's Way", "Plate Vest", &["+10 to Strength"]);
    assert_eq!(flavour_of(&ring, &bundle)?, expected);
    let foulborn = unique("Foulborn Kaom's Way", "Plate Vest", &["+10 to Strength"]);
    assert_eq!(flavour_of(&foulborn, &bundle)?, expected);
    let rare = ring.replace("Rarity: UNIQUE", "Rarity: RARE");
    assert_eq!(flavour_of(&rare, &bundle)?, Vec::<String>::new());
    Ok(())
}

#[test]
fn a_grand_spectrum_card_shows_the_flavour_text_of_its_variant() -> TestResult {
    let bundle = bundle()?;
    let jewel = |line: &str| unique("Grand Spectrum", "Plate Vest", &["Limited to: 3", line]);
    let life = jewel("5% increased Maximum Life per Grand Spectrum");
    assert_eq!(flavour_of(&life, &bundle)?, ["A wellspring of vitality."]);
    let crit = jewel("25% increased Critical Strike Chance per Grand Spectrum");
    assert_eq!(flavour_of(&crit, &bundle)?, ["A mind that never quiets."]);
    let missing = jewel("+1 to Minimum Endurance Charges per Grand Spectrum");
    assert_eq!(flavour_of(&missing, &bundle)?, Vec::<String>::new());
    Ok(())
}

#[test]
fn a_base_with_flavour_text_shows_it_on_every_card() -> TestResult {
    let mut talisman = base_json("Black Maw Talisman", "Amulet", &().into(), &().into());
    talisman["flavour_text"] = serde_json::json!(["The First Ones.", "With us."]);
    // A loaded bundle indexes its bases by name, so the base goes into the JSON.
    let mut json = serde_json::to_value(bundle()?)?;
    json["bases"]
        .as_array_mut()
        .ok_or("no bases")?
        .push(talisman);
    let bundle: GameDataBundle = serde_json::from_value(json)?;
    let rare = item("Black Maw Talisman", &["+10 to Strength"]);
    assert_eq!(flavour_of(&rare, &bundle)?, ["The First Ones.", "With us."]);
    let unique = unique("Kaom's Way", "Black Maw Talisman", &["+10 to Strength"]);
    assert_eq!(
        flavour_of(&unique, &bundle)?,
        ["The First Ones.", "With us."]
    );
    Ok(())
}
