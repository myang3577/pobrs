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
    assert_eq!(json["all_items"][1]["is_jewel"], true);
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
