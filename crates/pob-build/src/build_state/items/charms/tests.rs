//! Charm slots that follow the charm capacity of a `PoE` 2 build.

use pob_core::Game;
use pob_fixtures::item_base;
use serde_json::json;

use crate::tests::edit::{doc, state_with};
use crate::tests::game_data;
use crate::{BuildState, charm_slot_warning};

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// A charm slot: its name, its item, and whether the charm is enabled.
type CharmSlot = (String, u32, bool);

/// A build with a belt of two charm slots and a charm in each slot. With `auto_level`, its level
/// follows its points.
fn state(auto_level: bool) -> Result<BuildState, Box<dyn std::error::Error>> {
    let charm = "Rarity: NORMAL\nWild Charm";
    let mut state = state_with(&format!(
        "<PathOfBuilding2><Build level=\"1\" characterLevelAutoMode=\"{auto_level}\" \
         className=\"Sorceress\"/>\
         <Tree activeSpec=\"1\"><Spec classId=\"1\" nodes=\"1\"/></Tree>\
         <Items activeItemSet=\"1\">\
         <Item id=\"1\">Rarity: NORMAL\nStygian Vise\nImplicits: 1\nHas 2 Charm Slots</Item>\
         <Item id=\"2\">{charm}</Item><Item id=\"3\">{charm}</Item>\
         <ItemSet id=\"1\"><Slot name=\"Belt\" itemId=\"1\"/>\
         <Slot name=\"Charm 1\" itemId=\"2\" active=\"true\"/>\
         <Slot name=\"Charm 2\" itemId=\"3\" active=\"true\"/></ItemSet></Items>\
         </PathOfBuilding2>"
    ))?;
    let mut data = game_data(Game::Poe2)?;
    data.data = serde_json::from_value(pob_fixtures::complete_game_data(json!({
        "game": "poe2", "upstream_commit": "test",
        "bases": [item_base("Stygian Vise", "Belt", &[]), item_base("Wild Charm", "Charm", &[])]
    })))?;
    state.load_game_data(data);
    Ok(state)
}

fn charms(state: &BuildState) -> Result<Vec<CharmSlot>, Box<dyn std::error::Error>> {
    Ok(doc(state)?.item_sets[0]
        .slots
        .iter()
        .filter(|slot| slot.name.starts_with("Charm"))
        .map(|slot| (slot.name.clone(), slot.item_id, slot.active))
        .collect())
}

#[test]
fn losing_charm_slots_unequips_the_charms_above_the_new_capacity() -> TestResult {
    let mut state = state(false)?;
    let worn = charms(&state)?;
    state.unequip_slot("Belt")?;
    assert_eq!(
        charms(&state)?,
        [
            ("Charm 1".to_owned(), 0, false),
            ("Charm 2".to_owned(), 0, false)
        ]
    );
    state.undo()?;
    assert_eq!(charms(&state)?, worn);
    Ok(())
}

#[test]
fn an_edit_that_keeps_the_charms_reuses_its_calculation() -> TestResult {
    let mut state = state(false)?;
    assert!(!state.toggle_flask("Charm 2")?);
    assert_eq!(
        charms(&state)?,
        [
            ("Charm 1".to_owned(), 2, true),
            ("Charm 2".to_owned(), 3, false)
        ]
    );
    assert!(state.cached_active_output().is_some());
    Ok(())
}

#[test]
fn an_edit_of_an_auto_level_build_that_keeps_the_charms_calculates_it_once() -> TestResult {
    let mut state = state(true)?;
    // The first edit sets the level that the points need.
    assert!(!state.toggle_flask("Charm 1")?);
    let level = doc(&state)?.meta.level;
    let calculations = crate::evaluate::CALCULATIONS.get();
    assert!(!state.toggle_flask("Charm 2")?);
    assert_eq!(crate::evaluate::CALCULATIONS.get() - calculations, 1);
    assert_eq!(doc(&state)?.meta.level, level);
    assert!(state.cached_active_output().is_some());
    Ok(())
}

#[test]
fn warns_when_enabled_charms_exceed_the_charm_slots() -> TestResult {
    let state = state(false)?;
    let doc = doc(&state)?;
    let mut output = crate::UnifiedCalcOutput::empty(Game::Poe2);
    output.stats.insert("CharmLimit".to_owned(), 1.0);
    assert_eq!(
        charm_slot_warning(doc, &output).as_deref(),
        Some("Enabled charms exceed available charm slots (2 enabled, 1 available).")
    );
    output.stats.insert("CharmLimit".to_owned(), 2.0);
    assert_eq!(charm_slot_warning(doc, &output), None);
    Ok(())
}
