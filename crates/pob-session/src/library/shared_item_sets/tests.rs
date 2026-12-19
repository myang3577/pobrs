use super::*;
use crate::SessionKind;
use crate::library::shared_items_tests::TempDir;

#[test]
fn shares_equipment_across_builds_and_launches_with_the_selected_slot_data()
-> Result<(), Box<dyn std::error::Error>> {
    let dir = TempDir::new("shared_item_sets")?;
    let make_state =
        || crate::tests::open_session(dir.0.join("builds"), dir.0.join("settings.json"));
    let desktop = make_state();
    desktop.import_build(
        r#"<PathOfBuilding><Build/><Items activeItemSet="2">
        <Item id="8" variant="2">Rarity: NORMAL
        Driftwood Wand</Item>
        <ItemSet id="2" title="Leveling"><Slot name="Weapon 1" itemId="8"/></ItemSet>
        </Items></PathOfBuilding>"#,
    )?;
    let shared = desktop.share_item_set(2, 1)?;
    assert_eq!(shared[0].title, "Leveling");
    assert_eq!(shared[0].slots, ["Weapon 1: Driftwood Wand"]);
    assert_eq!(desktop.library().list_shared_item_sets(Game::Poe2)?, []);
    let id = shared[0].id;
    let relaunched = make_state();
    let renamed = relaunched.edit_shared_item_set(SharedItemSetEdit::Rename {
        id,
        title: "Wand".to_owned(),
    })?;
    assert_eq!(renamed[0].title, "Wand");

    relaunched.add_shared_item_set(id, 1)?;
    {
        let state = relaunched.lock()?;
        let doc = state.active_build().ok_or("missing build")?;
        let first = &doc.item_sets[0];
        assert_eq!(first.title.as_deref(), Some("Wand"));
        assert_ne!(first.id, doc.active_item_set);
        assert_eq!(doc.items[0].variant, Some(2));
        assert_eq!(first.slots[0].item_id, doc.items[0].id);
    }
    relaunched.add_shared_item_set(id, 2)?;
    {
        let state = relaunched.lock()?;
        let doc = state.active_build().ok_or("missing build")?;
        assert_ne!(doc.items[0].id, doc.items[1].id);
    }
    relaunched.undo_build()?;
    assert_eq!(
        relaunched
            .lock()?
            .active_build()
            .ok_or("missing build")?
            .items
            .len(),
        1
    );
    let removed = relaunched.edit_shared_item_set(SharedItemSetEdit::Delete { id })?;
    assert_eq!(removed, []);
    assert_eq!(
        relaunched
            .lock()?
            .active_build()
            .ok_or("missing build")?
            .items
            .len(),
        1
    );
    Ok(())
}

#[test]
fn a_stale_shared_item_set_delete_keeps_the_replacement() -> Result<(), Box<dyn std::error::Error>>
{
    let dir = TempDir::new("stale_shared_item_set")?;
    let (_, original) = dir.sessions().open(SessionKind::Window, Game::Poe1);
    original.share_item_set(1, 1)?;

    let (first, other) = dir.open_pair();
    let stale_id = first.library().list_shared_item_sets(Game::Poe1)?[0].id;
    let delete = || SharedItemSetEdit::Delete { id: stale_id };
    other.edit_shared_item_set(delete())?;
    let replacement = other.share_item_set(1, 1)?;
    assert!(replacement[0].id > stale_id);
    assert!(first.edit_shared_item_set(delete()).is_err());
    assert_eq!(
        first.library().list_shared_item_sets(Game::Poe1)?,
        replacement
    );
    Ok(())
}
