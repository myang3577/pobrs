//! Ranking of items by the stat change of equipping each one.

use pob_core::Game;

use crate::edit_tests::{doc, state_with};
use crate::tests::bundle;

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn ring(life: i32) -> String {
    format!("Rarity: UNIQUE\nBand\nGold Ring\nImplicits: 0\n+{life} to maximum Life")
}

#[test]
fn each_item_has_the_change_of_its_best_slot() -> TestResult {
    let mut state = state_with(&format!(
        "<PathOfBuilding><Build level=\"50\" className=\"Marauder\"/>\
         <Tree activeSpec=\"1\"><Spec classId=\"1\" nodes=\"1\"/></Tree>\
         <Items activeItemSet=\"1\"><Item id=\"1\">{}</Item><Item id=\"2\">{}</Item>\
         <ItemSet id=\"1\"><Slot name=\"Ring 1\" itemId=\"1\"/>\
         <Slot name=\"Ring 2\" itemId=\"2\"/></ItemSet></Items></PathOfBuilding>",
        ring(50),
        ring(20)
    ))?;
    state.load_bundle(bundle(Game::Poe1)?);
    let before = doc(&state)?.clone();
    let jewel = "Rarity: RARE\nEye\nCobalt Jewel\n+9 to maximum Life".to_owned();
    let texts = vec![ring(60), ring(10), jewel];
    let rank = |slot| -> Result<_, crate::AppError> {
        state
            .item_ranking_snapshot("Life", texts.clone(), slot)?
            .compute()
    };
    assert_eq!(rank(None)?, [Some(40.0), Some(-10.0), None]);
    assert_eq!(rank(Some("Ring 1"))?, [Some(10.0), Some(-40.0), None]);
    assert_eq!(doc(&state)?, &before);
    assert!(!state.can_undo());
    Ok(())
}
