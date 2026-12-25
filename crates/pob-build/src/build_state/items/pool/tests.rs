//! Unit tests for non-mutating item equip previews and unequipped item/jewel pool CRUD.

use pob_core::Game;
use pob_data_gen::game_data::GameDataBundle;
use serde_json::json;

use crate::build_state::items::new_raw_item;
use crate::tests::edit::{doc, state_with};
use crate::{BuildError, BuildState, compatible_item_slots};

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// Sockets jewel `jewel_id` into allocated node 5.
fn socket_at_node_5(state: &mut BuildState, jewel_id: u32) -> TestResult {
    state.set_tree_jewel(5, Some(jewel_id))?;
    assert_eq!(doc(state)?.specs[0].sockets.get(&5), Some(&jewel_id));
    Ok(())
}

/// Saves `text` over build item `item_id` through the display item, as the Items tab does.
fn save_item_text(state: &mut BuildState, item_id: u32, text: &str) -> Result<u32, BuildError> {
    state.open_build_item(item_id)?;
    state.set_display_item_text(text)?;
    state.save_display_item()
}

const POOL_BUILD_XML: &str = r#"<PathOfBuilding>
<Build level="72" className="Marauder"/>
<Tree activeSpec="1"><Spec classId="1" nodes="1,5"/></Tree>
<Items activeItemSet="1">
  <Item id="1">Rarity: RARE
Iron Band
Coral Ring
+20 to maximum Life</Item>
  <ItemSet id="1">
    <Slot name="Ring 1" itemId="1" active="true"/>
  </ItemSet>
</Items>
</PathOfBuilding>"#;

#[test]
fn add_update_delete_pool_items_and_jewels_with_undo_redo() -> TestResult {
    let mut state = state_with(POOL_BUILD_XML)?;

    let jewel_id = state.add_item("Rarity: RARE\nBrood Eye\nCobalt Jewel\n+15 to Strength")?;
    assert_eq!(jewel_id, 2);
    assert_eq!(doc(&state)?.items.len(), 2);
    assert_eq!(doc(&state)?.item_sets[0].slots.len(), 1);

    // Socket the newly created jewel into allocated node 5, then update it in place.
    socket_at_node_5(&mut state, jewel_id)?;
    save_item_text(
        &mut state,
        jewel_id,
        "Rarity: RARE\nBrood Eye\nCobalt Jewel\n+25 to Strength\n+10 to maximum Life",
    )?;
    assert!(doc(&state)?.items[1].text.contains("+25 to Strength"));
    assert_eq!(doc(&state)?.specs[0].sockets.get(&5), Some(&jewel_id));

    // Deleting the socketed jewel removes the item and clears its tree socket.
    state.delete_item(jewel_id)?;
    assert_eq!(doc(&state)?.items.len(), 1);
    assert!(!doc(&state)?.specs[0].sockets.contains_key(&5));

    // Undo restores both the jewel and its socket assignment; redo deletes it again.
    state.undo()?;
    assert_eq!(doc(&state)?.items.len(), 2);
    assert_eq!(doc(&state)?.specs[0].sockets.get(&5), Some(&jewel_id));
    state.redo()?;
    assert_eq!(doc(&state)?.items.len(), 1);
    assert!(!doc(&state)?.specs[0].sockets.contains_key(&5));
    Ok(())
}

#[test]
fn delete_equipped_item_clears_slot_and_validates_errors() -> TestResult {
    let mut state = state_with(POOL_BUILD_XML)?;

    state.delete_item(1)?;
    assert_eq!(doc(&state)?.items, [] as [pob_core::build_xml::RawItem; 0]);
    assert_eq!(doc(&state)?.item_sets[0].slots[0].item_id, 0);
    assert!(!doc(&state)?.item_sets[0].slots[0].active);

    state.undo()?;
    assert_eq!(doc(&state)?.items.len(), 1);
    assert_eq!(doc(&state)?.item_sets[0].slots[0].item_id, 1);
    assert!(doc(&state)?.item_sets[0].slots[0].active);

    assert!(matches!(
        state.add_item("   "),
        Err(BuildError::InvalidInput(_))
    ));
    assert!(matches!(
        state.open_build_item(99),
        Err(BuildError::NotFound(_))
    ));
    state.open_build_item(1)?;
    assert!(matches!(
        state.set_display_item_text("   "),
        Err(BuildError::InvalidInput(_))
    ));
    assert!(matches!(
        state.delete_item(99),
        Err(BuildError::NotFound(_))
    ));
    Ok(())
}

#[test]
fn several_items_are_deleted_as_one_undo_step() -> TestResult {
    let mut state = state_with(POOL_BUILD_XML)?;
    let added = state.add_item("Rarity: NORMAL\nIron Ring")?;

    assert!(state.delete_items(&[added, 99]).is_err());
    assert_eq!(doc(&state)?.items.len(), 2);

    state.delete_items(&[1, added])?;
    assert_eq!(doc(&state)?.items, [] as [pob_core::build_xml::RawItem; 0]);
    assert_eq!(doc(&state)?.item_sets[0].slots[0].item_id, 0);

    state.undo()?;
    assert_eq!(doc(&state)?.items.len(), 2);
    Ok(())
}

#[test]
fn saved_non_jewel_text_unsockets_the_item() -> TestResult {
    let mut state = state_with(POOL_BUILD_XML)?;
    let jewel_id = state.add_item("Rarity: RARE\nBrood Eye\nCobalt Jewel\n+15 to Strength")?;
    socket_at_node_5(&mut state, jewel_id)?;
    save_item_text(
        &mut state,
        jewel_id,
        "Rarity: RARE\nIron Band\nSteel Ring\n+15 to Strength",
    )?;
    assert!(
        !doc(&state)?.specs[0].sockets.contains_key(&5),
        "non-jewel text must clear tree jewel socket references"
    );
    Ok(())
}

#[test]
fn delete_item_clears_inactive_item_set_and_second_spec_sockets() -> TestResult {
    let xml = r#"<PathOfBuilding>
<Build level="72" className="Marauder"/>
<Tree activeSpec="1">
  <Spec classId="1" nodes="1,5"><Sockets><Socket nodeId="5" itemId="2"/></Sockets></Spec>
  <Spec classId="1" nodes="1,5"><Sockets><Socket nodeId="5" itemId="2"/></Sockets></Spec>
</Tree>
<Items activeItemSet="1">
  <Item id="1">Rarity: RARE
Viper Cord
Heavy Belt
+25 to maximum Life</Item>
  <Item id="2">Rarity: RARE
Mind Shard
Viridian Jewel
+12 to Dexterity</Item>
  <ItemSet id="1"><Slot name="Belt" itemId="1" active="true"/></ItemSet>
  <ItemSet id="2"><Slot name="Belt" itemId="1" active="true"/></ItemSet>
</Items>
</PathOfBuilding>"#;
    let mut state = state_with(xml)?;

    state.delete_item(1)?;
    assert_eq!(doc(&state)?.item_sets[0].slots[0].item_id, 0);
    assert_eq!(doc(&state)?.item_sets[1].slots[0].item_id, 0);
    assert!(!doc(&state)?.item_sets[1].slots[0].active);

    state.delete_item(2)?;
    assert!(!doc(&state)?.specs[0].sockets.contains_key(&5));
    assert!(!doc(&state)?.specs[1].sockets.contains_key(&5));

    state.undo()?;
    assert_eq!(doc(&state)?.specs[0].sockets.get(&5), Some(&2));
    assert_eq!(doc(&state)?.specs[1].sockets.get(&5), Some(&2));
    Ok(())
}

#[test]
fn duplicate_and_equip_pool_item_preserve_id_selection_and_history() -> TestResult {
    let xml = POOL_BUILD_XML.replace(
        "<Item id=\"1\">",
        "<Item id=\"1\" variantAlt=\"2\"><ModRange id=\"1\" range=\"0.25\"/>",
    );
    let mut state = state_with(&xml)?;
    let original = doc(&state)?.clone();
    assert!(matches!(
        state.equip_pool_item(1, "Charm 1"),
        Err(BuildError::InvalidInput(_))
    ));
    assert!(matches!(
        state.equip_pool_item(9, "Ring 2"),
        Err(BuildError::NotFound(_))
    ));
    assert!(!state.can_undo());

    let copy_id = state.add_item_copy(&original.items[0])?;
    assert_eq!(copy_id, 2);
    let mut expected = original.items[0].clone();
    expected.id = copy_id;
    assert_eq!(doc(&state)?.items[1], expected);

    state.equip_pool_item(copy_id, " Ring 2 ")?;
    let equipped = doc(&state)?.clone();
    assert_eq!(equipped.items, [original.items[0].clone(), expected]);
    let slot = &equipped.item_sets[0].slots[1];
    assert_eq!(
        (slot.name.as_str(), slot.item_id, slot.active),
        ("Ring 2", copy_id, true)
    );
    state.undo()?;
    assert_eq!(doc(&state)?.item_sets, original.item_sets);
    state.undo()?;
    assert_eq!(doc(&state)?, &original);
    state.redo()?;
    state.redo()?;
    assert_eq!(doc(&state)?, &equipped);
    Ok(())
}

#[test]
fn equip_pool_item_rejects_incompatible_slots_and_reports_compatible_slots() -> TestResult {
    let mut state = state_with(POOL_BUILD_XML)?;
    state.load_game_data(crate::tests::game_data_with_bases(Game::Poe1)?);
    let body_id = state.add_item("Rarity: RARE\nIron Shell\nAstral Plate\n+60 to maximum Life")?;
    let flask_id = state.add_item("Rarity: MAGIC\nGranite Flask\n+1500 to Armour")?;
    let jewel_id = state.add_item("Rarity: RARE\nEye\nCobalt Jewel\n+12 to Intelligence")?;

    let items = &doc(&state)?.items;
    let poe1_data = state.game_data(Game::Poe1).map(|game_data| &game_data.data);
    assert_eq!(
        compatible_item_slots(Game::Poe1, &items[1], poe1_data),
        ["Body Armour"]
    );
    assert_eq!(
        compatible_item_slots(Game::Poe1, &items[2], poe1_data),
        ["Flask 1", "Flask 2", "Flask 3", "Flask 4", "Flask 5"]
    );
    assert_eq!(
        compatible_item_slots(Game::Poe1, &items[3], poe1_data),
        [] as [String; 0]
    );

    assert!(matches!(
        state.equip_pool_item(body_id, "Ring 1"),
        Err(BuildError::InvalidInput(_))
    ));
    assert!(matches!(
        state.equip_pool_item(flask_id, "Weapon 1"),
        Err(BuildError::InvalidInput(_))
    ));
    assert!(matches!(
        state.equip_pool_item(jewel_id, "Ring 2"),
        Err(BuildError::InvalidInput(_))
    ));
    state.equip_pool_item(body_id, "Body Armour")?;
    state.equip_pool_item(flask_id, "Flask 1")?;

    // The weapon types come from the game data. A `PoE` 2 sceptre has no weapon type, but its
    // `onehand` tag lets the main hand take it, as upstream.
    let base = |name: &str, item_type: &str, tags: &[&str]| {
        json!({"name": name, "item_type": item_type, "tags": tags, "implicit_mod_types": [],
            "req_level": 0, "req_str": 0, "req_dex": 0, "req_int": 0, "hidden": false,
            "granted_skills_have_no_reservation": false})
    };
    let mut game_data = crate::tests::game_data(Game::Poe2)?;
    game_data.data = serde_json::from_value(pob_fixtures::complete_game_data(json!({
        "game": "poe2", "upstream_commit": "test",
        "bases": [base("Rattling Sceptre", "Sceptre", &["onehand"]),
            base("Long Quarterstaff", "Quarterstaff", &["twohand"]),
            base("Feral Talisman", "Talisman", &["twohand"])]
    })))?;
    let mut poe2 = BuildState::new();
    poe2.load_game_data(game_data);
    poe2.import_build(
        "<PathOfBuilding2><Build level=\"40\" className=\"Sorceress\"/><Tree activeSpec=\"1\">\
         <Spec treeVersion=\"0_5\" classId=\"1\" nodes=\"1\"/></Tree></PathOfBuilding2>",
    )?;
    let scepter_id = poe2.add_item("Rarity: RARE\nRattling Sceptre\n+20 to Spirit")?;
    let qstaff_id = poe2.add_item("Rarity: RARE\nLong Quarterstaff\n+20 to Strength")?;
    let talisman_id = poe2.add_item("Rarity: RARE\nFeral Talisman\n+20 to Strength")?;
    let poe2_items = &doc(&poe2)?.items;
    let data = poe2.game_data(Game::Poe2).map(|game_data| &game_data.data);
    assert_eq!(
        compatible_item_slots(Game::Poe2, &poe2_items[0], data),
        [
            "Weapon 1",
            "Weapon 2",
            "Weapon 1 Swap",
            "Weapon 2 Swap",
            "Weapon 1 Set 3",
            "Weapon 2 Set 3"
        ]
    );
    assert_eq!(
        compatible_item_slots(Game::Poe2, &poe2_items[1], data),
        ["Weapon 1", "Weapon 1 Swap", "Weapon 1 Set 3"]
    );
    assert_eq!(
        compatible_item_slots(Game::Poe2, &poe2_items[2], data),
        ["Weapon 1", "Weapon 1 Swap", "Weapon 1 Set 3"]
    );
    assert!(matches!(
        poe2.equip_pool_item(talisman_id, "Amulet"),
        Err(BuildError::InvalidInput(_))
    ));
    poe2.equip_pool_item(scepter_id, "Weapon 1")?;
    poe2.equip_pool_item(scepter_id, "Weapon 2")?;
    poe2.equip_pool_item(qstaff_id, "Weapon 1")?;
    Ok(())
}

fn base(name: &str, item_type: &str, sub_type: Option<&str>, tags: &[&str]) -> serde_json::Value {
    json!({ "name": name, "item_type": item_type, "sub_type": sub_type, "tags": tags,
        "req_level": 0, "req_str": 0, "req_dex": 0, "req_int": 0, "hidden": false,
        "granted_skills_have_no_reservation": false, "implicit_mod_types": [] })
}

#[test]
fn limbs_and_viscera_fit_the_slot_of_their_base() -> TestResult {
    let data = |game: Game, base: serde_json::Value| {
        serde_json::from_value(pob_fixtures::complete_game_data(json!({
            "game": game, "upstream_commit": "test", "bases": [base]
        })))
    };
    let slots = |game, name: &str, data: &GameDataBundle| {
        let item = new_raw_item(1, &format!("Rarity: NORMAL\n{name}"));
        compatible_item_slots(game, &item, Some(data))
    };
    let arm = base(
        "Guarding Arm",
        "Transcendent Limb",
        Some("Transcendent Arm"),
        &[],
    );
    assert_eq!(
        slots(Game::Poe2, "Guarding Arm", &data(Game::Poe2, arm)?),
        ["Arm 1", "Arm 2"]
    );
    let head = base("Severed Rhoa Head", "Viscera", None, &["viscera_head"]);
    assert_eq!(
        slots(Game::Poe1, "Severed Rhoa Head", &data(Game::Poe1, head)?),
        ["Head"]
    );
    let trap = base(
        "Basket Trap",
        "Trap",
        None,
        &["weapon", "two_hand_weapon", "trap"],
    );
    assert_eq!(
        slots(Game::Poe2, "Basket Trap", &data(Game::Poe2, trap)?),
        ["Weapon 1", "Weapon 1 Swap", "Weapon 1 Set 3"]
    );
    let coin = base("Prospero's Coin", "Prospero's Coin", None, &["default"]);
    assert_eq!(
        slots(Game::Poe2, "Prospero's Coin", &data(Game::Poe2, coin)?),
        ["Prospero's Coin 1", "Prospero's Coin 2"]
    );
    let anemic = base("Anemic Flask", "Flask", Some("Mana"), &["flask"]);
    assert_eq!(
        slots(Game::Poe2, "Anemic Flask", &data(Game::Poe2, anemic)?),
        ["Flask 2"]
    );
    let life_flask = base("Ultimate Life Flask", "Flask", Some("Life"), &["flask"]);
    assert_eq!(
        slots(
            Game::Poe2,
            "Ultimate Life Flask",
            &data(Game::Poe2, life_flask)?
        ),
        ["Flask 1"]
    );
    Ok(())
}

#[test]
fn poe2_item_flag_check_ignores_disabled_lines() -> TestResult {
    let gd = crate::tests::game_data(Game::Poe2)?;
    let parser = gd.poe2_parser()?;
    let active = new_raw_item(
        1,
        "Rarity: UNIQUE\nTest Belt\nHeavy Belt\nImplicits: 0\nHas no Attribute Requirements",
    );
    assert!(super::slot_fit::poe2_item_has_flag(
        &active,
        &gd.data,
        parser,
        "NoAttributeRequirements"
    ));
    let disabled = new_raw_item(
        2,
        "Rarity: UNIQUE\nTest Belt\nHeavy Belt\nImplicits: 0\n{disabled}Has no Attribute Requirements",
    );
    assert!(!super::slot_fit::poe2_item_has_flag(
        &disabled,
        &gd.data,
        parser,
        "NoAttributeRequirements"
    ));
    Ok(())
}

#[test]
fn waistgate_allows_poe2_life_and_mana_flasks_in_either_slot() -> TestResult {
    let mut gd = crate::tests::game_data(Game::Poe2)?;
    gd.data = serde_json::from_value(pob_fixtures::complete_game_data(json!({
        "game": "poe2", "upstream_commit": "test",
        "bases": [
            base("Heavy Belt", "Belt", None, &["belt"]),
            base("Ultimate Life Flask", "Flask", Some("Life"), &["flask"]),
            base("Ultimate Mana Flask", "Flask", Some("Mana"), &["flask"]),
            base("Anemic Flask", "Flask", Some("Mana"), &["flask"]),
        ]
    })))?;
    let mut state = BuildState::new();
    state.load_game_data(gd);
    state.import_build(
        "<PathOfBuilding2><Build level=\"60\" className=\"Warrior\"/>\
         <Tree activeSpec=\"1\"><Spec treeVersion=\"0_5\" classId=\"1\" nodes=\"1\"/></Tree>\
         </PathOfBuilding2>",
    )?;
    let life_id = state.add_item("Rarity: NORMAL\nUltimate Life Flask")?;
    let mana_id = state.add_item("Rarity: NORMAL\nUltimate Mana Flask")?;
    let anemic_id = state.add_item("Rarity: UNIQUE\nCradle of Blood\nAnemic Flask")?;
    let belt_id = state.add_item(
        "Rarity: UNIQUE\nWaistgate\nHeavy Belt\nImplicits: 0\n\
         Life and Mana Flasks can be equipped in either slot",
    )?;

    assert!(state.equip_pool_item(life_id, "Flask 2").is_err());
    assert!(state.equip_pool_item(mana_id, "Flask 1").is_err());
    assert!(state.equip_pool_item(anemic_id, "Flask 1").is_err());

    state.equip_pool_item(belt_id, "Belt")?;
    state.equip_pool_item(life_id, "Flask 2")?;
    state.equip_pool_item(mana_id, "Flask 1")?;
    state.equip_pool_item(anemic_id, "Flask 1")?;

    // Without the belt, the slots lose the flasks that they do not take.
    state.unequip_slot("Belt")?;
    let flasks: Vec<_> = doc(&state)?.item_sets[0]
        .slots
        .iter()
        .filter(|slot| slot.name.starts_with("Flask") && slot.item_id != 0)
        .collect();
    assert!(flasks.is_empty(), "{flasks:?}");
    Ok(())
}
