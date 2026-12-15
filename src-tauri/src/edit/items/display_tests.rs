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
    assert_eq!(display.id, pob_app::DISPLAY_ITEM_ID);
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
