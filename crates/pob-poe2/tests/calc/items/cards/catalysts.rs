//! The catalyst of an item card: the `PoE` 2 catalysts of the game data name the quality lines of
//! in-game item text.

use pob_core::build_xml::RawItem;
use pob_data_gen::game_data::GameDataBundle;
use serde_json::json;

use crate::common::standard_constants;
use crate::item_card;
use crate::items::augments::charms_and_runes::{plain_base, rune_data};

#[test]
fn the_card_names_the_catalyst_of_an_in_game_quality_line() -> Result<(), String> {
    let bases = json!([plain_base("Test Ring", "Ring", &["ring"])]);
    let data: GameDataBundle =
        serde_json::from_value(rune_data(&bases, &[])).map_err(|err| err.to_string())?;
    let constants = standard_constants()?;
    for (line, name) in [
        ("Quality (Defence Modifiers): +20% (augmented)", "Carapace"),
        ("Quality (Life Modifiers): +12% (augmented)", "Flesh"),
    ] {
        let raw = RawItem {
            text: format!(
                "Item Class: Rings\nRarity: Rare\nDoom Loop\nTest Ring\n--------\n{line}\n\
                 --------\nItem Level: 84"
            ),
            ..RawItem::default()
        };
        let card = item_card(&raw, &data, &constants, 1);
        assert_eq!(card.catalyst.as_deref(), Some(name), "{line}");
    }
    Ok(())
}
