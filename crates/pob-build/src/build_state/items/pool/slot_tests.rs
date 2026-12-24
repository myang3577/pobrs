//! Slot availability for equipment edits.

use pob_core::Game;

use crate::tests::edit::{doc, state_with};
use crate::{BuildError, BuildState};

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

/// The client `base_number_of_weapon_sets` unlocks the slots of set 3.
#[test]
fn poe2_weapon_set_slots_follow_the_client_base_sets() -> crate::tests::TestResult {
    let doc =
        pob_core::build_xml::BuildDocument::parse("<PathOfBuilding2><Build/></PathOfBuilding2>")?;
    let output = crate::UnifiedCalcOutput::empty(Game::Poe2);
    let mut game_data = crate::tests::game_data(Game::Poe2)?;
    let mut slots_of = |base: u32| -> Result<[bool; 2], serde_json::Error> {
        game_data.constants = pob_fixtures::constants_with(
            Game::Poe2,
            serde_json::json!({"character_constants": {"base_number_of_weapon_sets": base}}),
        )?;
        let slots = super::equipment_slots(&doc, Some(&game_data), &output);
        Ok(["Weapon 1 Swap", "Weapon 1 Set 3"].map(|name| {
            let listed = slots.iter().any(|slot| slot == name);
            let accepted = super::slots::check_slot_available(&doc, name, Some(&game_data)).is_ok();
            assert_eq!(listed, accepted, "{name}");
            listed
        }))
    };
    assert_eq!(slots_of(1)?, [false, false]);
    assert_eq!(slots_of(2)?, [true, false]);
    assert_eq!(slots_of(3)?, [true, true]);
    Ok(())
}

#[test]
fn an_item_with_a_new_base_leaves_the_slots_that_refuse_it() -> crate::tests::TestResult {
    let spec = r#"<Spec classId="1" nodes="1,5"><Sockets><Socket nodeId="5" itemId="2"/></Sockets></Spec>"#;
    let set = |id: u32| {
        format!(r#"<ItemSet id="{id}"><Slot name="Ring {id}" itemId="1" active="true"/></ItemSet>"#)
    };
    let xml = format!(
        "<PathOfBuilding><Build className=\"Marauder\"/><Tree activeSpec=\"1\">{spec}{spec}</Tree>\
         <Items activeItemSet=\"1\"><Item id=\"1\">Rarity: NORMAL\nCoral Ring</Item>\
         <Item id=\"2\">Rarity: NORMAL\nCobalt Jewel</Item>{}{}</Items></PathOfBuilding>",
        set(1),
        set(2)
    );
    let mut state = state_with(&xml)?;
    state.load_game_data(crate::tests::game_data_with_bases(Game::Poe1)?);
    let used = |state: &BuildState| -> Result<_, Box<dyn std::error::Error>> {
        let doc = doc(state)?;
        let slots = doc.item_sets.iter().map(|set| set.slots[0].item_id);
        let sockets = doc.specs.iter().map(|spec| spec.sockets.len());
        Ok((slots.collect::<Vec<_>>(), sockets.collect::<Vec<_>>()))
    };

    state.set_item_text(1, "Rarity: MAGIC\nCoral Ring\n+9 to Strength")?;
    state.set_item_text(2, "Rarity: MAGIC\nCobalt Jewel\n+9 to Strength")?;
    assert_eq!(used(&state)?, (vec![1, 1], vec![1, 1]));

    state.set_item_text(1, "Rarity: NORMAL\nAstral Plate")?;
    assert_eq!(used(&state)?, (vec![0, 0], vec![1, 1]));
    assert_eq!(doc(&state)?.active_item_set, 1);
    state.set_item_text(2, "Rarity: NORMAL\nCoral Ring")?;
    assert_eq!(used(&state)?, (vec![0, 0], vec![0, 0]));

    state.undo()?;
    state.undo()?;
    assert_eq!(used(&state)?, (vec![1, 1], vec![1, 1]));
    Ok(())
}
