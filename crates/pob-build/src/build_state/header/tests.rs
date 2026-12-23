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

/// `PoE` 2 tree: the start 1 and a chain of 100 nodes from 2, with a chain of 10 nodes at its end
/// for each of the weapon sets 1 (102 to 111) and 2 (112 to 121).
fn poe2_data() -> Result<GameData, Box<dyn std::error::Error>> {
    let node = |id: u32| {
        let next: &[u32] = match id {
            101 => &[102, 112],
            111 | 121 => &[],
            _ => &[id + 1],
        };
        json!({
            "mastery_effect_ids": [], "unlock_nodes": [], "free_allocate": false, "id": id,
            "name": format!("N{id}"), "kind": if id == 1 { "class_start" } else { "normal" },
            "out_edges": next, "in_edges": [], "stats": [], "grant_passive_points": 0
        })
    };
    crate::tests::data_with_tree(
        Game::Poe2,
        json!({
            "game": "poe2", "tree_version": "0_5", "upstream_commit": "test",
            "classes": [{"id": 1, "name": "Sorceress", "base_str": 7, "base_dex": 7,
                         "base_int": 15, "start_node": 1, "ascendancies": []}],
            "groups": [], "nodes": (1..=121).map(node).collect::<Vec<_>>(), "mastery_effects": {}
        }),
    )
}

/// The two weapon sets share their points, and the endgame has all 24 quest points.
#[test]
fn an_automatic_poe2_level_counts_shared_weapon_set_points_once() -> TestResult {
    let list = |ids: std::ops::RangeInclusive<u32>| {
        ids.map(|id| id.to_string()).collect::<Vec<_>>().join(",")
    };
    let mut state = BuildState::new();
    state.load_game_data(poe2_data()?);
    state.import_build(&format!(
        "<PathOfBuilding2><Build level=\"50\" className=\"Sorceress\" \
         characterLevelAutoMode=\"true\"/><Tree activeSpec=\"1\">\
         <Spec treeVersion=\"0_5\" classId=\"1\" nodes=\"{}\">\
         <WeaponSet1 nodes=\"{}\"/><WeaponSet2 nodes=\"{}\"/></Spec></Tree></PathOfBuilding2>",
        list(1..=121),
        list(102..=111),
        list(112..=121),
    ))?;
    // 100 shared and 10 weapon set points, less 24 quest points.
    assert_eq!(level(&state)?, 87);

    // Set 1 still needs 10 points.
    state.toggle_passive_node(120, 0)?;
    assert_eq!(level(&state)?, 87);
    // Both sets need 8 points.
    state.toggle_passive_node(110, 0)?;
    assert_eq!(level(&state)?, 85);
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
    let mut set =
        |level| -> Result<(), BuildError> { state.set_build_header(level, Some("Oak".to_owned())) };
    set(Some(60))?;
    set(Some(60))?;
    state.toggle_passive_node(4, 0)?;
    assert_eq!(level(&state)?, 60);

    state.set_build_header(None, Some("Oak".to_owned()))?;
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
