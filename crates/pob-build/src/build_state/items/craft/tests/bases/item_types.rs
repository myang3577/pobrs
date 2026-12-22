//! Item types and their client item class facts (`item_types` of the game data).

use pob_core::Game;
use serde_json::json;

use super::super::{
    TestResult, craft_build, craft_build_with_bases, craft_state, set_bundle_fields,
};

/// The item type facts of the data, not the base name, decide the corrupt and influence options.
#[test]
fn corrupt_and_influences_follow_the_item_type_facts() -> TestResult {
    let mut state = craft_build_with_bases(
        Game::Poe1,
        "Rarity: RARE\nBand\nSteel Ring\n+10 to Strength",
    )?;
    let ring = craft_state(&state)?;
    assert!(ring.can_corrupt);
    assert_eq!(ring.influence_options.len(), 6);

    set_bundle_fields(
        &mut state,
        Game::Poe1,
        &json!({"item_types": {"Ring": {"class_names": ["Rings"], "can_be_corrupted": false,
            "can_have_influence": false}}}),
    )?;
    let ring = craft_state(&state)?;
    assert!(!ring.can_corrupt);
    assert_eq!(ring.influence_options, [] as [String; 0]);
    Ok(())
}

/// An unknown base takes the item type of the class of its `Item Class:` line, as the game data
/// names it, and has no type without one.
#[test]
fn an_unknown_base_takes_the_type_of_its_item_class() -> TestResult {
    let classed = craft_build(
        Game::Poe1,
        "Item Class: Body Armours\nRarity: RARE\nShell\nNew Plate\n+10 to Strength",
    )?;
    let armour = craft_state(&classed)?;
    assert!(armour.can_corrupt);
    assert_eq!(armour.influence_options.len(), 8);

    let unclassed = craft_build(
        Game::Poe1,
        "Rarity: RARE\nShell\nNew Plate\n+10 to Strength",
    )?;
    let unknown = craft_state(&unclassed)?;
    assert!(!unknown.can_corrupt);
    assert_eq!(unknown.influence_options, [] as [String; 0]);
    Ok(())
}
