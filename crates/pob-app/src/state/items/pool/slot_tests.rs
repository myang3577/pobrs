//! Slot availability for equipment edits.

use pob_core::Game;

use crate::AppError;
use crate::edit_tests::{doc, state_with};

#[test]
fn equip_cannot_overwrite_a_saved_graft_on_a_wickerman_tree()
-> Result<(), Box<dyn std::error::Error>> {
    let mut state = state_with(
        r#"<PathOfBuilding><Build className="Marauder" level="70"/>
        <Tree><Spec treeVersion="3_30"/></Tree>
        <Items><Item id="1">Rarity: NORMAL
Aegis Tulgraft</Item><ItemSet id="1"><Slot name="Graft 1" itemId="1"/></ItemSet></Items>
        </PathOfBuilding>"#,
    )?;
    let text = "Rarity: NORMAL\nAegis Tulgraft";
    let id = state.add_item(text)?;
    let before = doc(&state)?.clone();
    assert!(matches!(
        state.equip_custom_item("Graft 1", text),
        Err(AppError::InvalidInput(_))
    ));
    assert!(matches!(
        state.equip_pool_item(id, "Graft 1"),
        Err(AppError::InvalidInput(_))
    ));
    assert_eq!(doc(&state)?, &before);

    let output = crate::UnifiedCalcOutput::empty(Game::Poe1);
    let slots = super::equipment_slots(&before, None, &output);
    assert!(slots.iter().any(|slot| slot == "Head"));
    assert!(!slots.iter().any(|slot| slot == "Graft 1"));
    Ok(())
}
