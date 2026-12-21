//! Slot availability for equipment edits.

use pob_core::Game;

use crate::BuildError;
use crate::tests::edit::{doc, state_with};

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
        Err(BuildError::InvalidInput(_))
    ));
    assert!(matches!(
        state.equip_pool_item(id, "Graft 1"),
        Err(BuildError::InvalidInput(_))
    ));
    assert_eq!(doc(&state)?, &before);

    let output = crate::UnifiedCalcOutput::empty(Game::Poe1);
    let slots = super::equipment_slots(&before, None, &output);
    assert!(slots.iter().any(|slot| slot == "Head"));
    assert!(!slots.iter().any(|slot| slot == "Graft 1"));
    Ok(())
}

#[test]
fn a_poe2_socket_restriction_takes_only_the_named_jewel_base()
-> Result<(), Box<dyn std::error::Error>> {
    let mut state = state_with(
        r#"<PathOfBuilding2><Build className="Warrior" level="70"/>
        <Tree activeSpec="1"><Spec classId="1" nodes="1" treeVersion="0_5"/></Tree>
        <Items><Item id="1">Rarity: UNIQUE
Test Ring
Gold Ring
Sockets: J
You can only Socket Ruby Jewels in this item</Item><ItemSet id="1"><Slot name="Ring 1" itemId="1"/></ItemSet></Items>
        </PathOfBuilding2>"#,
    )?;
    let sapphire = state.add_item("Rarity: RARE\nTest Jewel\nSapphire\n+5 to Intelligence")?;
    let ruby = state.add_item("Rarity: RARE\nTest Jewel\nRuby\n+5 to Strength")?;
    assert!(matches!(
        state.equip_pool_item(sapphire, "Ring 1 Jewel Socket 1"),
        Err(BuildError::InvalidInput(_))
    ));
    state.equip_pool_item(ruby, "Ring 1 Jewel Socket 1")?;
    Ok(())
}

#[test]
fn poe2_charm_slots_above_three_require_capacity() -> crate::tests::TestResult {
    let doc =
        pob_core::build_xml::BuildDocument::parse("<PathOfBuilding2><Build/></PathOfBuilding2>")?;
    let mut output = crate::UnifiedCalcOutput::empty(Game::Poe2);
    let has_slot = |output: &crate::UnifiedCalcOutput, name: &str| {
        super::equipment_slots(&doc, None, output)
            .iter()
            .any(|slot| slot == name)
    };
    assert!(has_slot(&output, "Charm 3"));
    assert!(!has_slot(&output, "Charm 4"));
    output.stats.insert("CharmLimit".to_owned(), 5.0);
    assert!(has_slot(&output, "Charm 5"));
    assert!(!has_slot(&output, "Charm 6"));
    Ok(())
}
