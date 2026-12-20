//! Tests for the character level that follows the allocated points.

use serde_json::json;

use crate::{BuildError, BuildState, GameData};
use pob_core::Game;

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// `PoE` 1 tree: the start 1 and a chain of 40 nodes from 2.
fn game_data() -> Result<GameData, Box<dyn std::error::Error>> {
    let node = |id: u32| {
        json!({
            "mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false, "id": id, "name": format!("N{id}"),
            "kind": if id == 1 { "class_start" } else { "normal" },
            "ascendancy_name": null, "class_start_index": null, "group_id": null,
            "orbit": null, "orbit_index": null, "out_edges": if id < 41 { vec![id + 1] } else { vec![] },
            "in_edges": if id > 1 { vec![id - 1] } else { vec![] }, "stats": [],
            "grant_passive_points": 0
        })
    };
    crate::tests::data_with_tree(
        Game::Poe1,
        json!({
            "game": "poe1", "tree_version": "3_30", "upstream_commit": "test",
            "classes": [{"id": 1, "name": "Marauder", "base_str": 20, "base_dex": 10,
                         "base_int": 10, "start_node": 1, "ascendancies": []}],
            "groups": [], "nodes": (1..=41).map(node).collect::<Vec<_>>(), "mastery_effects": {}
        }),
    )
}

fn state(auto: bool) -> Result<BuildState, Box<dyn std::error::Error>> {
    let mut state = BuildState::new();
    state.load_game_data(game_data()?);
    state.import_build(&format!(
        "<PathOfBuilding><Build level=\"50\" className=\"Marauder\" bandit=\"Oak\" \
         characterLevelAutoMode=\"{auto}\"/><Tree activeSpec=\"1\">\
         <Spec treeVersion=\"3_30\" classId=\"1\" nodes=\"1,2,3\"/></Tree></PathOfBuilding>"
    ))?;
    Ok(state)
}

fn level(state: &BuildState) -> Result<u32, &'static str> {
    Ok(state.active_build().ok_or("no build")?.meta.level)
}

#[test]
fn an_automatic_level_follows_the_allocated_points() -> TestResult {
    let mut state = state(true)?;
    assert_eq!(level(&state)?, 3);
    assert!(!state.is_dirty());

    let path: Vec<u32> = (4..=31).collect();
    state.allocate_passive_nodes(&path, 0)?;
    // Upstream gives level 27 for 30 points in act 3.
    assert_eq!(level(&state)?, 27);
    let summary = state.session_status().active_build.ok_or("no summary")?;
    assert_eq!(summary.level, 27);
    assert!(state.evaluate_active_build()?.is_some());

    state.undo()?;
    assert_eq!(level(&state)?, 3);
    Ok(())
}

#[test]
fn the_calculation_of_the_active_build_has_its_use_of_the_config_options() -> TestResult {
    for auto in [true, false] {
        let mut state = state(auto)?;
        let has_usage = |state: &BuildState| -> Result<bool, BuildError> {
            let output = state.evaluate_active_build()?;
            Ok(output.is_some_and(|output| output.config_usage.is_some()))
        };
        assert!(has_usage(&state)?, "import");
        state.allocate_passive_nodes(&[4, 5], 0)?;
        assert!(has_usage(&state)?, "edit");
        state.undo()?;
        assert!(has_usage(&state)?, "undo");
    }
    Ok(())
}

#[test]
fn a_level_of_the_user_ends_the_automatic_level() -> TestResult {
    let mut state = state(true)?;
    let mut set = |level| -> Result<(), BuildError> {
        state.set_build_header(level, "Marauder", None, Some("Oak".to_owned()))
    };
    set(Some(60))?;
    set(Some(60))?;
    state.toggle_passive_node(4, 0)?;
    assert_eq!(level(&state)?, 60);

    state.set_build_header(None, "Marauder", None, Some("Oak".to_owned()))?;
    assert_eq!(level(&state)?, 4);
    Ok(())
}

#[test]
fn a_manual_level_stays() -> TestResult {
    let mut state = state(false)?;
    state.toggle_passive_node(4, 0)?;
    assert_eq!(level(&state)?, 50);
    Ok(())
}

#[test]
fn a_new_build_has_an_automatic_level() -> TestResult {
    let mut state = BuildState::new();
    state.load_game_data(game_data()?);
    state.new_build(Game::Poe1)?;
    assert_eq!(level(&state)?, 1);
    let nodes: Vec<u32> = (2..=6).collect();
    state.allocate_passive_nodes(&nodes, 0)?;
    assert_eq!(level(&state)?, 6);
    Ok(())
}
