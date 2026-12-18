//! Equipping items from text and using flasks.

use crate::tests::loaded_state;

type TestResult = Result<(), Box<dyn std::error::Error>>;

#[test]
fn equips_and_unequips_a_custom_item() -> TestResult {
    let state = loaded_state()?;
    let equipped = state.equip_custom_item(
        "Belt",
        "Rarity: RARE\nTest Belt\nLeather Belt\n+40 to maximum Life",
    )?;
    assert!(equipped.items.iter().any(|item| item.slot == "Belt"));

    let unequipped = state.unequip_slot("Belt")?;
    assert!(!unequipped.items.iter().any(|item| item.slot == "Belt"));
    Ok(())
}

#[test]
fn desktop_item_title_strips_item_class_and_separators() -> TestResult {
    let state = loaded_state()?;
    let rare = state.equip_custom_item(
        "Ring 2",
        "Item Class: Rings\nRarity: Rare\nDoom Bite\nSteel Ring\n--------\n+20 to Strength",
    )?;
    let ring = rare
        .items
        .iter()
        .find(|item| item.slot == "Ring 2")
        .ok_or("missing Ring 2")?;
    assert_eq!(ring.title, "Doom Bite — Steel Ring");

    let normal = state.equip_custom_item(
        "Belt",
        "Item Class: Belts\nRarity: Normal\nLeather Belt\n--------\nItem Level: 80",
    )?;
    let belt = normal
        .items
        .iter()
        .find(|item| item.slot == "Belt")
        .ok_or("missing Belt")?;
    assert_eq!(belt.title, "Leather Belt");
    Ok(())
}

#[test]
fn desktop_toggle_flask_recalculates_stats_and_undoes() -> TestResult {
    let state = loaded_state()?;
    let base_fire = state
        .build_view()?
        .ok_or("missing view")?
        .stats
        .get("FireResist")
        .copied()
        .ok_or("missing FireResist")?;

    let equipped = state.equip_custom_item(
        "Flask 1",
        "Rarity: MAGIC\nAmple Granite Flask of the Salamander\nGranite Flask\n+25% to Fire Resistance",
    )?;
    let flask = equipped
        .items
        .iter()
        .find(|item| item.slot == "Flask 1")
        .ok_or("missing Flask 1")?;
    assert!(flask.active);
    let active_fire = equipped
        .stats
        .get("FireResist")
        .copied()
        .ok_or("missing FireResist")?;
    assert!((active_fire - base_fire - 25.0).abs() < 1e-6);

    let toggled_off = state.toggle_flask("Flask 1")?;
    assert!(
        !toggled_off
            .items
            .iter()
            .find(|item| item.slot == "Flask 1")
            .ok_or("missing Flask 1")?
            .active
    );
    let off_fire = toggled_off
        .stats
        .get("FireResist")
        .copied()
        .ok_or("missing FireResist")?;
    assert!((off_fire - base_fire).abs() < 1e-6);

    let undone = state.undo_build()?;
    assert!(
        undone
            .items
            .iter()
            .find(|item| item.slot == "Flask 1")
            .ok_or("missing Flask 1")?
            .active
    );
    let redone = state.redo_build()?;
    assert!(
        !redone
            .items
            .iter()
            .find(|item| item.slot == "Flask 1")
            .ok_or("missing Flask 1")?
            .active
    );

    assert!(state.toggle_flask("Ring 1").is_err());
    assert!(state.toggle_flask("Flask 2").is_err());
    Ok(())
}

#[test]
fn item_text_slots_lists_only_the_given_slots_that_accept_the_item() -> TestResult {
    let state = loaded_state()?;
    let slots = ["Ring 1".to_owned(), "Ring 2".to_owned(), "Belt".to_owned()];
    let fits = state.item_text_slots(
        "Rarity: RARE\nDoom Bite\nSteel Ring\n+20 to Strength",
        &slots,
    )?;
    assert_ne!(fits, [] as [String; 0]);
    assert!(fits.iter().all(|slot| slots.contains(slot)));

    Ok(())
}
