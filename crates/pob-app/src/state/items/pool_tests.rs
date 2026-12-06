//! Unit tests for non-mutating item equip previews and unequipped item/jewel pool CRUD.

use pob_core::Game;

use crate::edit_tests::{doc, state_with};
use crate::{AppError, AppState};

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
