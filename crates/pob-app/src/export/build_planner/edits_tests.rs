use pob_core::Game;

use super::{PlannerNote, PlannerNoteTarget, build_planner_generated_item_text};
use crate::{AppError, AppState};

type TestResult = Result<(), Box<dyn std::error::Error>>;

const BUILD: &str = r#"<PathOfBuilding2><Build level="20" className="Sorceress" mainSocketGroup="1"/>
<Tree activeSpec="1"><Spec classId="1" nodes="1,2"/></Tree>
<Skills activeSkillSet="1"><SkillSet id="1"><Skill enabled="true" mainActiveSkill="1">
  <Gem nameSpec="Spark" skillId="SparkPlayer" level="20" enabled="true"/>
</Skill></SkillSet></Skills>
<Items activeItemSet="1"><ItemSet id="1"><Slot name="Helmet" itemId="0"/></ItemSet></Items>
</PathOfBuilding2>"#;

fn state() -> Result<AppState, Box<dyn std::error::Error>> {
    let mut state = AppState::new();
    state.load_bundle(crate::tests::bundle(Game::Poe2)?);
    state.import_build(BUILD)?;
    Ok(state)
}

fn note(state: &AppState, target: &PlannerNoteTarget) -> Result<String, AppError> {
    Ok(state.build_planner_note(target)?.note)
}

/// Each editor writes the note where upstream saves it, and a save and a load keep it.
#[test]
fn notes_of_gems_slots_and_nodes_are_saved_with_the_build() -> TestResult {
    let mut state = state()?;
    let gem = PlannerNoteTarget::Gem {
        group_index: 0,
        gem_index: 0,
    };
    let slot = PlannerNoteTarget::Slot {
        slot: "Body Armour".to_owned(),
    };
    let node = PlannerNoteTarget::Node { node_id: 2 };
    state.set_build_planner_note(&gem, "Use {it}".to_owned())?;
    state.set_build_planner_note(&slot, "Any chest".to_owned())?;
    state.set_build_planner_note(&node, "Take first\nthen more".to_owned())?;

    let xml = state.export_build_xml()?;
    assert!(xml.contains(r#"note="Use {it}""#), "{xml}");
    assert!(xml.contains(r#"<Note nodeId="2">Take first"#), "{xml}");
    let mut loaded = AppState::new();
    loaded.import_build(&xml)?;
    assert_eq!(note(&loaded, &gem)?, "Use {it}");
    assert_eq!(note(&loaded, &slot)?, "Any chest");
    assert_eq!(note(&loaded, &node)?, "Take first\nthen more");

    // An empty note removes it, and an undo brings it back.
    state.set_build_planner_note(&node, String::new())?;
    assert_eq!(note(&state, &node)?, "");
    assert!(!state.export_build_xml()?.contains("<Notes>"));
    state.undo()?;
    assert_eq!(note(&state, &node)?, "Take first\nthen more");
    Ok(())
}

/// Only the slots of the game inventory have notes (`data.buildFileInventorySlotMap`).
#[test]
fn a_slot_that_the_game_inventory_does_not_have_has_no_note() -> TestResult {
    let mut state = state()?;
    let jewel = PlannerNoteTarget::Slot {
        slot: "Jewel 1".to_owned(),
    };
    let result = state.set_build_planner_note(&jewel, "x".to_owned());
    assert!(matches!(result, Err(AppError::InvalidInput(_))));
    let empty = PlannerNote {
        note: String::new(),
        generated_text: None,
    };
    let helmet = PlannerNoteTarget::Slot {
        slot: "Helmet".to_owned(),
    };
    assert_eq!(state.build_planner_note(&helmet)?, empty);
    Ok(())
}

/// The setting is on unless the build turns it off, and the build keeps it (`ImportTab.lua:565`
/// and `:583`).
#[test]
fn the_build_keeps_the_setting_of_generated_item_text() -> TestResult {
    let mut state = state()?;
    let on = |state: &AppState| state.active_build().map(build_planner_generated_item_text);
    assert_eq!(on(&state), Some(true));
    state.set_build_planner_generated_item_text(false)?;
    let xml = state.export_build_xml()?;
    assert!(xml.contains(r#"useGeneratedItemText="false""#), "{xml}");
    let mut loaded = AppState::new();
    loaded.import_build(&xml)?;
    assert_eq!(on(&loaded), Some(false));
    Ok(())
}
