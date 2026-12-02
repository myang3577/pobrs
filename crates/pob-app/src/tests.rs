//! Tests with minimal inline fixtures.

use pob_core::Game;
use pob_core::codec::encode_share_code;
use serde_json::json;

use super::*;

type TestResult = Result<(), Box<dyn std::error::Error>>;

pub(crate) fn bundle(game: Game) -> Result<GameBundle, Box<dyn std::error::Error>> {
    let (class, version) = match game {
        Game::Poe1 => ("Marauder", "3_30"),
        Game::Poe2 => ("Sorceress", "0_5"),
    };
    let tree = serde_json::from_value(json!({
        "game": game, "tree_version": version, "upstream_commit": "test",
        "classes": [{"id": 1, "name": class, "base_str": 20, "base_dex": 10, "base_int": 10,
                     "start_node": 1, "ascendancies": []}],
        "groups": [],
        "nodes": [{
            "id": 1, "name": "Start", "kind": "normal", "ascendancy_name": null,
            "class_start_index": null, "group_id": null, "orbit": null, "orbit_index": null,
            "out_edges": [], "in_edges": [], "stats": [], "grant_passive_points": 0
        }]
    }))?;
    let data = serde_json::from_value(json!({
        "game": game, "upstream_commit": "test", "bases": [], "gems": [], "skills": []
    }))?;
    Ok(GameBundle {
        game,
        tree,
        data,
        constants: None,
    })
}

fn xml(game: Game) -> String {
    let (root, class) = match game {
        Game::Poe1 => ("PathOfBuilding", "Marauder"),
        Game::Poe2 => ("PathOfBuilding2", "Sorceress"),
    };
    format!(
        "<{root}><Build level=\"10\" className=\"{class}\" mainSocketGroup=\"1\"/>\
         <Tree activeSpec=\"1\"><Spec classId=\"1\" nodes=\"\"/></Tree></{root}>"
    )
}

#[test]
fn imports_xml_and_share_code() -> TestResult {
    let xml = xml(Game::Poe1);
    let from_xml = import_build_input(&xml)?;
    let from_code = import_build_input(&encode_share_code(&xml)?)?;
    assert_eq!(from_xml, from_code);
    assert_eq!(from_xml.game, Game::Poe1);
    assert_eq!(from_xml.meta.level, 10);
    Ok(())
}

#[test]
fn rejects_garbage_input() {
    assert!(matches!(
        import_build_input("not a build!"),
        Err(AppError::ShareCode(_))
    ));
    assert!(matches!(
        import_build_input("<Unknown/>"),
        Err(AppError::BuildXml(_))
    ));
}

#[test]
fn evaluates_both_games() -> TestResult {
    for game in [Game::Poe1, Game::Poe2] {
        let doc = import_build_input(&xml(game))?;
        let out = evaluate_build(&doc, &bundle(game)?)?;
        assert_eq!(out.game, game);
        assert!(out.stat("Life").is_some_and(|life| life > 0.0));
        assert_eq!(
            out.to_parity_output().get("Life"),
            Some(&json!(out.stats["Life"]))
        );
    }
    Ok(())
}

#[test]
fn rejects_bundle_of_other_game() -> TestResult {
    let doc = import_build_input(&xml(Game::Poe1))?;
    let err = evaluate_build(&doc, &bundle(Game::Poe2)?);
    assert!(matches!(err, Err(AppError::GameMismatch { .. })));
    Ok(())
}

#[test]
fn import_switches_game_and_evaluates_when_loaded() -> TestResult {
    let mut state = AppState::new();
    state.load_bundle(bundle(Game::Poe2)?);

    let poe1 = state.import_build(&xml(Game::Poe1))?;
    assert_eq!(state.active_game(), Game::Poe1);
    assert!(poe1.output.is_none(), "no PoE 1 data is loaded");

    let poe2 = state.import_build(&xml(Game::Poe2))?;
    assert_eq!(state.active_game(), Game::Poe2);
    assert!(poe2.output.is_some());
    assert_eq!(poe2.summary.class_name.as_deref(), Some("Sorceress"));

    let status = state.status();
    assert_eq!(status.loaded_games, vec![Game::Poe2]);
    assert_eq!(status.active_build, Some(poe2.summary));
    Ok(())
}

#[test]
fn failed_import_keeps_state() {
    let mut state = AppState::new();
    state.switch_game(Game::Poe2);
    assert!(state.import_build("<broken").is_err());
    assert_eq!(state.active_game(), Game::Poe2);
    assert!(state.active_build().is_none());
}

#[test]
fn switches_between_poe1_and_poe2() {
    let mut state = AppState::new();
    assert_eq!(state.active_game(), Game::Poe1);

    let status = state.switch_game(Game::Poe2);
    assert_eq!(status.active_game, Game::Poe2);
    assert_eq!(status.poe1.target_tree_version, "3_30");
    assert_eq!(status.poe2.target_tree_version, "0_5");
}
