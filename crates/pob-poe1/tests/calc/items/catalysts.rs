//! The catalyst of an item card: the `PoE` 1 catalysts of the game data name the quality lines of
//! in-game item text.

use pob_core::build_xml::RawItem;
use pob_poe1::calc::item_card;
use pob_poe1::item::ItemBases;

use crate::calc::fixtures::START_NODE;
use crate::{TestResult, constants, data, tree};

#[test]
fn the_card_names_the_catalyst_of_an_in_game_quality_line() -> TestResult {
    let bundle = data()?;
    let (tree, constants) = (tree(&[START_NODE])?, constants()?);
    for (line, name) in [
        ("Quality (Defence Modifiers): +20% (augmented)", "Tempering"),
        (
            "Quality (Elemental Damage Modifiers): +15% (augmented)",
            "Turbulent",
        ),
    ] {
        let raw = RawItem {
            id: 1,
            text: format!(
                "Item Class: Rings\nRarity: Rare\nDoom Loop\nSteel Ring\n--------\n{line}\n\
                 --------\nItem Level: 84"
            ),
            ..RawItem::default()
        };
        let card = item_card(
            &raw,
            &bundle,
            &ItemBases::from_bundle(&bundle),
            (&tree, &constants),
            crate::parser(),
            false,
        );
        assert_eq!(card.catalyst.as_deref(), Some(name), "{line}");
    }
    Ok(())
}
