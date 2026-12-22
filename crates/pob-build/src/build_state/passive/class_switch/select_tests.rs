use pob_core::Game;
use pob_core::build_xml::TreeSpec;
use serde_json::json;

use super::super::tests::{TestResult, asc_node, test_class, test_data, test_node};
use super::tests::{MARAUDER_JUGG_XML, migration_data};
use super::{ClassChange, ClassPick};
use crate::evaluate::active_spec;
use crate::tests::select_class;
use crate::{BuildError, BuildState, BuildSummary};

const WITCH: ClassChange = ClassChange {
    class: ClassPick {
        class_id: 3,
        ascend_class_id: 0,
    },
    connect: false,
    node_id: None,
};

fn jugg_state() -> Result<BuildState, Box<dyn std::error::Error>> {
    let mut state = BuildState::new();
    state.load_game_data(migration_data()?);
    state.import_build(MARAUDER_JUGG_XML)?;
    Ok(state)
}

/// Marauder start 1 - 2 - 3 - 4 - Witch start 20. Node 5 links to 3.
fn linked_state(nodes: &str) -> Result<BuildState, Box<dyn std::error::Error>> {
    let witch = test_class(3, "Witch", 20, &["Necromancer"]);
    let mut state = BuildState::new();
    state.load_game_data(test_data(
        Game::Poe1,
        "test",
        &[test_class(1, "Marauder", 1, &[]), witch],
        &json!([]),
        &[
            test_node(1, "Marauder Start", "class_start", &[2], &[]),
            test_node(2, "A", "normal", &[1, 3], &[]),
            test_node(3, "B", "normal", &[2, 4, 5], &[]),
            test_node(4, "C", "normal", &[3, 20], &[]),
            test_node(5, "D", "normal", &[3], &[]),
            test_node(20, "Witch Start", "class_start", &[4], &[]),
            asc_node(30, "Necromancer", "ascendancy_start", "Necromancer", &[31]),
            asc_node(31, "Small", "normal", "Necromancer", &[30, 32]),
            asc_node(32, "Notable", "notable", "Necromancer", &[31]),
        ],
    )?);
    state.import_build(&format!(
        "<PathOfBuilding><Build level=\"50\" className=\"Marauder\"/><Tree activeSpec=\"1\">\
         <Spec treeVersion=\"test\" classId=\"1\" nodes=\"{nodes}\"/></Tree></PathOfBuilding>"
    ))?;
    Ok(state)
}

fn spec(state: &BuildState) -> Result<&TreeSpec, &'static str> {
    active_spec(state.active_build().ok_or("no build")?).ok_or("no spec")
}

fn sorted_nodes(state: &BuildState) -> Result<Vec<u32>, &'static str> {
    let mut nodes = spec(state)?.nodes.clone();
    nodes.sort_unstable();
    Ok(nodes)
}

#[test]
fn only_linked_classes_are_connected_once_a_point_is_allocated() -> TestResult {
    assert_eq!(linked_state("1")?.connected_classes()?, [1, 3]);
    assert_eq!(linked_state("1,2,3")?.connected_classes()?, [1]);
    assert_eq!(linked_state("1,2,3,4")?.connected_classes()?, [1, 3]);
    // Node 4 is next to the Witch start, but it does not link to the Marauder start.
    assert_eq!(linked_state("1,2,4")?.connected_classes()?, [1]);
    assert_eq!(BuildState::new().connected_classes()?, [0; 0]);
    Ok(())
}

#[test]
fn a_class_change_without_a_link_drops_the_nodes() -> TestResult {
    let mut state = linked_state("1,2,3,5")?;
    state.change_class(&WITCH)?;
    assert_eq!(sorted_nodes(&state)?, [20]);
    assert_eq!(spec(&state)?.class_id, Some(3));
    state.undo()?;
    assert_eq!(sorted_nodes(&state)?, [1, 2, 3, 5]);
    Ok(())
}

#[test]
fn a_connected_class_change_keeps_the_nodes_and_allocates_the_path() -> TestResult {
    let mut state = linked_state("1,2,3,5")?;
    state.change_class(&ClassChange {
        class: ClassPick {
            class_id: 3,
            ascend_class_id: 1,
        },
        connect: true,
        node_id: Some(32),
    })?;
    assert_eq!(sorted_nodes(&state)?, [2, 3, 4, 5, 20, 30, 31, 32]);
    let doc = state.active_build().ok_or("no build")?;
    assert_eq!(doc.meta.class_name.as_deref(), Some("Witch"));
    assert_eq!(doc.meta.ascend_class_name.as_deref(), Some("Necromancer"));
    let summary = state.session_status().active_build;
    assert_eq!(summary, Some(BuildSummary::from_document(doc)));

    // The change is one edit.
    state.undo()?;
    assert_eq!(sorted_nodes(&state)?, [1, 2, 3, 5]);
    assert!(!state.can_undo());
    Ok(())
}

/// Marauder start 1 has a branch 2 - 3, which is near the Witch start 20, and a larger branch
/// 4 - 5 - 6, which is one node further from it.
#[test]
fn a_connected_class_change_keeps_the_largest_branch() -> TestResult {
    let mut state = BuildState::new();
    state.load_game_data(test_data(
        Game::Poe1,
        "test",
        &[
            test_class(1, "Marauder", 1, &[]),
            test_class(3, "Witch", 20, &[]),
        ],
        &json!([]),
        &[
            test_node(1, "Marauder Start", "class_start", &[2, 4], &[]),
            test_node(2, "A", "normal", &[1, 3], &[]),
            test_node(3, "B", "normal", &[2, 8], &[]),
            test_node(4, "C", "normal", &[1, 5], &[]),
            test_node(5, "D", "normal", &[4, 6], &[]),
            test_node(6, "E", "normal", &[5, 7], &[]),
            test_node(7, "F", "normal", &[6, 9], &[]),
            test_node(8, "G", "normal", &[3, 20], &[]),
            test_node(9, "H", "normal", &[7, 20], &[]),
            test_node(20, "Witch Start", "class_start", &[8, 9], &[]),
        ],
    )?);
    state.import_build(
        "<PathOfBuilding><Build level=\"50\" className=\"Marauder\"/><Tree activeSpec=\"1\">\
         <Spec treeVersion=\"test\" classId=\"1\" nodes=\"1,2,3,4,5,6\"/></Tree></PathOfBuilding>",
    )?;
    state.change_class(&ClassChange {
        connect: true,
        ..WITCH
    })?;
    assert_eq!(sorted_nodes(&state)?, [4, 5, 6, 7, 9, 20]);
    Ok(())
}

#[test]
fn an_invalid_class_change_leaves_the_build() -> TestResult {
    let mut state = jugg_state()?;
    let before = state.active_build().cloned();
    let invalid = [
        // No path links the two classes of this tree.
        ClassChange {
            connect: true,
            ..WITCH
        },
        // The tree has no class 4, and the Witch has one ascendancy.
        ClassChange {
            class: ClassPick {
                class_id: 4,
                ascend_class_id: 0,
            },
            ..WITCH
        },
        ClassChange {
            class: ClassPick {
                class_id: 3,
                ascend_class_id: 2,
            },
            ..WITCH
        },
        // Node 11 belongs to another ascendancy, and node 21 to none.
        ClassChange {
            node_id: Some(11),
            ..WITCH
        },
        ClassChange {
            node_id: Some(21),
            ..WITCH
        },
    ];
    for change in invalid {
        assert!(state.change_class(&change).is_err(), "{change:?}");
    }
    assert_eq!(state.active_build().cloned(), before);
    assert!(!state.can_undo());
    Ok(())
}

#[test]
fn a_bloodline_change_replaces_its_nodes_and_outlives_a_class_change() -> TestResult {
    let mut state = jugg_state()?;
    state.select_secondary_ascendancy(5, Some(41))?;
    assert_eq!(sorted_nodes(&state)?, [1, 2, 3, 10, 11, 40, 41]);
    assert_eq!(spec(&state)?.secondary_ascend_class_id, 5);

    select_class(&mut state, "Marauder", Some("Berserker"))?;
    assert_eq!(sorted_nodes(&state)?, [1, 2, 3, 12, 40, 41]);
    state.change_class(&WITCH)?;
    assert_eq!(sorted_nodes(&state)?, [20, 40, 41]);

    state.select_secondary_ascendancy(0, None)?;
    assert_eq!(sorted_nodes(&state)?, [20]);
    assert_eq!(spec(&state)?.secondary_ascend_class_id, 0);
    state.undo()?;
    assert_eq!(sorted_nodes(&state)?, [20, 40, 41]);

    assert!(matches!(
        state.select_secondary_ascendancy(9, None),
        Err(BuildError::NotFound(_))
    ));
    assert!(state.select_secondary_ascendancy(5, Some(30)).is_err());
    Ok(())
}

/// The `PoE` 1 ascendancy `Raider` has the name `Warden`, which is also the ID of a bloodline.
#[test]
fn an_ascendancy_with_the_name_of_a_bloodline_gets_its_own_start() -> TestResult {
    let mut class = test_class(2, "Ranger", 1, &["Raider"]);
    class["ascendancies"][0]["name"] = json!("Warden");
    let mut state = BuildState::new();
    state.load_game_data(test_data(
        Game::Poe1,
        "test",
        &[class],
        &json!([]),
        &[
            test_node(1, "Start", "class_start", &[], &[]),
            asc_node(9, "Warden of the Maji", "ascendancy_start", "Warden", &[]),
            asc_node(10, "Warden", "ascendancy_start", "Raider", &[]),
        ],
    )?);
    state.import_build(
        "<PathOfBuilding><Build level=\"1\" className=\"Ranger\"/><Tree activeSpec=\"1\">\
         <Spec treeVersion=\"test\" classId=\"2\" nodes=\"1\"/></Tree></PathOfBuilding>",
    )?;
    select_class(&mut state, "Ranger", Some("Warden"))?;
    assert_eq!(sorted_nodes(&state)?, [1, 10]);
    Ok(())
}
