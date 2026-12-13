use pob_core::Game;
use serde_json::json;

use super::super::tests::{TestResult, poe2_build, spec, test_bundle, test_class, test_node};
use crate::AppState;

const ANY: &[&str] = &["+5 to any Attribute"];

/// 1 (start) - 2 (attribute), and 3 (attribute) - 4 with no link to the tree.
fn state(game: Game, xml: &str) -> Result<AppState, Box<dyn std::error::Error>> {
    let mut state = AppState::new();
    state.load_bundle(test_bundle(
        game,
        "test",
        &[test_class(1, "Sorceress", 1, &[])],
        &json!([]),
        &[
            test_node(1, "Start", "class_start", &[2], &[]),
            test_node(2, "Attribute", "normal", &[], ANY),
            test_node(3, "Attribute", "normal", &[4], ANY),
            test_node(4, "Notable", "notable", &[], &["+10 to maximum Life"]),
        ],
    )?);
    state.import_build(xml)?;
    Ok(state)
}

/// Upstream unallocates the nodes without a path to the start when it loads a spec, with their
/// attribute choices (`PassiveSpec:BuildAllDependsAndPaths`).
#[test]
fn an_import_drops_the_nodes_without_a_path_to_the_start() -> TestResult {
    let overrides = r#"<AttributeOverride strNodes="2,3" dexNodes="" intNodes=""/>"#;
    let state = state(Game::Poe2, &poe2_build("Sorceress", "1,2,3,4", overrides))?;
    assert_eq!(spec(&state)?.nodes, [1, 2]);
    assert_eq!(spec(&state)?.attribute_overrides[0].str_nodes, [2]);
    assert!(!state.is_dirty());
    Ok(())
}

#[test]
fn a_poe1_import_keeps_the_nodes_without_a_path() -> TestResult {
    let xml = "<PathOfBuilding><Build level=\"20\" className=\"Witch\"/><Tree activeSpec=\"1\">\
               <Spec classId=\"1\" nodes=\"1,2,3,4\"/></Tree></PathOfBuilding>";
    let state = state(Game::Poe1, xml)?;
    assert_eq!(spec(&state)?.nodes, [1, 2, 3, 4]);
    Ok(())
}
