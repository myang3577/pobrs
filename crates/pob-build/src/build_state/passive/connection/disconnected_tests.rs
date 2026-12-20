use pob_core::Game;
use serde_json::json;

use super::super::tests::{TestResult, poe2_build, spec, test_class, test_data, test_node};
use crate::BuildState;

const ANY: &[&str] = &["+5 to any Attribute"];

/// 1 (start) - 2 (attribute), and 3 (attribute) - 4 with no link to the tree.
fn state(game: Game, xml: &str) -> Result<BuildState, Box<dyn std::error::Error>> {
    let mut state = BuildState::new();
    state.load_game_data(test_data(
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

/// Upstream unallocates the nodes without a path to the start when it loads a spec
/// (`PassiveSpec:BuildAllDependsAndPaths`). It applies the Str/Dex/Int choices after the first
/// prune without a check of the allocation, so the choice of a removed node stays and a save
/// writes it.
#[test]
fn an_import_drops_the_nodes_without_a_path_to_the_start() -> TestResult {
    let overrides = r#"<AttributeOverride strNodes="2,3" dexNodes="" intNodes=""/>"#;
    let state = state(Game::Poe2, &poe2_build("Sorceress", "1,2,3,4", overrides))?;
    assert_eq!(spec(&state)?.nodes, [1, 2]);
    assert_eq!(spec(&state)?.attribute_overrides[0].str_nodes, [2, 3]);
    assert!(!state.is_dirty());
    Ok(())
}

/// Upstream prunes twice on load, and each pass reads the class start openers of the nodes that
/// are allocated when it starts. Node 5 opens the Warrior start and has no path: the first pass
/// drops it. Node 41 opens the Ranger start and has a path only from the Warrior start: the
/// second pass drops it. Node 51 has a path from the Ranger start, which node 41 still opened
/// when the second pass started, so it stays.
#[test]
fn an_import_prunes_twice_as_upstream_does() -> TestResult {
    let opener = |id: u32, class: &str| {
        let line = format!("Can Allocate Passive Skills from the {class}'s starting point");
        test_node(id, "Opener", "notable", &[], &[line.as_str()])
    };
    let mut state = BuildState::new();
    state.load_game_data(test_data(
        Game::Poe2,
        "test",
        &[
            test_class(1, "Sorceress", 1, &[]),
            test_class(2, "Warrior", 40, &[]),
            test_class(3, "Ranger", 50, &[]),
        ],
        &json!([]),
        &[
            test_node(1, "Start", "class_start", &[], &[]),
            opener(5, "Warrior"),
            test_node(40, "Warrior", "class_start", &[41], &[]),
            opener(41, "Ranger"),
            test_node(50, "Ranger", "class_start", &[51], &[]),
            test_node(51, "Ranger Node", "normal", &[], ANY),
        ],
    )?);
    state.import_build(&poe2_build("Sorceress", "1,5,41,51", ""))?;
    assert_eq!(spec(&state)?.nodes, [1, 51]);
    Ok(())
}

#[test]
fn a_poe1_import_keeps_the_nodes_without_a_path() -> TestResult {
    let xml = "<PathOfBuilding><Build level=\"20\" className=\"Witch\"/><Tree activeSpec=\"1\">\
               <Spec treeVersion=\"test\" classId=\"1\" nodes=\"1,2,3,4\"/></Tree></PathOfBuilding>";
    let state = state(Game::Poe1, xml)?;
    assert_eq!(spec(&state)?.nodes, [1, 2, 3, 4]);
    Ok(())
}
