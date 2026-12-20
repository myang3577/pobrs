//! Tests of the display item commands and view.

use crate::tests::loaded_state;

type TestResult = Result<(), Box<dyn std::error::Error>>;

const AMULET: &str = "Rarity: RARE\nPandemonium Choker\nOnyx Amulet\n+25 to all Attributes";

#[test]
fn the_view_has_the_opened_item_with_its_source_slot_and_card() -> TestResult {
    let state = loaded_state()?;
    let added = state.add_item(AMULET)?;
    let id = added.all_items.last().ok_or("missing item")?.id;
    state.equip_pool_item(id, "Amulet")?;

    let view = state.open_build_item(id)?;

    let display = view.display_item.ok_or("missing display item")?;
    assert_eq!(display.id, pob_build::DISPLAY_ITEM_ID);
    assert_eq!(display.saved_id, Some(id));
    assert_eq!(display.equipped_slot.as_deref(), Some("Amulet"));
    assert!(display.raw.contains("Pandemonium Choker"));
    assert!(view.item_cards.contains_key(&display.id));
    Ok(())
}

#[test]
fn save_and_cancel_hide_the_display_item() -> TestResult {
    let state = loaded_state()?;
    let items = state.add_item(AMULET)?.all_items.len();
    state.open_item_text("Rarity: RARE\nTitan Cord\nLeather Belt\n+60 to maximum Life")?;
    let view = state
        .set_display_item_text("Rarity: RARE\nTitan Cord\nLeather Belt\n+70 to maximum Life")?;
    assert_eq!(
        view.display_item.ok_or("missing display item")?.saved_id,
        None
    );

    let saved = state.save_display_item()?;
    assert!(saved.display_item.is_none());
    assert_eq!(saved.all_items.len(), items + 1);

    state.open_build_item(saved.all_items[0].id)?;
    let closed = state.close_display_item()?;
    assert!(closed.display_item.is_none());
    Ok(())
}

#[test]
fn desktop_saved_item_text_preserves_variant_and_mod_ranges() -> TestResult {
    let state = loaded_state()?;
    state.import_build(
        r#"<PathOfBuilding><Build level="30" className="Marauder"/>
<Tree activeSpec="1"><Spec treeVersion="3_30" classId="1" nodes="1"/></Tree>
<Items activeItemSet="1">
<Item id="5" variant="2">Rarity: UNIQUE
Test Belt
Leather Belt
+40 to maximum Life<ModRange id="1" range="0.5"/></Item>
<ItemSet id="1"><Slot name="Belt" itemId="5" active="true"/></ItemSet>
</Items></PathOfBuilding>"#,
    )?;
    state.open_build_item(5)?;
    state.set_display_item_text("Rarity: UNIQUE\nTest Belt\nLeather Belt\n+60 to maximum Life")?;
    let view = state.save_display_item()?;
    assert!(view.items[0].raw.contains("+60 to maximum Life"));
    let exported = state.export_build()?.xml;
    assert!(exported.contains("variant=\"2\""));
    assert!(exported.contains("<ModRange id=\"1\" range=\"0.5\"/>"));
    assert!(state.open_build_item(99).is_err());
    Ok(())
}
