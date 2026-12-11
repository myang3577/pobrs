//! Tests for the desktop view and command of the skill part of a gem.

use pob_core::Game;
use serde_json::json;

use super::imbued_tests::{gem_of, skill_of};
use crate::tests::{loaded_state, test_bundle_internal};

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// A loaded state whose game data has the skill of the first gem with three parts.
fn state_with_parts() -> Result<crate::DesktopState, Box<dyn std::error::Error>> {
    let state = loaded_state()?;
    let mut bundle = test_bundle_internal(Game::Poe1)?;
    let mut skill = skill_of("Cleave", false);
    skill["parts"] = json!(vec![json!({ "name": "", "flags": {} }); 3]);
    bundle.data = serde_json::from_value(pob_fixtures::complete_game_data(json!({
        "bases": [], "upstream_commit": "test", "game": "poe1",
        "gems": [gem_of("Cleave", false)],
        "skills": [skill],
    })))?;
    state.lock()?.load_bundle(bundle);
    Ok(state)
}

#[test]
fn gem_view_forwards_part_count_and_selected_part() -> TestResult {
    let without_data = loaded_state()?;
    let gem = &without_data.build_view()?.ok_or("missing view")?.skills[0].gems[0];
    assert_eq!((gem.skill_part, gem.part_count), (None, 0));

    let state = state_with_parts()?;
    let view = state.set_gem_skill_part(0, 0, 2)?;
    let gem = &view.skills[0].gems[0];
    assert_eq!((gem.skill_part, gem.part_count), (Some(2), 3));
    let json = serde_json::to_value(gem)?;
    assert_eq!(json["skill_part"], 2);
    assert_eq!(json["part_count"], 3);
    Ok(())
}

#[test]
fn skill_part_is_set_validated_and_undone() -> TestResult {
    let state = state_with_parts()?;
    state.set_gem_skill_part(0, 0, 3)?;
    assert!(state.set_gem_skill_part(0, 0, 4).is_err());
    assert!(state.set_gem_skill_part(0, 0, 0).is_err());
    assert!(state.set_gem_skill_part(0, 9, 1).is_err());

    let undone = state.undo_build()?;
    assert_eq!(undone.skills[0].gems[0].skill_part, None);
    let redone = state.redo_build()?;
    assert_eq!(redone.skills[0].gems[0].skill_part, Some(3));
    Ok(())
}
