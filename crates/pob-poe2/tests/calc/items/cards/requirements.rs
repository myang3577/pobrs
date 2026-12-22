//! Item-card requirements: the lowest attribute that a class starts with.

use pob_core::build_xml::RawItem;
use pob_data_gen::constants::{CharacterClasses, Poe2Constants};
use pob_poe2::calc::item_card;
use serde_json::json;

use crate::common::standard_constants;
use crate::items::augments::charms_and_runes::{plain_base, rune_data};

#[test]
fn the_lowest_class_attribute_comes_from_the_characters_table() -> Result<(), String> {
    let bases = json!([plain_base("Test Ring", "Ring", &["ring"])]);
    let data = serde_json::from_value(rune_data(&bases, &[])).map_err(|err| err.to_string())?;
    let raw = RawItem {
        text: "Rarity: NORMAL\nTest Ring".to_owned(),
        ..RawItem::default()
    };
    let mut constants = standard_constants()?;
    let class_attribute = |constants: &Poe2Constants| {
        item_card(&raw, &data, constants, 1)
            .requirements
            .class_attribute
    };
    // The classes of the client start with at least 7 of each attribute.
    assert_eq!(class_attribute(&constants), 7.0);
    let mut warrior = constants.characters.get(6).cloned().ok_or("no Warrior")?;
    (
        warrior.base_strength,
        warrior.base_dexterity,
        warrior.base_intelligence,
    ) = (30, 20, 10);
    constants.characters = CharacterClasses::try_from(vec![warrior])?;
    assert_eq!(class_attribute(&constants), 10.0);
    Ok(())
}
