//! Tests of the display item of the Items tab.

use pob_core::Game;
use pob_core::build_xml::BuildDocument;

use super::DISPLAY_ITEM_ID;
use crate::build_state::items::active_item_set_ref;
use crate::tests::edit::{doc, state_with};
use crate::{BuildError, BuildState, ItemCraftPatch};

type TestResult = Result<(), Box<dyn std::error::Error>>;

const BUILD_XML: &str = r#"<PathOfBuilding>
<Build level="90" className="Marauder"/>
<Tree activeSpec="1"><Spec classId="1" nodes="1"/></Tree>
<Items activeItemSet="1">
  <Item id="1">Rarity: RARE
Pandemonium Choker
Onyx Amulet
+25 to all Attributes</Item>
  <ItemSet id="1"><Slot name="Amulet" itemId="1"/></ItemSet>
</Items>
</PathOfBuilding>"#;

const BELT: &str = "Rarity: RARE\nTitan Cord\nLeather Belt\n+60 to maximum Life";

fn renamed() -> ItemCraftPatch {
    ItemCraftPatch {
        name: Some("Doom Loop".to_owned()),
        ..ItemCraftPatch::default()
    }
}

fn equipped_id(state: &BuildState, slot: &str) -> Result<Option<u32>, BuildError> {
    Ok(active_item_set_ref(doc(state)?).and_then(|set| {
        set.slots
            .iter()
            .find(|entry| entry.name == slot)
            .map(|entry| entry.item_id)
    }))
}

/// A build with its amulet open and renamed, and the build before the edit.
fn renamed_amulet() -> Result<(BuildState, BuildDocument), Box<dyn std::error::Error>> {
    let mut state = state_with(BUILD_XML)?;
    let before = doc(&state)?.clone();
    state.open_build_item(1)?;
    state.update_item_craft(DISPLAY_ITEM_ID, renamed())?;
    Ok((state, before))
}

#[test]
fn edits_of_an_opened_item_change_the_build_only_when_saved() -> TestResult {
    let (mut state, before) = renamed_amulet()?;

    let display = state.display_item().ok_or("missing display item")?;
    assert!(display.item.text.contains("Doom Loop"));
    assert_eq!(display.source_id, Some(1));
    assert_eq!(doc(&state)?, &before);
    assert!(!state.can_undo());

    assert_eq!(state.save_display_item()?, 1);
    assert!(state.display_item().is_none());
    assert!(doc(&state)?.items[0].text.contains("Doom Loop"));
    assert_eq!(equipped_id(&state, "Amulet")?, Some(1));
    assert!(state.can_undo());
    Ok(())
}

#[test]
fn cancel_leaves_the_build_unchanged() -> TestResult {
    let (mut state, before) = renamed_amulet()?;

    state.close_display_item();

    assert!(state.display_item().is_none());
    assert_eq!(doc(&state)?, &before);
    assert!(matches!(
        state.update_item_craft(DISPLAY_ITEM_ID, renamed()),
        Err(BuildError::NotFound(_))
    ));
    Ok(())
}

#[test]
fn a_new_item_goes_into_the_first_free_slot_that_accepts_it() -> TestResult {
    let mut state = state_with(BUILD_XML)?;
    state.load_game_data(crate::tests::game_data_with_bases(Game::Poe1)?);
    state.open_item_text(BELT)?;

    let id = state.save_display_item()?;

    assert_eq!(id, 2);
    assert_eq!(doc(&state)?.items.len(), 2);
    assert_eq!(equipped_id(&state, "Belt")?, Some(2));
    assert_eq!(equipped_id(&state, "Amulet")?, Some(1));
    Ok(())
}

#[test]
fn a_new_item_with_no_free_slot_stays_unequipped() -> TestResult {
    let mut state = state_with(BUILD_XML)?;
    state.load_game_data(crate::tests::game_data_with_bases(Game::Poe1)?);
    state.open_item_text(BELT)?;
    state.save_display_item()?;
    state.open_item_text(BELT)?;

    let id = state.save_display_item()?;

    assert_eq!(id, 3);
    assert_eq!(equipped_id(&state, "Belt")?, Some(2));
    Ok(())
}

#[test]
fn edited_text_keeps_the_source_and_a_deleted_source_makes_a_new_item() -> TestResult {
    let mut state = state_with(BUILD_XML)?;
    state.open_build_item(1)?;
    state.set_display_item_text("Rarity: RARE\nGlyph Choker\nOnyx Amulet\n+30 to maximum Life")?;
    assert_eq!(
        state.display_item().and_then(|item| item.source_id),
        Some(1)
    );

    state.delete_item(1)?;
    let id = state.save_display_item()?;

    assert_eq!(id, 1);
    assert_eq!(doc(&state)?.items.len(), 1);
    assert!(doc(&state)?.items[0].text.contains("Glyph Choker"));
    Ok(())
}

#[test]
fn a_new_build_drops_the_display_item() -> TestResult {
    let mut state = state_with(BUILD_XML)?;
    state.open_item_text(BELT)?;

    state.new_build(Game::Poe1)?;

    assert!(state.display_item().is_none());
    Ok(())
}
