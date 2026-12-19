//! Tests for builds of several passive tree versions.

use std::fs;

use pob_core::Game;
use pob_core::build_xml::BuildDocument;
use serde_json::json;

use crate::tests::{TempDir, game_data, tree_fixture};
use crate::{
    BuildError, BuildState, GameData, LoadoutSelection, SetKind, active_spec, evaluate_build,
    import_build_input, passive_tree_annotations,
};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn write_multi_tree_dir(prefix: &str) -> Result<(TempDir, GameData), Box<dyn std::error::Error>> {
    let dir = TempDir::new(prefix)?;
    let data = pob_fixtures::complete_game_data(json!({
        "game": Game::Poe2, "upstream_commit": "test", "bases": [], "gems": [], "skills": []
    }));
    fs::write(
        dir.0.join("game-data-poe2.json"),
        serde_json::to_string(&data)?,
    )?;
    fs::write(
        dir.0.join("tree-poe2-1_0.json"),
        serde_json::to_string(&tree_fixture(
            Game::Poe2,
            "1_0",
            "Sorceress",
            "+10 to Intelligence",
        ))?,
    )?;
    fs::write(
        dir.0.join("tree-poe2-0_3.json"),
        serde_json::to_string(&tree_fixture(
            Game::Poe2,
            "0_3",
            "Sorceress",
            "+40 to Intelligence",
        ))?,
    )?;
    pob_fixtures::write_data_files(Game::Poe2, &dir.0)?;
    let game_data = GameData::load_from_dir(Game::Poe2, &dir.0)?;
    Ok((dir, game_data))
}

#[test]
fn loads_multiple_tree_versions_and_normalizes_lookup() -> TestResult {
    let (_dir, game_data) = write_multi_tree_dir("multi_tree")?;
    assert_eq!(game_data.trees.len(), 2);
    for (version, expected) in [
        (Some("0_3"), "0_3"),
        (Some("0.3"), "0_3"),
        (Some("1_0"), "1_0"),
        (Some(" "), "1_0"),
        (None, "1_0"),
    ] {
        assert_eq!(game_data.tree_for_version(version)?.tree_version, expected);
    }
    Ok(())
}

#[test]
fn unknown_tree_version_error_names_the_version_and_the_available_versions() -> TestResult {
    let (_dir, game_data) = write_multi_tree_dir("unknown_tree")?;
    assert_eq!(
        game_data
            .tree_for_version(Some("0_2"))
            .map(|tree| &tree.tree_version)
            .map_err(|err| err.to_string()),
        Err("Path of Exile 2 passive tree 0_2 is not available (available: 0_3, 1_0)".to_owned())
    );
    Ok(())
}

#[test]
fn evaluates_against_spec_tree_version() -> TestResult {
    let (_dir, game_data) = write_multi_tree_dir("eval_tree_version")?;
    let xml_03 = "<PathOfBuilding2><Build level=\"10\" className=\"Sorceress\"/>\
        <Tree activeSpec=\"1\"><Spec treeVersion=\"0_3\" classId=\"1\" nodes=\"1,2\"/></Tree>\
        </PathOfBuilding2>";
    let xml_10 = "<PathOfBuilding2><Build level=\"10\" className=\"Sorceress\"/>\
        <Tree activeSpec=\"1\"><Spec treeVersion=\"1_0\" classId=\"1\" nodes=\"1,2\"/></Tree>\
        </PathOfBuilding2>";

    let out_03 = evaluate_build(&import_build_input(xml_03)?, &game_data)?;
    let out_10 = evaluate_build(&import_build_input(xml_10)?, &game_data)?;
    assert_eq!(out_03.stat("Int"), Some(50.0));
    assert_eq!(out_10.stat("Int"), Some(20.0));
    Ok(())
}

const OPEN_XML: &str = r#"<PathOfBuilding><Build level="30" className="Marauder"/>
    <Tree activeSpec="1"><Spec treeVersion="3_30" classId="1" nodes="1"/></Tree>
    <Notes>Open</Notes></PathOfBuilding>"#;

/// The test data has only tree `3_30`.
const UNKNOWN_XML: &str = r#"<PathOfBuilding><Build level="60" className="Marauder"/>
    <Tree activeSpec="2"><Spec treeVersion="3_30" classId="1" nodes="1"/>
    <Spec treeVersion="3_10" classId="1" nodes="1,2"/></Tree></PathOfBuilding>"#;

const UNKNOWN_INACTIVE_XML: &str = r#"<PathOfBuilding><Build level="60" className="Marauder"/>
    <Tree activeSpec="1"><Spec treeVersion="3_30" classId="1" nodes="1"/>
    <Spec treeVersion="3_10" classId="1" nodes="1,2"/></Tree></PathOfBuilding>"#;

fn is_unknown_tree<T>(result: &Result<T, BuildError>) -> bool {
    matches!(
        result,
        Err(BuildError::UnknownTreeVersion { game: Game::Poe1, version, available })
            if version == "3_10" && available == &["3_30"]
    )
}

fn loaded_state() -> Result<BuildState, Box<dyn std::error::Error>> {
    let mut state = BuildState::new();
    state.load_game_data(game_data(Game::Poe1)?);
    Ok(state)
}

#[test]
fn calculations_reject_an_unknown_tree_version() -> TestResult {
    let doc = import_build_input(UNKNOWN_XML)?;
    let game_data = game_data(Game::Poe1)?;
    assert!(is_unknown_tree(&evaluate_build(&doc, &game_data)));
    assert!(is_unknown_tree(&passive_tree_annotations(&doc, &game_data)));
    Ok(())
}

#[test]
fn import_of_an_unknown_tree_version_keeps_the_open_build() -> TestResult {
    let mut state = loaded_state()?;
    state.import_build(OPEN_XML)?;
    state.mark_saved("Open");
    state.update_notes("Edited".to_owned())?;
    let before = state.active_build().cloned();

    assert!(is_unknown_tree(&state.import_build(UNKNOWN_XML)));
    assert_eq!(state.active_build(), before.as_ref());
    assert_eq!(state.active_build_name(), Some("Open"));
    assert!(state.can_undo());
    assert!(state.evaluate_active_build()?.is_some());
    Ok(())
}

#[test]
fn activating_a_spec_of_an_unknown_tree_version_keeps_the_build() -> TestResult {
    let mut state = loaded_state()?;
    state.import_build(UNKNOWN_INACTIVE_XML)?;
    let before = state.active_build().cloned();
    let loadout = LoadoutSelection {
        tree_spec: Some(2),
        ..LoadoutSelection::default()
    };

    assert!(is_unknown_tree(&state.set_active_spec(2)));
    assert!(is_unknown_tree(&state.switch_loadout(loadout)));
    assert!(is_unknown_tree(&state.duplicate_set(
        SetKind::TreeSpec,
        2,
        None,
        true
    )));
    assert!(is_unknown_tree(&state.delete_set(SetKind::TreeSpec, 1)));
    assert_eq!(state.active_build(), before.as_ref());
    assert!(!state.can_undo());
    assert!(state.evaluate_active_build()?.is_some());
    Ok(())
}

#[test]
fn build_with_an_inactive_spec_of_an_unknown_tree_version_exports() -> TestResult {
    let mut state = loaded_state()?;
    state.import_build(UNKNOWN_INACTIVE_XML)?;
    let exported = BuildDocument::parse(&state.export_build_xml()?)?;
    assert_eq!(exported.specs[1].tree_version.as_deref(), Some("3_10"));
    assert_eq!(exported.specs[1].nodes, [1, 2]);
    Ok(())
}

#[test]
fn data_load_reports_an_unknown_tree_version_of_the_open_build() -> TestResult {
    let mut state = BuildState::new();
    assert!(state.import_build(UNKNOWN_XML)?.output.is_none());
    let before = state.active_build().cloned();
    state.load_game_data(game_data(Game::Poe1)?);

    assert!(is_unknown_tree(&state.evaluate_active_build()));
    assert!(is_unknown_tree(&state.active_tree()));
    assert!(is_unknown_tree(&state.allocation_counts(None)));
    assert!(is_unknown_tree(&state.preview_node_toggle(2, 0)));
    assert!(is_unknown_tree(&state.export_active_tree_url()));
    assert!(is_unknown_tree(&state.toggle_passive_node(2, 0)));
    assert!(is_unknown_tree(&state.reset_tree()));
    assert!(is_unknown_tree(&state.set_build_header(
        Some(60),
        "Witch",
        None,
        None
    )));
    assert_eq!(state.active_build(), before.as_ref());

    state.set_active_spec(1)?;
    assert!(state.evaluate_active_build()?.is_some());
    let spec = state.active_build().and_then(active_spec);
    assert_eq!(
        spec.and_then(|spec| spec.tree_version.as_deref()),
        Some("3_30")
    );
    Ok(())
}
