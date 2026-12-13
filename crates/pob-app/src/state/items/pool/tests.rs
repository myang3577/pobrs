//! Unit tests for non-mutating item equip previews and unequipped item/jewel pool CRUD.

use pob_core::Game;
use pob_data_gen::game_data::GameDataBundle;
use serde_json::json;

use crate::edit_tests::{doc, state_with};
use crate::state::items::new_raw_item;
use crate::{AppError, AppState, compatible_item_slots};

type TestResult = Result<(), Box<dyn std::error::Error>>;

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
fn preview_equip_item_returns_deltas_without_mutating_doc_or_history() -> TestResult {
    let mut state = state_with(POOL_BUILD_XML)?;
    state.load_bundle(crate::tests::bundle(Game::Poe1)?);
    let original_doc = doc(&state)?.clone();

    let preview = state.preview_equip_item(
        "Belt",
        "Rarity: RARE\nTitan Cord\nLeather Belt\n+60 to maximum Life\n+30 to Strength",
    )?;

    assert_eq!(preview.slot, "Belt");
    assert!(
        preview
            .deltas
            .iter()
            .any(|delta| delta.stat == "Life" && delta.delta > 0.0),
        "expected positive Life delta, got {:?}",
        preview.deltas
    );
    assert!(
        preview
            .deltas
            .iter()
            .any(|delta| delta.stat == "Str" && (delta.delta - 30.0).abs() < 1e-6),
        "expected +30 Str delta, got {:?}",
        preview.deltas
    );
    assert_eq!(doc(&state)?, &original_doc);
    assert!(!state.can_undo());
    assert!(!state.can_redo());
    Ok(())
}

#[test]
fn preview_equip_item_reports_ward_and_validates_inputs() -> TestResult {
    let mut state = state_with(POOL_BUILD_XML)?;
    assert!(matches!(
        state.preview_equip_item("Belt", "Rarity: NORMAL\nLeather Belt"),
        Err(AppError::BundleNotLoaded(Game::Poe1))
    ));

    state.load_bundle(crate::tests::bundle(Game::Poe1)?);
    let ward_preview = state.preview_equip_item(
        "Helmet",
        "Rarity: RARE\nRunic Crown\nRunic Crown\nWard: 120\n+50 to Ward",
    )?;
    assert!(
        ward_preview
            .deltas
            .iter()
            .any(|delta| delta.stat == "Ward" && delta.delta > 0.0),
        "expected Ward delta, got {:?}",
        ward_preview.deltas
    );

    assert!(matches!(
        state.preview_equip_item("", "Rarity: NORMAL\nLeather Belt"),
        Err(AppError::InvalidInput(_))
    ));
    assert!(matches!(
        state.preview_equip_item("Belt", "   "),
        Err(AppError::InvalidInput(_))
    ));
    assert!(matches!(
        AppState::new().preview_equip_item("Belt", "Rarity: NORMAL\nLeather Belt"),
        Err(AppError::NoActiveBuild)
    ));
    Ok(())
}

#[test]
fn add_update_delete_pool_items_and_jewels_with_undo_redo() -> TestResult {
    let mut state = state_with(POOL_BUILD_XML)?;

    let jewel_id = state.add_item("Rarity: RARE\nBrood Eye\nCobalt Jewel\n+15 to Strength")?;
    assert_eq!(jewel_id, 2);
    assert_eq!(doc(&state)?.items.len(), 2);
    assert_eq!(doc(&state)?.item_sets[0].slots.len(), 1);

    // Socket the newly created jewel into allocated node 5, then update it in place.
    state.set_tree_jewel(5, Some(jewel_id))?;
    assert_eq!(doc(&state)?.specs[0].sockets.get(&5), Some(&jewel_id));

    state.update_item_by_id(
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
        Err(AppError::InvalidInput(_))
    ));
    assert!(matches!(
        state.update_item_by_id(99, "Rarity: NORMAL\nRing"),
        Err(AppError::NotFound(_))
    ));
    assert!(matches!(
        state.update_item_by_id(1, "   "),
        Err(AppError::InvalidInput(_))
    ));
    assert!(matches!(state.delete_item(99), Err(AppError::NotFound(_))));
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

fn single_item_xml(slot: &str, active: bool, body: &str) -> String {
    format!(
        r#"<PathOfBuilding>
<Build level="72" className="Marauder"/>
<Tree activeSpec="1"><Spec classId="1" nodes="1"/></Tree>
<Items activeItemSet="1">
  <Item id="1">{body}</Item>
  <ItemSet id="1"><Slot name="{slot}" itemId="1" active="{active}"/></ItemSet>
</Items>
</PathOfBuilding>"#
    )
}

#[test]
fn preview_update_item_text_keeps_inactive_flask_disabled() -> TestResult {
    let xml = single_item_xml(
        "Flask 1",
        false,
        "Rarity: MAGIC\nGranite Flask\n+1500 to Armour",
    );
    let mut state = state_with(&xml)?;
    state.load_bundle(crate::tests::bundle(Game::Poe1)?);
    let updated_flask = "Rarity: MAGIC\nGranite Flask\n+1500 to Armour\n+40% to Fire Resistance";

    let update_preview = state.preview_update_item_text("Flask 1", updated_flask)?;
    assert_eq!(update_preview.slot, "Flask 1");
    assert!(
        update_preview.deltas.is_empty(),
        "inactive flask edit must not apply flask buffs, got {:?}",
        update_preview.deltas
    );

    let equip_preview = state.preview_equip_item("Flask 1", updated_flask)?;
    assert!(
        equip_preview
            .deltas
            .iter()
            .any(|delta| delta.stat == "Armour" && delta.delta > 0.0),
        "equipping activates the flask and adds Armour, got {:?}",
        equip_preview.deltas
    );
    assert!(!state.can_undo());
    Ok(())
}

#[test]
fn preview_update_item_text_preserves_mod_ranges_on_quality_edit() -> TestResult {
    let xml = single_item_xml(
        "Body Armour",
        true,
        "Rarity: RARE\nIron Shell\nPlate Vest\nArmour: 100\nQuality: 0\nImplicits: 0\n\
         +(20-100) to maximum Life\n<ModRange range=\"1\" id=\"1\"/>",
    );
    let mut state = state_with(&xml)?;
    let mut bundle = crate::tests::bundle(Game::Poe1)?;
    bundle.data = serde_json::from_value(pob_fixtures::complete_game_data(serde_json::json!({
        "game": "poe1",
        "upstream_commit": "test",
        "gems": [],
        "skills": [],
        "bases": [{
            "implicit_mod_types": [],
            "name": "Plate Vest",
            "item_type": "Body Armour",
            "sub_type": "Armour",
            "hidden": false, "granted_skills_have_no_reservation": false,
            "req_level": 1,
            "req_str": 0,
            "req_dex": 0,
            "req_int": 0,
            "tags": ["body_armour", "armour", "str_armour"],
            "armour": {
                "armour_min": 100.0,
                "armour_max": 100.0,
                "evasion_min": 0.0,
                "evasion_max": 0.0,
                "energy_shield_min": 0.0,
                "energy_shield_max": 0.0,
                "ward_min": 0.0,
                "ward_max": 0.0,
                "block_chance": 0.0,
                "movement_penalty": 0.0
            }
        }]
    })))?;
    state.load_bundle(bundle);
    let quality_edited = "Rarity: RARE\nIron Shell\nPlate Vest\nArmour: 100\nQuality: 20\n\
        Implicits: 0\n+(20-100) to maximum Life";

    let update_preview = state.preview_update_item_text("Body Armour", quality_edited)?;
    assert!(
        update_preview
            .deltas
            .iter()
            .any(|delta| delta.stat == "Armour" && delta.delta > 0.0),
        "expected Armour increase from quality, got {:?}",
        update_preview.deltas
    );
    assert!(
        !update_preview
            .deltas
            .iter()
            .any(|delta| delta.stat == "Life"),
        "expected ModRange Life roll to be preserved, got {:?}",
        update_preview.deltas
    );

    let equip_preview = state.preview_equip_item("Body Armour", quality_edited)?;
    assert!(
        equip_preview
            .deltas
            .iter()
            .any(|delta| delta.stat == "Life" && delta.delta < 0.0),
        "equipping resets ModRange to midpoint and lowers Life, got {:?}",
        equip_preview.deltas
    );
    assert!(matches!(
        state.preview_update_item_text("Belt", "Rarity: NORMAL\nLeather Belt"),
        Err(AppError::NotFound(_))
    ));
    Ok(())
}

#[test]
fn update_item_by_id_unsockets_when_changed_to_non_jewel() -> TestResult {
    let mut state = state_with(POOL_BUILD_XML)?;
    let jewel_id = state.add_item("Rarity: RARE\nBrood Eye\nCobalt Jewel\n+15 to Strength")?;
    state.set_tree_jewel(5, Some(jewel_id))?;
    assert_eq!(doc(&state)?.specs[0].sockets.get(&5), Some(&jewel_id));

    state.update_item_by_id(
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
fn preview_equip_into_inactive_weapon_swap_shows_no_change() -> TestResult {
    let mut state = state_with(POOL_BUILD_XML)?;
    state.load_bundle(crate::tests::bundle(Game::Poe1)?);
    let preview = state.preview_equip_item(
        "Weapon 1 Swap",
        "Rarity: RARE\nSwap Axe\nVaal Axe\n+80 to maximum Life\n+40 to Strength",
    )?;
    assert_eq!(preview.slot, "Weapon 1 Swap");
    assert!(
        preview.deltas.is_empty(),
        "swap slot preview while Weapon Set I is active must show no change, got {:?}",
        preview.deltas
    );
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
        Err(AppError::InvalidInput(_))
    ));
    assert!(matches!(
        state.equip_pool_item(9, "Ring 2"),
        Err(AppError::NotFound(_))
    ));
    assert!(matches!(
        state.duplicate_pool_item(9),
        Err(AppError::NotFound(_))
    ));
    assert!(!state.can_undo());

    let copy_id = state.duplicate_pool_item(1)?;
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
    let body_id = state.add_item("Rarity: RARE\nIron Shell\nAstral Plate\n+60 to maximum Life")?;
    let flask_id = state.add_item("Rarity: MAGIC\nGranite Flask\n+1500 to Armour")?;
    let jewel_id = state.add_item("Rarity: RARE\nEye\nCobalt Jewel\n+12 to Intelligence")?;

    let items = &doc(&state)?.items;
    assert_eq!(
        compatible_item_slots(Game::Poe1, &items[1], None),
        ["Body Armour"]
    );
    assert_eq!(
        compatible_item_slots(Game::Poe1, &items[2], None),
        ["Flask 1", "Flask 2", "Flask 3", "Flask 4", "Flask 5"]
    );
    assert_eq!(
        compatible_item_slots(Game::Poe1, &items[3], None),
        [] as [String; 0]
    );

    assert!(matches!(
        state.equip_pool_item(body_id, "Ring 1"),
        Err(AppError::InvalidInput(_))
    ));
    assert!(matches!(
        state.equip_pool_item(flask_id, "Weapon 1"),
        Err(AppError::InvalidInput(_))
    ));
    assert!(matches!(
        state.equip_pool_item(jewel_id, "Ring 2"),
        Err(AppError::InvalidInput(_))
    ));
    state.equip_pool_item(body_id, "Body Armour")?;
    state.equip_pool_item(flask_id, "Flask 1")?;

    let mut poe2 = state_with(
        "<PathOfBuilding2><Build level=\"40\" className=\"Sorceress\"/>\
         <Tree activeSpec=\"1\"><Spec classId=\"1\" nodes=\"1\"/></Tree></PathOfBuilding2>",
    )?;
    let sceptre_id = poe2.add_item("Rarity: RARE\nRattling Sceptre\n+20 to Spirit")?;
    let qstaff_id = poe2.add_item("Rarity: RARE\nLong Quarterstaff\n+20 to Strength")?;
    let talisman_id = poe2.add_item("Rarity: RARE\nFeral Talisman\n+20 to Strength")?;
    let poe2_items = &doc(&poe2)?.items;
    assert_eq!(
        compatible_item_slots(Game::Poe2, &poe2_items[0], None),
        ["Weapon 2", "Weapon 2 Swap", "Weapon 2 Set 3"]
    );
    assert_eq!(
        compatible_item_slots(Game::Poe2, &poe2_items[1], None),
        ["Weapon 1", "Weapon 1 Swap", "Weapon 1 Set 3"]
    );
    assert_eq!(
        compatible_item_slots(Game::Poe2, &poe2_items[2], None),
        ["Weapon 1", "Weapon 1 Swap", "Weapon 1 Set 3"]
    );
    assert!(matches!(
        poe2.equip_pool_item(sceptre_id, "Weapon 1"),
        Err(AppError::InvalidInput(_))
    ));
    assert!(matches!(
        poe2.equip_pool_item(talisman_id, "Amulet"),
        Err(AppError::InvalidInput(_))
    ));
    poe2.equip_pool_item(sceptre_id, "Weapon 2")?;
    poe2.equip_pool_item(qstaff_id, "Weapon 1")?;
    Ok(())
}

#[test]
fn limbs_and_viscera_fit_the_slot_of_their_base() -> TestResult {
    let base = |name: &str, item_type: &str, sub_type: Option<&str>, tags: &[&str]| {
        json!({ "name": name, "item_type": item_type, "sub_type": sub_type, "tags": tags,
            "req_level": 0, "req_str": 0, "req_dex": 0, "req_int": 0, "hidden": false, "granted_skills_have_no_reservation": false,
            "implicit_mod_types": [] })
    };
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
    Ok(())
}
