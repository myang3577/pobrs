//! Tests for desktop item equip stat-diff previews and item/jewel pool CRUD commands.

use crate::tests::loaded_state;

type TestResult = Result<(), Box<dyn std::error::Error>>;

const ITEM_POOL_XML: &str = r#"<PathOfBuilding>
  <Build level="50" className="Marauder" mainSocketGroup="1"/>
  <Tree activeSpec="1"><Spec classId="1" nodes="1,5"/></Tree>
  <Items activeItemSet="1">
    <Item id="1">Rarity: RARE
Doom Bite
Steel Ring
+10 to Strength</Item>
    <Item id="2">Rarity: RARE
Brood Eye
Cobalt Jewel
+15 to Strength</Item>
    <ItemSet id="1">
      <Slot name="Ring 1" itemId="1" active="true"/>
    </ItemSet>
    <ItemSet id="2">
      <Slot name="Ring 2" itemId="1" active="true"/>
    </ItemSet>
  </Items>
</PathOfBuilding>"#;

#[test]
fn build_view_exposes_equipped_and_unequipped_items_in_all_items() -> TestResult {
    let state = loaded_state()?;
    state.import_build(ITEM_POOL_XML)?;
    let view = state.build_view()?.ok_or("missing build view")?;

    assert_eq!(view.items.len(), 1);
    assert_eq!(view.all_items.len(), 2);

    let ring = &view.all_items[0];
    assert_eq!(ring.id, 1);
    assert_eq!(ring.equipped_slot.as_deref(), Some("Ring 1"));
    assert_eq!(ring.used_in_sets, vec![1, 2]);
    assert!(!ring.is_jewel);

    let jewel = &view.all_items[1];
    assert_eq!(jewel.id, 2);
    assert_eq!(jewel.equipped_slot, None);
    assert_eq!(jewel.used_in_sets, [] as [u32; 0]);
    assert!(jewel.is_jewel);

    let json = serde_json::to_value(&view)?;
    assert_eq!(json["all_items"][0]["equipped_slot"], "Ring 1");
    assert_eq!(
        json["all_items"][0]["used_in_sets"],
        serde_json::json!([1, 2])
    );
    assert_eq!(
        json["all_items"][1]["equipped_slot"],
        serde_json::Value::Null
    );
    assert_eq!(json["all_items"][1]["used_in_sets"], serde_json::json!([]));
    assert_eq!(json["all_items"][1]["used_in_specs"], serde_json::json!([]));
    assert_eq!(json["all_items"][1]["is_jewel"], true);
    Ok(())
}

#[test]
fn build_view_tracks_jewels_socketed_in_inactive_tree_specs() -> TestResult {
    let state = loaded_state()?;
    state.import_build(
        r#"<PathOfBuilding>
  <Build level="60" className="Marauder" mainSocketGroup="1"/>
  <Tree activeSpec="1">
    <Spec title="Leveling" classId="1" nodes="1"/>
    <Spec title="Endgame" classId="1" nodes="1,9">
      <Sockets><Socket nodeId="9" itemId="5"/></Sockets>
    </Spec>
    <Spec title="Bossing" classId="1" nodes="1,9">
      <Sockets><Socket nodeId="9" itemId="5"/></Sockets>
    </Spec>
  </Tree>
  <Items activeItemSet="1">
    <Item id="5">Rarity: RARE
Ember Shard
Crimson Jewel
+12 to Dexterity</Item>
  </Items>
</PathOfBuilding>"#,
    )?;
    let view = state.build_view()?.ok_or("missing build view")?;
    assert_eq!(view.jewel_sockets.len(), 0);
    let jewel = &view.all_items[0];
    assert_eq!(jewel.used_in_specs, vec![2, 3]);
    let json = serde_json::to_value(&view)?;
    assert_eq!(
        json["all_items"][0]["used_in_specs"],
        serde_json::json!([2, 3])
    );
    Ok(())
}

#[test]
fn desktop_preview_equip_item_returns_deltas_without_mutating_build() -> TestResult {
    let state = loaded_state()?;
    state.import_build(ITEM_POOL_XML)?;
    let before = state.build_view()?.ok_or("missing build view")?;

    let preview = state.preview_equip_item(
        "Belt",
        "Rarity: RARE\nTitan Cord\nLeather Belt\n+60 to maximum Life\n+20 to Strength",
    )?;
    assert_eq!(preview.slot, "Belt");
    assert!(
        preview
            .deltas
            .iter()
            .any(|delta| delta.stat == "Life" && delta.delta > 0.0)
    );
    assert!(
        preview
            .deltas
            .iter()
            .any(|delta| delta.stat == "Str" && (delta.delta - 20.0).abs() < 1e-6)
    );

    let after = state.build_view()?.ok_or("missing build view")?;
    assert_eq!(after.items, before.items);
    assert_eq!(after.all_items, before.all_items);
    assert!(!after.session.can_undo);
    Ok(())
}

#[test]
fn desktop_item_pool_crud_supports_jewels_and_undo_redo() -> TestResult {
    let state = loaded_state()?;
    state.import_build(ITEM_POOL_XML)?;

    let added = state.add_item("Rarity: RARE\nSoul Shard\nCrimson Jewel\n+20 to Strength")?;
    assert_eq!(added.all_items.len(), 3);
    assert_eq!(added.jewel_items.len(), 2);
    let added_item = &added.all_items[2];
    assert_eq!(added_item.equipped_slot, None);
    assert!(added_item.is_jewel);
    let new_id = added_item.id;

    let updated = state.update_item_by_id(
        new_id,
        "Rarity: RARE\nSoul Shard\nCrimson Jewel\n+35 to Strength",
    )?;
    assert!(updated.all_items[2].raw.contains("+35 to Strength"));
    assert!(updated.jewel_items[1].raw.contains("+35 to Strength"));

    let deleted = state.delete_item(new_id)?;
    assert_eq!(deleted.all_items.len(), 2);
    assert_eq!(deleted.jewel_items.len(), 1);

    let undone = state.undo_build()?;
    assert_eq!(undone.all_items.len(), 3);
    assert!(undone.all_items[2].raw.contains("+35 to Strength"));

    let redone = state.redo_build()?;
    assert_eq!(redone.all_items.len(), 2);

    assert!(state.add_item("  ").is_err());
    assert!(
        state
            .update_item_by_id(999, "Rarity: NORMAL\nRing")
            .is_err()
    );
    assert!(state.delete_item(999).is_err());
    Ok(())
}

#[test]
fn desktop_preview_update_item_text_preserves_inactive_flask() -> TestResult {
    let state = loaded_state()?;
    state.import_build(
        r#"<PathOfBuilding>
  <Build level="55" className="Marauder" mainSocketGroup="1"/>
  <Tree activeSpec="1"><Spec classId="1" nodes="1"/></Tree>
  <Items activeItemSet="1">
    <Item id="1">Rarity: MAGIC
Jade Flask
+1500 to Evasion Rating</Item>
    <ItemSet id="1">
      <Slot name="Flask 2" itemId="1" active="false"/>
    </ItemSet>
  </Items>
</PathOfBuilding>"#,
    )?;
    let preview = state.preview_update_item_text(
        "Flask 2",
        "Rarity: MAGIC\nJade Flask\n+1500 to Evasion Rating\n+40% to Cold Resistance",
    )?;
    assert_eq!(preview.slot, "Flask 2");
    assert_eq!(preview.deltas, [] as [pob_app::StatDelta; 0]);
    assert!(
        state
            .preview_update_item_text("Belt", "Rarity: NORMAL\nLeather Belt")
            .is_err()
    );
    Ok(())
}

#[test]
fn desktop_item_controls_expose_metadata_and_apply_variant_roll_and_rune_edits() -> TestResult {
    let state = loaded_state()?;
    state.import_build(
        "<PathOfBuilding><Build level=\"55\" className=\"Marauder\" mainSocketGroup=\"1\"/>\
         <Tree activeSpec=\"1\"><Spec classId=\"1\" nodes=\"1\"/></Tree>\
         <Items activeItemSet=\"1\"><Item id=\"7\" variant=\"1\">Rarity: UNIQUE\n\
         Test Belt\nLeather Belt\nVariant: Fire\nVariant: Cold\nSelected Variant: 1\n\
         Implicits: 0\n{variant:1}{range:0.5}+(20-40) to maximum Life\n\
         {variant:2}{range:0.5}+(60-100) to maximum Life</Item>\
         <ItemSet id=\"1\"><Slot name=\"Belt\" itemId=\"7\"/></ItemSet></Items></PathOfBuilding>",
    )?;

    let initial = state.build_view()?.ok_or("missing build view")?;
    assert_eq!(initial.items[0].id, 7);
    assert_eq!(initial.all_items[0].controls.selected_variant, Some(1));
    assert_eq!(initial.all_items[0].controls.rollable_mods.len(), 1);
    assert_eq!(initial.all_items[0].controls.rollable_mods[0].line_id, 1);

    let switched = state.set_item_variant(7, 2)?;
    assert_eq!(switched.all_items[0].controls.selected_variant, Some(2));
    assert_eq!(switched.all_items[0].controls.rollable_mods[0].line_id, 2);

    let rolled = state.set_item_mod_range(7, 2, 1.0)?;
    assert!((rolled.all_items[0].controls.rollable_mods[0].range - 1.0).abs() < 1e-6);
    assert!(state.set_item_rune(7, 0, None).is_err());
    assert_eq!(
        state.list_runes(pob_core::Game::Poe1)?,
        [] as [pob_app::RuneOption; 0]
    );

    let undone = state.undo_build()?;
    assert!((undone.all_items[0].controls.rollable_mods[0].range - 0.5).abs() < 1e-6);
    Ok(())
}

#[test]
fn desktop_update_item_craft_surfaces_craft_state_and_supports_undo() -> TestResult {
    let state = loaded_state()?;
    state.import_build(ITEM_POOL_XML)?;

    let initial = state.build_view()?.ok_or("missing build view")?;
    assert_eq!(initial.items[0].craft_state.rarity, "RARE");
    assert_eq!(initial.items[0].craft_state.base_name, "Steel Ring");
    assert_eq!(initial.items[0].craft_state.anoint_slots, 0);
    assert_eq!(
        initial.all_items[0].craft_state,
        initial.items[0].craft_state
    );
    assert!(
        state
            .update_item_craft(
                1,
                pob_app::ItemCraftPatch {
                    anoint: Some(pob_app::AnointPatch {
                        slot: 0,
                        notable: Some("Brute".to_owned())
                    }),
                    ..pob_app::ItemCraftPatch::default()
                },
            )
            .is_err()
    );

    let crafted = state.update_item_craft(
        1,
        pob_app::ItemCraftPatch {
            base_name: Some("Onyx Amulet".to_owned()),
            quality: Some(20),
            corrupted: Some(true),
            anoint: Some(pob_app::AnointPatch {
                slot: 0,
                notable: Some("Brute".to_owned()),
            }),
            catalyst: Some(Some("Fertile".to_owned())),
            catalyst_quality: Some(20),
            influences: Some(vec!["Shaper".to_owned()]),
            add_mod: Some(pob_app::TaggedModLine {
                tag: "crafted".to_owned(),
                text: "+40 to maximum Life".to_owned(),
            }),
            ..pob_app::ItemCraftPatch::default()
        },
    )?;
    let craft = &crafted.items[0].craft_state;
    assert_eq!(craft.anoint_slots, 1);
    assert_eq!(craft.quality, Some(20));
    assert!(craft.corrupted);
    assert_eq!(craft.anoints.first().map(String::as_str), Some("Brute"));
    assert_eq!(craft.catalyst.as_deref(), Some("Fertile"));
    assert_eq!(craft.catalyst_quality, Some(20));
    assert_eq!(craft.influences, vec!["Shaper"]);
    assert!(
        craft
            .mods
            .iter()
            .any(|m| m.tag == "crafted" && m.text == "+40 to maximum Life")
    );

    let undone = state.undo_build()?;
    assert!(!undone.items[0].craft_state.corrupted);
    assert_eq!(undone.items[0].craft_state.anoints, [""; 0]);
    Ok(())
}

#[test]
fn desktop_set_item_variant_slot_and_pool_equip_duplicate_work() -> TestResult {
    let state = loaded_state()?;
    state.import_build(
        "<PathOfBuilding><Build level=\"55\" className=\"Marauder\" mainSocketGroup=\"1\"/>\
         <Tree activeSpec=\"1\"><Spec classId=\"1\" nodes=\"1\"/></Tree>\
         <Items activeItemSet=\"1\"><Item id=\"7\" variant=\"1\" variantAlt=\"2\">Rarity: UNIQUE\n\
         Test Ring\nSteel Ring\nVariant: Fire\nVariant: Cold\nVariant: Lightning\n\
         Has Alt Variant: true\nSelected Variant: 1\nSelected Alt Variant: 2\n\
         Implicits: 0\n{variant:1}+10% to Fire Resistance\n\
         {variant:2}+10% to Cold Resistance\n{variant:3}+10% to Lightning Resistance</Item>\
         <ItemSet id=\"1\"><Slot name=\"Ring 1\" itemId=\"7\"/></ItemSet></Items></PathOfBuilding>",
    )?;

    let initial = state.build_view()?.ok_or("missing build view")?;
    assert_eq!(initial.all_items[0].controls.alt_variants.len(), 1);
    assert_eq!(
        initial.all_items[0].controls.alt_variants[0].selected,
        Some(2)
    );

    let switched = state.set_item_variant_slot(7, pob_app::VariantSlot::Alt(1), 3)?;
    assert_eq!(
        switched.all_items[0].controls.alt_variants[0].selected,
        Some(3)
    );

    let added = state.add_item("Rarity: RARE\nSecond Ring\nIron Ring\n+10 to Strength")?;
    assert_eq!(added.all_items.len(), 2);
    let copy_id = added.all_items[1].id;
    assert_eq!(added.all_items[1].equipped_slot, None);

    let equipped = state.equip_pool_item(copy_id, "Ring 2")?;
    assert!(
        equipped
            .items
            .iter()
            .any(|item| item.id == copy_id && item.slot == "Ring 2")
    );
    assert_eq!(
        equipped.all_items[1].equipped_slot.as_deref(),
        Some("Ring 2")
    );
    assert!(state.equip_pool_item(copy_id, "Body Armour").is_err());
    assert!(state.equip_pool_item(copy_id, "Invalid Slot").is_err());

    let sorted = state.sort_item_list()?;
    assert_eq!(sorted.all_items.len(), 2);
    Ok(())
}
